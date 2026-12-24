//! The rules. This file follows machine code once and believes nothing it is told.
//!
//! A value in a register is known as a [`Sum`] of names, equal to it modulo 2^64. A name stands for a whole number that
//! exists but need not be known: an argument, the length of an array, a value that was read. A *fact* is a sum that is
//! not negative. Wherever something has to hold, a [`Helper`] is asked for a reason: which facts, taken how often, add up
//! to it. The reason is checked by adding. Who the helper is does not matter.
use crate::sum::Sum;
use alloc::{vec, vec::Vec};

/// A register. 0 to 31 are those of the processor for numbers, from [`VECTORS`] on the halves of eight vectors that belong to
/// the caller on some machines, from [`TEMP`] on places the reader of instructions uses inside one.
pub type Reg = u8;
pub const VECTORS: Reg = 32;
pub const TEMP: Reg = 40;
pub const REGS: usize = 42;

/// Registers times numbers plus a number, modulo 2^64.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lin {
    pub c: i64,
    pub t: [(Reg, i64); 2],
    /// Counted from the start of the function: code or data.
    pub here: bool,
}
impl Lin {
    pub const fn number(c: i64) -> Lin { Lin { c, t: [(0, 0); 2], here: false } }
    pub const fn reg(r: Reg) -> Lin { Lin { c: 0, t: [(r, 1), (0, 0)], here: false } }
    pub const fn two(a: Reg, k: i64, b: Reg, l: i64, c: i64) -> Lin { Lin { c, t: [(a, k), (b, l)], here: false } }
    pub const fn more(mut self, c: i64) -> Lin { self.c = self.c.wrapping_add(c); self }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cond { Eq, Ne, Below, BelowEq, Above, AboveEq, Less, LessEq, Greater, GreaterEq, /** The highest bit of the difference */ Minus, Plus, Unknown }
impl Cond {
    pub fn not(self) -> Cond {
        use Cond::*;
        match self { Eq => Ne, Ne => Eq, Below => AboveEq, AboveEq => Below, Above => BelowEq, BelowEq => Above, Less => GreaterEq, GreaterEq => Less, Greater => LessEq, LessEq => Greater, Minus => Plus, Plus => Minus, Unknown => Unknown }
    }
    /// Whether these four bits fulfil it: negative, zero, carry (nothing was borrowed), overflow
    pub fn among(self, bits: u8) -> Option<bool> {
        use Cond::*;
        let (n, z, c, v) = (bits & 8 != 0, bits & 4 != 0, bits & 2 != 0, bits & 1 != 0);
        Some(match self { Eq => z, Ne => !z, Below => !c, AboveEq => c, Above => c && !z, BelowEq => !c || z, Less => n != v, GreaterEq => n == v, Greater => !z && n == v, LessEq => z || n != v, Minus => n, Plus => !n, Unknown => return None })
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Join { And, Or, Xor, /** Any number that is above neither */ Under }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part { Shift, Low, Align, Signed }
/// What instructions do, as far as the rules are concerned. Widths are in bits, sizes in bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    /// r := e, modulo 2^w
    Set(Reg, Lin, u32),
    /// r := some number, at most this
    Any(Reg, u64),
    /// x modulo 2^w, split at bit k: r := the upper part moved down, the lower part, the upper part in its place,
    /// or the upper part moved down with the sign kept
    Split(Reg, Lin, u32, u32, Part),
    /// r := the lowest w bits of x with their sign, in 32 or 64 bits
    Sign(Reg, Lin, u32, u32),
    /// r := x and y, x or y, x exclusive or y, bit by bit, both modulo 2^w
    Bits(Reg, Lin, Lin, u32, Join),
    Times(Reg, Lin, Lin, u32),
    /// r := the place of a bit that is set in x modulo 2^w. If none is: w, or anything
    Find(Reg, Lin, u32, bool),
    /// r := a number below w if x modulo 2^w is not 0, and otherwise anything
    Top(Reg, Lin, u32),
    /// r := `size` bytes, extended with zeros, or with the sign to 32 or 64 bits
    Load(Reg, Lin, u32, u32),
    Store(Lin, u32, Option<Lin>),
    /// Memory whose contents do not matter: vectors. `align` 1: any address
    Touch { at: Lin, size: u32, write: bool, align: u32 },
    /// One indivisible change of shared memory
    Atomic(Lin, u32),
    /// The flags hold the comparison of these, or only whether they are equal
    Flags(Lin, Lin, u32, bool),
    /// If the condition holds, the flags become a comparison, and otherwise these four: negative, zero, carry, overflow
    Also(Cond, Lin, Lin, u32, bool, u8),
    NoFlags,
    Go(i64),
    /// Goes there if the condition holds. The last operation of an instruction
    Jump(Cond, i64),
    /// r := x if the condition holds, else y, modulo 2^w
    Pick(Reg, Cond, Lin, Lin, u32),
    /// Quotient and remainder of numbers below 2^w. The divisor must not be 0, or dividing by 0 gives 0 without a remainder
    Divide(Reg, Reg, Lin, Lin, u32, bool),
    /// The register must be 0 or the instruction can fail
    Zero(Lin, u32),
    /// Bytes from an address on: how many units, and the size of one
    Span(Lin, Lin, u32, bool),
    /// Something not every processor of this kind has
    Needs(u32),
    Call(i64),
    Return,
}

/// A processor, as far as a function has to know it.
#[derive(Clone, Copy)]
pub struct Machine {
    pub stack: Reg,
    /// Registers a function gives back as it found them.
    pub kept: &'static [Reg],
    pub inputs: &'static [Reg],
    pub output: Reg,
    /// What a call leaves above the stack pointer: the address to return to.
    pub pushed: i64,
    /// Bytes below the stack pointer that belong to the function.
    pub red: i64,
    /// The stack pointer when a function starts is this more than a multiple of 16.
    pub entry: i64,
    /// Where an instruction can start
    pub step: usize,
    /// The length of the one instruction whose distance a loader fills in: a near call or jump. A call may be no other.
    pub call: usize,
    /// The register a call leaves the address to return to in
    pub link: Option<Reg>,
    /// What the stack pointer has to be a multiple of at any time
    pub level: i64,
    /// What stands where nothing runs: it stops the program.
    pub fill: u8,
    pub decode: fn(&[u8], usize, &mut Vec<Op>) -> Option<usize>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Read, Write, Shared }
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Bits and whether it has a sign
    Number(u32, bool),
    /// In a register for fractions: 4 or 8 bytes
    Fraction(u32),
    /// The size of an element, the number of bytes as a sum of the function's names, what may be done with it
    Memory { element: u32, bytes: Sum, mode: Mode },
    /// Only as an output: the address that was given as this input
    Same(u32),
}
/// The names in a contract: input i is name i, then the free names, then the output.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Contract {
    pub inputs: Vec<Kind>,
    pub free: u32,
    pub output: Option<Kind>,
    pub needs: Vec<Sum>,
    pub gives: Vec<Sum>,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Slot { pub at: i64, pub size: u32, pub value: Sum }
/// A place where a jump can arrive, and what is known there whichever way one came.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Landing {
    pub at: usize,
    pub names: u32,
    pub regs: Vec<(Reg, Sum)>,
    pub slots: Vec<Slot>,
    pub facts: Vec<Sum>,
    /// Numbers that fall, the first ones counting most, on every way from here to a landing. Empty: no promise to end.
    pub rank: Vec<Sum>,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Function {
    pub contract: Contract,
    /// Nothing here: the function is given by whoever runs the program.
    pub body: Option<Body>,
}
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Body {
    pub code: Vec<u8>,
    /// Stands behind the code at the next multiple of 64.
    pub data: Vec<u8>,
    /// Where the code calls: the place of the instruction, and which function.
    pub calls: Vec<(usize, usize)>,
    /// A part of the stack used as memory: from and to, both counted from the stack pointer at the start.
    pub locals: (i64, i64),
    /// Where the stack pointer is rounded down to a multiple of 2^k, and k. 0, 0: nowhere.
    pub round: (i64, u32),
    /// Numbers that exist because the inputs do: x divided by 2^k, rounded down. Each gets a name after the free ones.
    pub parts: Vec<(Sum, u32)>,
    /// What the processor must have beyond the basics, a bit for each.
    pub features: u32,
    /// How deep the stack is used, functions that are called included.
    pub stack: i64,
    pub ends: bool,
    pub landings: Vec<Landing>,
}
impl Body {
    pub fn data_at(&self) -> usize { self.code.len().div_ceil(64) * 64 }
}

/// μ times the goal is at least the sum of these facts, each taken so often, and a rest that is above -μ.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Reason { pub times: i128, pub facts: Vec<(u32, i128)> }
/// Conclusions on the way, each with its reason and known from then on, and the reason for the goal itself.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Proof { pub first: Vec<(Sum, Reason)>, pub last: Reason }
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Way { Never(Proof), Names(Vec<Sum>) }
/// The one who knows. Every answer is checked, and `None` never makes anything acceptable.
pub trait Helper {
    fn reason(&mut self, s: &State, goal: &Sum) -> Option<Proof>;
    /// t, so that x - 2^w·t is the number itself, with or without a sign
    fn wrap(&mut self, s: &State, x: &Sum, w: u32, signed: bool) -> Option<Sum>;
    /// The same for a difference, which lies between -2^w and 2^w
    fn differ(&mut self, s: &State, d: &Sum, w: u32, equal: bool) -> Option<(Sum, bool)>;
    /// Which memory an address is in, and the t of the address
    fn memory(&mut self, s: &State, at: &Sum, size: u32, write: bool) -> Option<(usize, Sum)>;
    /// k, so that x is above 0 and below 2^k
    fn bits(&mut self, s: &State, x: &Sum) -> Option<u32>;
    /// The part of the data that is read there: from, to. What stands in it bounds what is read
    fn table(&mut self, s: &State, offset: &Sum, size: u32) -> Option<(usize, usize)>;
    /// Nobody gets here, or what the names of the landing are. No landing: only the first can be said.
    fn arrive(&mut self, s: &State, landing: Option<usize>) -> Option<Way>;
    /// Facts about a chosen value, which is the newest name
    fn choice(&mut self, s: &State, c: Cond, x: &Sum, y: &Sum) -> Option<Vec<Sum>>;
    /// What the free names of a function that is called stand for
    fn call(&mut self, s: &State, function: usize, inputs: &[Sum]) -> Option<Vec<Sum>>;
    /// Where, for a helper that keeps a record
    fn at(&mut self, _place: usize) {}
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Refusal { pub at: usize, pub why: Why, pub goal: Option<Sum> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    Instruction, Leaves, NoLanding, Landings, Padding, Arrival, NotShown, WrongReason, Memory, Permission, Aligned, Stack, Kept,
    NotEnding, Contract, CallUnknown, CallOrder, TooLarge, Divisor, Output, Data, Feature,
}
type Done<T> = Result<T, Refusal>;

#[derive(Clone, Debug)]
pub struct State {
    pub regs: Vec<Option<Sum>>,
    pub slots: Vec<Slot>,
    pub facts: Vec<Sum>,
    pub names: u32,
    pub flags: Option<(Sum, Sum, u32, bool)>,
    /// What the flags hold are the numbers themselves, read without a sign or with one
    pub plain: Option<bool>,
    /// A condition these flags were asked for, and a number that is 1 if it holds and 0 if not
    pub bit: Option<(Cond, Sum)>,
    /// The flags hold a comparison only if these facts hold, and otherwise these four bits
    pub also: Option<(Vec<Sum>, u8)>,
    /// Divisions made: a quotient, a divisor, and their product
    pub products: Vec<(Sum, Sum, Sum)>,
    /// Quotients that have a name already: of what, by 2^k, which name
    pub parts: Vec<(Sum, u32, u32)>,
}
#[derive(Clone, Debug)]
pub struct Region { pub base: Sum, pub bytes: Sum, pub element: u32, pub mode: Mode }
/// The names every place in a function shares: the stack pointer, the registers to be kept, the inputs, the free names.
pub struct Frame {
    pub start: State,
    pub regions: Vec<Region>,
    /// The names of the contract in the function: inputs, free names
    pub names: Vec<Sum>,
    /// The rounded stack pointer has a name of its own. Places below it are counted as if it had been moved as far as possible.
    pub round: Option<(u32, i64)>,
}
pub const STACK_NAME: u32 = 0;
pub const DATA_NAME: u32 = 1;
const FULL: i128 = (1 << 64) - 1;
const LONGEST: i128 = (1 << 63) - 1;

pub struct Checker<'a, H> {
    pub m: &'a Machine,
    pub all: &'a [Function],
    pub which: usize,
    pub body: &'a Body,
    pub contract: &'a Contract,
    pub frame: Frame,
    pub s: State,
    pub h: H,
    pub features: u32,
    pub at: usize,
    /// The numbers of the landing the current way began at, or nothing
    rank: Vec<Sum>,
    /// Calls seen
    called: usize,
}
/// What a contract lets a function know when it starts, or why the contract makes no sense.
pub fn frame(m: &Machine, c: &Contract, b: &Body) -> Option<Frame> {
    // Sums in a contract are about numbers, never about addresses or fractions. The output counts only in what it gives.
    let inputs = c.inputs.len() as u32;
    let number = |x: &Sum, out: bool| x.t.iter().all(|t| match c.inputs.get(t.0 as usize) {
        Some(k) => matches!(k, Kind::Number(..)),
        None => t.0 < inputs + c.free || out && t.0 == inputs + c.free && matches!(c.output, Some(Kind::Number(..))),
    });
    let bytes = |k: &Kind| match k { Kind::Memory { bytes, .. } => number(bytes, false), _ => true };
    if inputs > 64 || c.free > 64 || !c.inputs.iter().all(bytes) || !c.needs.iter().all(|x| number(x, false)) || !c.gives.iter().all(|x| number(x, true)) { return None }
    if let Some(Kind::Memory { .. } | Kind::Number(0..=7 | 9..=15 | 17..=31 | 33..=63 | 65.., _) | Kind::Fraction(0..=3 | 5..=7 | 9..)) = c.output { return None }
    // What a function gives is shown for a number that comes back. Without one nobody would look, so nothing may be promised.
    if !c.gives.is_empty() && !matches!(c.output, Some(Kind::Number(..))) { return None }
    if let Some(Kind::Same(i)) = c.output { if !matches!(c.inputs.get(i as usize), Some(Kind::Memory { .. })) { return None } }
    let mut s = State { regs: vec![None; REGS], slots: Vec::new(), facts: Vec::new(), names: 0, flags: None, plain: None, bit: None, also: None, products: Vec::new(), parts: Vec::new() };
    let stack = s.fresh(0, FULL)?;
    s.regs[m.stack as usize] = Some(stack.clone());
    let data = s.fresh(0, FULL)?;
    // What the caller keeps there is nobody's business, so nothing is said about it.
    for &r in m.kept { s.regs[r as usize] = Some(Sum::name(s.names)); s.names += 1; }
    let mut round = None;
    if b.round != (0, 0) {
        let (at, k) = b.round;
        if !(5..=12).contains(&k) || at > 0 || at < -(1 << 20) { return None }
        let x = s.fresh(0, FULL)?;
        round = Some((x.t[0].0, at - (1 << k) + 16 - (at + m.entry & 15)));
    }
    let mut at = 0;
    let mut floats = 0;
    let mut names = Vec::new();
    for k in &c.inputs {
        let mut place = || { let r = m.inputs.get(at).copied(); at += 1; r };
        match k {
            // A fraction is 4 or 8 bytes and rides in its own register, of which there are only so many.
            Kind::Fraction(4 | 8) => { floats += 1; if floats > 8 { return None } names.push(Sum::number(0)) }
            &Kind::Number(w @ (8 | 16 | 32 | 64), signed) => {
                let low = if signed { -(1 << (w - 1)) } else { 0 };
                let x = s.fresh(low, low + (1 << w) - 1)?;
                // What stands above a narrow number is not defined.
                let above = if w < 64 { s.fresh(0, 1 << (64 - w))? } else { Sum::number(0) };
                s.regs[place()? as usize] = Some(x.plus(&above, 1 << w)?);
                names.push(x);
            }
            Kind::Memory { .. } => { let x = s.fresh(0, FULL)?; s.regs[place()? as usize] = Some(x.clone()); names.push(x); }
            _ => return None,
        }
    }
    for _ in 0..c.free { names.push(s.fresh(0, FULL)?) }
    let own = |x: &Sum| x.replace(|n| names.get(n as usize).cloned());
    let mut regions = Vec::new();
    for (k, base) in c.inputs.iter().zip(&names) {
        if let Kind::Memory { element, bytes, mode } = k {
            if !matches!(element, 1 | 2 | 4 | 8 | 16 | 32 | 64) { return None }
            let bytes = own(bytes)?;
            s.know(bytes.clone())?;
            s.know(Sum::number(LONGEST).sub(&bytes)?)?;
            s.know(Sum::number(FULL).sub(base)?.sub(&bytes)?)?;
            regions.push(Region { base: base.clone(), bytes, element: *element, mode: *mode });
        }
    }
    for n in &c.needs { let n = own(n)?; s.know(n)? }
    for (x, k) in &b.parts {
        if *k > 63 || x.t.iter().any(|t| t.0 >= s.names) { return None }
        let q = Sum::name(s.names);
        s.parts.push((x.clone(), *k, s.names));
        s.names += 1;
        let low = x.plus(&q, -(1 << k))?;
        s.know(low.clone())?;
        s.know(Sum::number((1 << k) - 1).sub(&low)?)?;
    }
    let (from, to) = b.locals;
    if !(from <= to && to <= 0) || from < -b.stack || from & 15 != -m.entry & 15 && from != to { return None }
    let place = match round { Some((x, zero)) if to > zero || from > zero => { if from != to { return None } Sum::name(x) } Some((x, zero)) => Sum::name(x).shift((from - zero) as i128)?, None => stack.shift(from as i128)? };
    regions.push(Region { base: place, bytes: Sum::number((to - from) as i128), element: 16, mode: Mode::Write });
    regions.push(Region { base: data, bytes: Sum::number(b.data.len() as i128), element: 64, mode: Mode::Read });
    Some(Frame { start: s, regions, names, round })
}

impl State {
    pub fn know(&mut self, fact: Sum) -> Option<()> { self.facts.push(fact.tight()); Some(()) }
    pub fn fresh(&mut self, low: i128, high: i128) -> Option<Sum> {
        let x = Sum::name(self.names);
        self.names = self.names.checked_add(1)?;
        self.know(x.shift(-low)?)?;
        self.know(Sum::number(high).sub(&x)?)?;
        Some(x)
    }
    fn read(&mut self, r: Reg) -> Option<Sum> {
        if self.regs[r as usize].is_none() { let v = self.fresh(0, FULL)?; self.regs[r as usize] = Some(v); }
        self.regs[r as usize].clone()
    }
}

impl<'a, H: Helper> Checker<'a, H> {
    pub fn new(m: &'a Machine, all: &'a [Function], which: usize, h: H) -> Done<Self> {
        let no = |why| Refusal { at: 0, why, goal: None };
        let f = all.get(which).ok_or(no(Why::Contract))?;
        let body = f.body.as_ref().ok_or(no(Why::Contract))?;
        let frame = frame(m, &f.contract, body).ok_or(no(Why::Contract))?;
        let s = frame.start.clone();
        Ok(Checker { m, all, which, body, contract: &f.contract, frame, s, h, features: 0, at: 0, rank: Vec::new(), called: 0 })
    }
    fn no<T>(&self, why: Why) -> Done<T> { Err(Refusal { at: self.at, why, goal: None }) }
    fn sum(&self, s: Option<Sum>) -> Done<Sum> { s.ok_or(Refusal { at: self.at, why: Why::TooLarge, goal: None }) }
    fn some<T>(&self, s: Option<T>) -> Done<T> { s.ok_or(Refusal { at: self.at, why: Why::TooLarge, goal: None }) }

    /// The goal is not negative. The only place where anything is ever shown.
    fn show(&mut self, goal: &Sum) -> Done<()> {
        // 8·x + 3 is not negative exactly if x is not: whole numbers.
        let goal = goal.clone().tight();
        if goal.is_number() && goal.c >= 0 { return Ok(()) }
        match self.h.reason(&self.s, &goal) {
            None => Err(Refusal { at: self.at, why: Why::NotShown, goal: Some(goal) }),
            Some(p) => if self.follows(&goal, &p) { Ok(()) } else { self.no(Why::WrongReason) },
        }
    }
    /// The helper may only speak of names that exist.
    fn knows(&self, x: &Sum) -> bool { x.t.last().is_none_or(|t| t.0 < self.s.names) }
    fn follows(&mut self, goal: &Sum, p: &Proof) -> bool {
        for (fact, r) in &p.first {
            if !self.knows(fact) || !holds(&self.s.facts, fact, r) { return false }
            let _ = self.s.know(fact.clone());
        }
        holds(&self.s.facts, goal, &p.last)
    }
    /// The number that the lowest w bits of x are, if the helper knows how to say it.
    fn exact(&mut self, x: &Sum, w: u32, signed: bool) -> Done<Option<Sum>> {
        let Some(t) = self.h.wrap(&self.s, x, w, signed).filter(|t| self.knows(t)) else { return Ok(None) };
        let v = self.sum(x.plus(&t, -(1 << w)))?;
        let low = if signed { -(1i128 << (w - 1)) } else { 0 };
        let (a, b) = (self.sum(v.shift(-low))?, self.sum(Sum::number(low + (1 << w) - 1).sub(&v))?);
        self.show(&a)?;
        self.show(&b)?;
        Ok(Some(v))
    }
    /// The lowest w bits of x as a number. If it is not known how often 2^w fits, that gets a name.
    fn exact_or_new(&mut self, x: &Sum, w: u32) -> Done<Sum> {
        if let Some(v) = self.exact(x, w, false)? { return Ok(v) }
        if !simple(x) { let v = self.s.fresh(0, (1 << w) - 1); return self.sum(v) }
        let low = self.split(x, w)?.1;
        if x.t.len() < 2 { Ok(low) } else { self.named(&low, w) }
    }
    /// A long sum of w bits gets a name, so that what is made of it stays short.
    fn named(&mut self, x: &Sum, w: u32) -> Done<Sum> {
        let v = self.s.fresh(0, (1 << w) - 1);
        let v = self.sum(v)?;
        for f in [v.sub(x), x.sub(&v)] { let f = self.sum(f)?; let _ = self.s.know(f); }
        Ok(v)
    }
    /// x = 2^k · quotient + rest, the rest between 0 and 2^k - 1. Gives both.
    fn split(&mut self, x: &Sum, k: u32) -> Done<(Sum, Sum)> {
        let z = 1i128 << k;
        // What is a multiple of 2^k anyway belongs to the quotient.
        let whole = Sum { c: x.c.div_euclid(z), t: x.t.iter().filter(|t| t.1 % z == 0).map(|t| (t.0, t.1 / z)).collect() };
        let open = self.sum(x.plus(&whole, -z))?;
        if open.is_number() { return Ok((whole, open)) }
        if let Some(p) = self.s.parts.iter().find(|p| p.1 == k && p.0 == open) {
            let q = Sum::name(p.2);
            return Ok((self.sum(whole.add(&q))?, self.sum(open.plus(&q, -z))?));
        }
        let q = Sum::name(self.s.names);
        self.s.parts.push((open.clone(), k, self.s.names));
        self.s.names = self.some(self.s.names.checked_add(1))?;
        let rest = self.sum(open.plus(&q, -z))?;
        let high = self.sum(Sum::number(z - 1).sub(&rest))?;
        let _ = self.s.know(rest.clone());
        let _ = self.s.know(high);
        Ok((self.sum(whole.add(&q))?, rest))
    }
    fn signed_or_new(&mut self, x: &Sum, w: u32) -> Done<Sum> {
        if let Some(v) = self.exact(x, w, true)? { return Ok(v) }
        let half = 1i128 << (w - 1);
        if !simple(x) { let v = self.s.fresh(-half, half - 1); return self.sum(v) }
        // Half a turn on, it is a number without a sign.
        let x = self.sum(x.shift(half))?;
        let v = self.split(&x, w)?.1;
        self.sum(v.shift(-half))
    }
    /// Before an order is asked for, both sides become the numbers that are compared.
    pub fn compare(&mut self, c: Cond) -> Done<()> {
        use Cond::*;
        let signed = match c { Below | BelowEq | Above | AboveEq => false, Less | LessEq | Greater | GreaterEq | Minus | Plus => true, _ => return Ok(()) };
        let Some((x, y, w, full)) = self.s.flags.clone() else { return Ok(()) };
        if !full || self.s.plain == Some(signed) || matches!(c, Minus | Plus) && y != Sum::number(0) { return Ok(()) }
        let (x, y) = if signed { (self.signed_or_new(&x, w)?, self.signed_or_new(&y, w)?) } else { (self.exact_or_new(&x, w)?, self.exact_or_new(&y, w)?) };
        self.s.flags = Some((x, y, w, full));
        self.s.plain = Some(signed);
        Ok(())
    }
    fn lin(&mut self, e: &Lin) -> Done<Sum> {
        let mut s = Sum::number(e.c as i128);
        for &(r, k) in &e.t {
            if k != 0 { let v = self.s.read(r); let v = self.sum(v)?; s = self.sum(s.plus(&v, k as i128))? }
        }
        if e.here {
            // Only the data can be named, never the code.
            let at = self.body.data_at() as i128;
            if !s.is_number() || s.c < at || s.c > at + self.body.data.len() as i128 { return self.no(Why::Data) }
            s = self.sum(Sum::name(DATA_NAME).shift(s.c - at))?;
        }
        Ok(s)
    }
    fn stack(&mut self) -> Done<i64> {
        let v = self.s.read(self.m.stack);
        let v = self.sum(v)?;
        match self.place(&v)? { Some(v) if v.abs() < 1 << 40 => Ok(v as i64), _ => self.no(Why::Stack) }
    }
    /// An address at a fixed distance from the stack pointer at the start, or from the rounded one. The parts above and
    /// below the place where it was rounded have nothing in common, and the lower one is counted as low as it can be.
    pub fn place(&self, a: &Sum) -> Done<Option<i128>> {
        let own = self.sum(a.sub(&Sum::name(STACK_NAME)))?;
        let Some((x, zero)) = self.frame.round else { return Ok(if own.is_number() { Some(own.c) } else { None }) };
        if own.is_number() { return Ok(if own.c >= self.body.round.0 as i128 { Some(own.c) } else { None }) }
        let low = self.sum(a.sub(&Sum::name(x)))?;
        Ok(if low.is_number() && low.c <= 0 { Some(low.c + zero as i128) } else { None })
    }
    /// The stack pointer has moved.
    fn moved(&mut self) -> Done<()> {
        let sp = self.stack()?;
        if sp > 0 || -sp > self.body.stack || sp & (self.m.level - 1) != 0 { return self.no(Why::Stack) }
        // What is below can be overwritten at any time.
        self.s.slots.retain(|s| s.at >= sp - self.m.red);
        Ok(())
    }
    /// Which memory? Its own stack at a known place, or a region with a reason. Gives the place in the stack.
    fn reach(&mut self, a: &Sum, size: u32, write: bool, align: u32, shared: bool) -> Done<Result<i64, (usize, Sum)>> {
        let locals = self.body.locals;
        let own = self.place(a)?;
        let sp = self.stack()?;
        if let (Some(from), false) = (own, shared) {
            let to = from + size as i128;
            if from >= locals.1 as i128 || to <= locals.0 as i128 {
                // The address to return to may be read. What is below the rounded pointer must not reach above it.
                let low = self.frame.round.is_some_and(|r| from < self.body.round.0 as i128 && to > r.1 as i128);
                if from < (sp - self.m.red) as i128 || to > if write { 0 } else { self.m.pushed as i128 } || from < -(self.body.stack as i128) || low { return self.no(Why::Stack) }
                let zero = self.frame.round.filter(|r| from <= r.1 as i128 && align as i128 <= 1 << self.body.round.1).map(|r| r.1 as i128);
                if align > 16 && zero.is_none() || (from - zero.unwrap_or(-(self.m.entry as i128))) & (align.max(1) as i128 - 1) != 0 { return self.no(Why::Aligned) }
                return Ok(Ok(from as i64));
            }
        }
        let Some((k, t)) = self.h.memory(&self.s, a, size, write).filter(|m| self.knows(&m.1)) else { return self.no(Why::Memory) };
        let Some(r) = self.frame.regions.get(k).cloned() else { return self.no(Why::Memory) };
        // The part of the stack lent as memory is there only while the stack pointer is below it.
        if k + 2 == self.frame.regions.len() && sp - self.m.red > locals.0 { return self.no(Why::Stack) }
        match (r.mode, write, shared) {
            (Mode::Shared, _, _) => if align < size || size > 8 { return self.no(Why::Aligned) },
            (_, _, true) | (Mode::Read, true, _) => return self.no(Why::Permission),
            _ => {}
        }
        let offset = self.sum(a.sub(&r.base).and_then(|o| o.plus(&t, -(1 << 64))))?;
        let rest = self.sum(r.bytes.sub(&offset).and_then(|x| x.shift(-(size as i128))))?;
        self.show(&offset)?;
        self.show(&rest)?;
        if align > 1 {
            let z = align as i128 - 1;
            if r.element < align || offset.c & z != 0 || offset.t.iter().any(|t| t.1 & z != 0) { return self.no(Why::Aligned) }
        }
        Ok(Err((k, offset)))
    }
    /// Shared memory needs every access to be aligned.
    fn natural(&self, a: &Sum, size: u32) -> u32 {
        let shared = self.frame.regions.iter().any(|r| r.mode == Mode::Shared && r.base.t.iter().all(|t| a.of(t.0) == t.1));
        if shared { size } else { 1 }
    }
    fn forget(&mut self, from: i64, size: i64) { self.s.slots.retain(|s| s.at + s.size as i64 <= from || s.at >= from + size) }
    fn put(&mut self, r: Reg, v: Sum) -> Done<()> {
        // Long sums cost time and say little.
        self.s.regs[r as usize] = if simple(&v) { Some(v) } else { None };
        if r == self.m.stack { self.moved() } else { Ok(()) }
    }

    /// What a condition tells about two numbers, as facts.
    pub fn learn(&mut self, c: Cond) -> Done<Vec<Sum>> {
        let Some((before, bits)) = self.s.also.clone() else { return self.told(c) };
        // If the four bits do not fulfil the condition, both comparisons were made, and both say something.
        if c.among(bits) != Some(false) { return Ok(Vec::new()) }
        let mut all = self.told(c)?;
        all.extend(before);
        Ok(all)
    }
    fn told(&mut self, c: Cond) -> Done<Vec<Sum>> {
        use Cond::*;
        let Some((x, y, w, full)) = self.s.flags.clone() else { return Ok(Vec::new()) };
        let none = Ok(Vec::new());
        // The sign of a difference is that of the number only if zero was taken away.
        let c = match c { Minus if full && y == Sum::number(0) => Less, Plus if full && y == Sum::number(0) => GreaterEq, Minus | Plus => Unknown, c => c };
        match c {
            Unknown => none,
            Eq | Ne => {
                let d = self.sum(y.sub(&x))?;
                let Some((t, positive)) = self.h.differ(&self.s, &d, w, c == Eq).filter(|t| self.knows(&t.0)) else { return none };
                let d = self.sum(d.plus(&t, -(1 << w)))?;
                let (a, b) = (self.sum(d.shift((1 << w) - 1))?, self.sum(Sum::number((1 << w) - 1).sub(&d))?);
                self.show(&a)?;
                self.show(&b)?;
                let n = self.sum(d.times(-1))?;
                if c == Eq { return Ok(vec![d, n]) }
                let d = if positive { d } else { n };
                self.show(&d)?;
                Ok(vec![self.sum(d.shift(-1))?])
            }
            _ if !full => none,
            _ => {
                if self.s.plain != Some(matches!(c, Less | LessEq | Greater | GreaterEq)) { return none }
                let (small, large, strict) = match c {
                    Below | Less => (x, y, 1), BelowEq | LessEq => (x, y, 0), Above | Greater => (y, x, 1), _ => (y, x, 0),
                };
                let d = self.sum(large.sub(&small))?;
                let mut told = vec![self.sum(d.shift(-strict))?];
                // Without a sign, what is above something is above 0. This follows from the first, but is asked for often.
                if self.s.plain == Some(false) && strict == 1 && !small.is_number() && !large.is_number() { told.push(self.sum(large.shift(-1))?) }
                Ok(told)
            }
        }
    }
    /// Two sums that are the same number: written the same, or neither is larger.
    fn same(&mut self, a: &Sum, b: &Sum) -> Done<()> {
        if a.same_word(b) { return Ok(()) }
        let (d, n) = (self.sum(a.sub(b))?, self.sum(b.sub(a))?);
        self.show(&d)?;
        self.show(&n)
    }
    fn arrive(&mut self, to: i64) -> Done<()> {
        let all = &self.body.landings;
        let i = all.binary_search_by(|l| (l.at as i64).cmp(&to)).ok();
        let shared = self.frame.start.names;
        let names = match self.h.arrive(&self.s, i) {
            None => return self.no(Why::Arrival),
            Some(Way::Never(p)) => return if self.follows(&Sum::number(-1), &p) { Ok(()) } else { self.no(Why::WrongReason) },
            Some(Way::Names(n)) => if n.iter().all(|x| self.knows(x)) { n } else { return self.no(Why::Arrival) },
        };
        let Some(l) = i.and_then(|i| all.get(i)) else { return self.no(Why::NoLanding) };
        if names.len() != l.names as usize { return self.no(Why::Arrival) }
        let at = |x: &Sum| x.replace(|n| if n < shared { Some(Sum::name(n)) } else { names.get((n - shared) as usize).cloned() });
        for (r, v) in &l.regs {
            let have = self.s.read(*r);
            let have = self.sum(have)?;
            let v = self.sum(at(v))?;
            self.same(&have, &v)?;
        }
        for s in &l.slots {
            let v = self.sum(at(&s.value))?;
            let Some(have) = self.s.slots.iter().find(|h| h.at == s.at && h.size == s.size).map(|h| h.value.clone()) else { return self.no(Why::Arrival) };
            self.same(&have, &v)?;
        }
        let known = self.s.facts.len();
        let mut shown = Vec::new();
        for f in &l.facts { let g = self.sum(at(f))?; self.show(&g)?; shown.push(g) }
        if self.body.ends {
            // What was just shown may be used.
            for g in shown { let _ = self.s.know(g); }
            let mut falls = self.rank.is_empty();
            let mut new = Vec::new();
            for r in &l.rank { let g = self.sum(at(r))?; self.show(&g)?; new.push(g) }
            // The first number that differs is smaller. All before it are not larger.
            for (old, new) in self.rank.clone().iter().zip(&new) {
                if falls { break }
                let d = self.sum(old.sub(new))?;
                if d.is_number() && d.c == 0 { continue }
                let less = self.sum(d.shift(-1))?.tight();
                if less.is_number() { if less.c >= 0 { falls = true } else { self.show(&d)? } }
                else if let Some(p) = self.h.reason(&self.s, &less) { if self.follows(&less, &p) { falls = true } else { return self.no(Why::WrongReason) } }
                else { self.show(&d)? }
            }
            if !falls || l.rank.is_empty() { return self.no(Why::NotEnding) }
            self.s.facts.truncate(known);
        }
        Ok(())
    }
    pub fn land(&mut self, i: usize) {
        let l = &self.body.landings[i];
        self.s.names = self.frame.start.names + l.names;
        self.s.facts.truncate(0);
        self.s.facts.extend(self.frame.start.facts.iter().cloned());
        self.s.facts.extend(l.facts.iter().cloned().map(Sum::tight));
        self.s.flags = None;
        self.s.plain = None;
        self.s.bit = None;
        self.s.also = None;
        self.s.products.clear();
        self.s.parts.clone_from(&self.frame.start.parts);
        self.s.slots = l.slots.clone();
        for r in &mut self.s.regs { *r = None }
        for (r, v) in &l.regs { self.s.regs[*r as usize] = Some(v.clone()) }
        self.rank = l.rank.clone();
    }

    /// `pushed`: what the call itself puts on the stack.
    fn call(&mut self, pushed: i64) -> Done<()> {
        let Some(&(_, f)) = self.body.calls.iter().find(|c| c.0 == self.at) else { return self.no(Why::CallUnknown) };
        // A loader fills in the distance of a near call or jump, writing over just those bytes. A shorter jump (a 2-byte
        // `eb` on x86-64) where a call belongs would leave the checked bytes behind it for the loader to overwrite. The
        // instruction at the call must be exactly the near call or jump the loader patches, so decode it again and measure.
        if (self.m.decode)(&self.body.code, self.at, &mut alloc::vec![]) != Some(self.m.call) { return self.no(Why::CallUnknown) }
        self.called += 1;
        // Only functions before this one, so nothing calls itself.
        if f >= self.which { return self.no(Why::CallOrder) }
        let g = &self.all[f];
        let sp = self.stack()?;
        if (sp - pushed) & 15 != 0 { return self.no(Why::Stack) }
        let deep = match &g.body {
            Some(b) => {
                if self.body.ends && !b.ends { return self.no(Why::NotEnding) }
                // What the callee's instructions need, the caller needs too, so whoever reads its features is not misled.
                self.features |= b.features;
                if self.features & !self.body.features != 0 { return self.no(Why::Feature) }
                b.stack
            }
            // Nobody has looked at a function that is given. So nothing that calls one is said to end. How much of the stack
            // it may use has no place in the file: it is 4096 bytes for all.
            None => { if self.body.ends { return self.no(Why::NotEnding) } 4096 }
        };
        if deep - sp + pushed > self.body.stack { return self.no(Why::Stack) }
        let c = &g.contract;
        let mut at = 0;
        let mut names = Vec::new();
        for k in &c.inputs {
            if let Kind::Fraction(_) = k { names.push(Sum::number(0)); continue }
            let Some(&r) = self.m.inputs.get(at) else { return self.no(Why::Contract) };
            at += 1;
            let v = self.s.read(r);
            let v = self.sum(v)?;
            names.push(match k {
                &Kind::Number(w, signed) => match self.exact(&v, w, signed)? { Some(v) => v, None => { let low = if signed { -(1 << (w - 1)) } else { 0 }; let v = self.s.fresh(low, low + (1 << w) - 1); self.sum(v)? } },
                _ => v,
            });
        }
        let Some(free) = self.h.call(&self.s, f, &names) else { return self.no(Why::Arrival) };
        if free.len() != c.free as usize || !free.iter().all(|x| self.knows(x)) { return self.no(Why::Arrival) }
        for x in &free { self.show(x)?; let r = self.sum(Sum::number(FULL).sub(x))?; self.show(&r)? }
        names.extend(free);
        let own = |x: &Sum, names: &[Sum]| x.replace(|n| names.get(n as usize).cloned());
        for (k, base) in c.inputs.iter().zip(names.clone()) {
            let Kind::Memory { element, bytes, mode } = k else { continue };
            let bytes = self.sum(own(bytes, &names))?;
            let Some((i, t)) = self.h.memory(&self.s, &base, 0, *mode == Mode::Write).filter(|m| self.knows(&m.1)) else { return self.no(Why::Memory) };
            let Some(r) = self.frame.regions.get(i).cloned() else { return self.no(Why::Memory) };
            if i + 2 == self.frame.regions.len() && sp > self.body.locals.0 { return self.no(Why::Stack) }
            if r.mode != *mode && !(r.mode == Mode::Write && *mode == Mode::Read) { return self.no(Why::Permission) }
            let offset = self.sum(base.sub(&r.base).and_then(|o| o.plus(&t, -(1 << 64))))?;
            let rest = self.sum(r.bytes.sub(&offset).and_then(|x| x.sub(&bytes)))?;
            self.show(&offset)?;
            self.show(&bytes)?;
            self.show(&rest)?;
            let z = *element as i128 - 1;
            if r.element < *element || offset.c & z != 0 || offset.t.iter().any(|t| t.1 & z != 0) { return self.no(Why::Aligned) }
        }
        for n in &c.needs { let g = self.sum(own(n, &names))?; self.show(&g)? }
        for r in 0..REGS { if r != self.m.stack as usize && !self.m.kept.contains(&(r as u8)) { self.s.regs[r] = None } }
        self.s.flags = None;
        self.s.bit = None;
        self.s.also = None;
        self.s.slots.retain(|s| s.at >= sp);
        if let Some(Kind::Number(w, signed)) = c.output {
            let low = if signed { -(1 << (w - 1)) } else { 0 };
            let v = self.s.fresh(low, low + (1 << w) - 1);
            let v = self.sum(v)?;
            names.push(v.clone());
            for g in &c.gives { let g = self.sum(own(g, &names))?; let _ = self.s.know(g); }
            let r = if w < 64 { let a = self.s.fresh(0, 1 << (64 - w)); let a = self.sum(a)?; self.sum(v.plus(&a, 1 << w))? } else { v };
            self.put(self.m.output, r)?;
        }
        if let Some(Kind::Same(i)) = c.output { self.put(self.m.output, names[i as usize].clone())? }
        Ok(())
    }
    fn finish(&mut self) -> Done<()> {
        if self.stack()? != 0 { return self.no(Why::Stack) }
        for &r in self.m.kept {
            let v = self.s.read(r);
            if !self.sum(v)?.same_word(self.frame.start.regs[r as usize].as_ref().unwrap_or(&Sum::default())) { return self.no(Why::Kept) }
        }
        if let Some(Kind::Same(i)) = self.contract.output {
            let v = self.s.read(self.m.output);
            if !self.sum(v)?.same_word(&self.frame.names[i as usize]) { return self.no(Why::Output) }
        }
        if let (Some(Kind::Number(w, signed)), false) = (&self.contract.output, self.contract.gives.is_empty()) {
            let v = self.s.read(self.m.output);
            let v = self.sum(v)?;
            let Some(v) = self.exact(&v, *w, *signed)? else { return self.no(Why::Output) };
            let mut names = self.frame.names.clone();
            names.push(v);
            for g in &self.contract.gives.clone() { let g = self.sum(g.replace(|n| names.get(n as usize).cloned()))?; self.show(&g)? }
        }
        Ok(())
    }

    /// One operation. False: the way ends here.
    pub fn step(&mut self, op: &Op) -> Done<bool> {
        match *op {
            Op::Set(r, e, w) => {
                let v = self.lin(&e)?;
                let v = if w == 64 { v } else { self.exact_or_new(&v, w)? };
                self.put(r, v)?;
            }
            Op::Any(r, most) => { let v = self.s.fresh(0, most as i128); let v = self.sum(v)?; self.put(r, v)? }
            Op::Split(r, x, w, k, part) => {
                let e = self.lin(&x)?;
                if let (Some((x, _)), Part::Align, 64) = (self.frame.round, part, w) {
                    if self.body.round.1 == k && self.sum(e.sub(&Sum::name(STACK_NAME)))? == Sum::number(self.body.round.0 as i128) { self.put(r, Sum::name(x))?; return Ok(true) }
                }
                // For the low part, and for the upper part in place in a full register, a multiple of 2^64 does not matter.
                let v = match part {
                    Part::Low => e,
                    Part::Align if w == 64 => e,
                    Part::Signed => self.signed_or_new(&e, w)?,
                    _ => self.exact_or_new(&e, w)?,
                };
                let (q, low) = self.split(&v, k)?;
                let v = match part { Part::Shift => q, Part::Low if low.t.iter().any(|t| self.frame.regions.iter().any(|r| r.base.of(t.0) != 0)) => self.named(&low, k)?, Part::Low => low, Part::Align => self.sum(q.times(1 << k))?, Part::Signed if w == 64 => q, Part::Signed => self.exact_or_new(&q, w)? };
                self.put(r, v)?;
            }
            Op::Sign(r, x, w, to) => {
                let x = self.lin(&x)?;
                let v = self.signed_or_new(&x, w)?;
                let v = if to == 64 { v } else { self.exact_or_new(&v, to)? };
                self.put(r, v)?;
            }
            Op::Bits(r, x, y, w, join) => {
                let (x, y) = (self.lin(&x)?, self.lin(&y)?);
                let x = self.exact_or_new(&x, w)?;
                let y = if x == y { x.clone() } else { self.exact_or_new(&y, w)? };
                if join == Join::Or && y.is_number() && y.c > 0 {
                    // Only bits below 2^k are set. If those of x are known, so is the result.
                    let k = 128 - (y.c as u128).leading_zeros();
                    let (_, low) = self.split(&x, k)?;
                    if low.is_number() { let v = self.sum(x.shift((low.c | y.c) - low.c))?; self.put(r, v)?; return Ok(true) }
                }
                if join == Join::Xor && y.is_number() && y.c > 0 && y.c & (y.c + 1) == 0 {
                    // All of the lowest bits are turned over: what they were is taken from the largest number they can be.
                    let k = 128 - (y.c as u128).leading_zeros();
                    if let Some(low) = self.exact(&x, k, false)? { let v = self.sum(x.plus(&low, -2).and_then(|v| v.shift(y.c)))?; self.put(r, v)?; return Ok(true) }
                }
                let v = self.s.fresh(0, (1 << w) - 1);
                let v = self.sum(v)?;
                // and: at most each. or: at least each. or, exclusive or: at most the sum.
                let facts = match join { Join::And | Join::Under => vec![x.sub(&v), y.sub(&v)], Join::Or => vec![v.sub(&x), v.sub(&y), x.add(&y).and_then(|s| s.sub(&v))], Join::Xor => vec![x.add(&y).and_then(|s| s.sub(&v))] };
                for f in facts { let f = self.sum(f)?; let _ = self.s.know(f); }
                self.put(r, v)?;
            }
            Op::Times(r, x, y, w) => {
                let (x, y) = (self.lin(&x)?, self.lin(&y)?);
                let known = self.s.products.iter().find(|p| p.0 == x && p.1 == y || p.0 == y && p.1 == x).map(|p| p.2.clone());
                let v = if known.is_some() { known } else if y.is_number() { x.times(y.c) } else if x.is_number() { y.times(x.c) } else { None };
                let v = match v { Some(v) if w == 64 => v, Some(v) => self.exact_or_new(&v, w)?, None => { let v = self.s.fresh(0, (1 << w) - 1); self.sum(v)? } };
                self.put(r, v)?;
            }
            Op::Find(r, x, w, defined) => {
                let x = self.lin(&x)?;
                let v = match self.exact(&x, w, false)? {
                    None => None,
                    Some(x) => match self.h.bits(&self.s, &x) {
                        Some(k @ 1..=64) => {
                            let (a, b) = (self.sum(x.shift(-1))?, self.sum(Sum::number((1 << k) - 1).sub(&x))?);
                            self.show(&a)?;
                            self.show(&b)?;
                            Some(k as i128 - 1)
                        }
                        _ => None,
                    },
                };
                let most = v.unwrap_or(if defined { w as i128 } else { (1 << 64) - 1 }); // x86: for 0 all 64 bits stay as they were
                let v = self.s.fresh(0, most);
                let v = self.sum(v)?;
                self.put(r, v)?;
            }
            Op::Top(r, x, w) => {
                let x = self.lin(&x)?;
                let most = match self.exact(&x, w, false)? {
                    Some(x) if self.h.bits(&self.s, &x).is_some() => { let a = self.sum(x.shift(-1))?; self.show(&a)?; w as i128 - 1 }
                    _ => FULL,
                };
                let v = self.s.fresh(0, most);
                let v = self.sum(v)?;
                self.put(r, v)?;
            }
            Op::Needs(f) => { self.features |= f; if self.features & !self.body.features != 0 { return self.no(Why::Feature) } }
            Op::Span(a, n, unit, write) => {
                let (a, n) = (self.lin(&a)?, self.lin(&n)?);
                let Some(n) = self.exact(&n, 64, false)? else { return self.no(Why::Memory) };
                let bytes = self.sum(n.times(unit as i128))?;
                let Some((k, t)) = self.h.memory(&self.s, &a, 0, write).filter(|m| self.knows(&m.1)) else { return self.no(Why::Memory) };
                let Some(r) = self.frame.regions.get(k).cloned() else { return self.no(Why::Memory) };
                if k + 2 == self.frame.regions.len() && self.stack()? - self.m.red > self.body.locals.0 { return self.no(Why::Stack) }
                if r.mode == Mode::Shared || write && r.mode == Mode::Read { return self.no(Why::Permission) }
                let offset = self.sum(a.sub(&r.base).and_then(|o| o.plus(&t, -(1 << 64))))?;
                let rest = self.sum(r.bytes.sub(&offset).and_then(|x| x.sub(&bytes)))?;
                self.show(&offset)?;
                self.show(&rest)?;
            }
            Op::Load(r, a, size, sign) => {
                let a = self.lin(&a)?;
                let n = self.natural(&a, size);
                let v = match self.reach(&a, size, false, n, false)? {
                    Ok(at) => match self.s.slots.iter().find(|s| s.at == at && s.size == size) {
                        Some(s) if size == 8 => Some(s.value.clone()),
                        // Four bytes are known as the lowest 32 bits of a sum.
                        Some(s) if size == 4 && sign == 0 => { let v = s.value.clone(); Some(self.exact_or_new(&v, 32)?) }
                        _ => None,
                    },
                    Err((k, offset)) if k + 1 == self.frame.regions.len() && sign == 0 && size <= 8 => match self.h.table(&self.s, &offset, size) {
                        Some((from, to)) => {
                            let (a, b) = (self.sum(offset.shift(-(from as i128)))?, self.sum(Sum::number(to as i128 - size as i128).sub(&offset))?);
                            self.show(&a)?;
                            self.show(&b)?;
                            let z = size as i128;
                            let Some(t) = self.body.data.get(from..to) else { return self.no(Why::Data) };
                            if a.c % z != 0 || a.t.iter().any(|t| t.1 % z != 0) || t.len() % size as usize != 0 { return self.no(Why::Data) }
                            let most = t.chunks(size as usize).map(|b| b.iter().rev().fold(0i128, |v, b| v << 8 | *b as i128)).max().unwrap_or(0);
                            let v = self.s.fresh(0, most);
                            Some(self.sum(v)?)
                        }
                        None => None,
                    },
                    Err(_) => None,
                };
                let v = match v {
                    Some(v) => v,
                    None if sign == 64 => { let h = 1i128 << (size * 8 - 1); let v = self.s.fresh(-h, h - 1); self.sum(v)? }
                    None => { let v = self.s.fresh(0, if sign == 32 { (1 << 32) - 1 } else { (1i128 << (size * 8)) - 1 }); self.sum(v)? }
                };
                self.put(r, v)?;
            }
            Op::Store(a, size, v) => {
                let a = self.lin(&a)?;
                let v = match v { Some(v) => Some(self.lin(&v)?), None => None };
                let n = self.natural(&a, size);
                if let Ok(at) = self.reach(&a, size, true, n, false)? {
                    self.forget(at, size as i64);
                    if let (Some(value), 4 | 8) = (v, size) { self.s.slots.push(Slot { at, size, value }) }
                }
            }
            Op::Touch { at, size, write, align } => {
                let a = self.lin(&at)?;
                if let (Ok(at), true) = (self.reach(&a, size, write, align, false)?, write) { self.forget(at, size as i64) }
            }
            Op::Atomic(a, size) => { let a = self.lin(&a)?; let _ = self.reach(&a, size, true, size, true)?; }
            Op::Flags(x, y, w, full) => { let (x, y) = (self.lin(&x)?, self.lin(&y)?); self.s.flags = Some((x, y, w, full)); self.s.plain = None; self.s.bit = None; self.s.also = None }
            Op::Also(c, x, y, w, full, bits) => {
                self.compare(c)?;
                let before = self.learn(c)?;
                let (x, y) = (self.lin(&x)?, self.lin(&y)?);
                self.s.flags = Some((x, y, w, full)); self.s.plain = None; self.s.bit = None; self.s.also = Some((before, bits));
            }
            Op::NoFlags => { self.s.flags = None; self.s.plain = None; self.s.bit = None; self.s.also = None }
            // The last call can be a jump: the function called returns for this one.
            Op::Go(_) if self.body.calls.iter().any(|c| c.0 == self.at) => { if self.stack()? != 0 { return self.no(Why::Stack) } self.call(0)?; self.finish()?; return Ok(false) }
            Op::Go(to) => { self.arrive(to)?; return Ok(false) }
            Op::Jump(c, to) => {
                self.compare(c)?;
                let known = self.s.facts.len();
                let taken = self.learn(c)?;
                for f in taken { let _ = self.s.know(f); }
                self.arrive(to)?;
                self.s.facts.truncate(known);
                let other = self.learn(c.not())?;
                for f in other { let _ = self.s.know(f); }
            }
            Op::Pick(r, c, x, y, w) => {
                let (x, y) = (self.lin(&x)?, self.lin(&y)?);
                let (x, y) = if w == 64 { (x, y) } else { (self.exact_or_new(&x, w)?, self.exact_or_new(&y, w)?) };
                self.compare(c)?;
                // Values a fixed distance apart: the second, and that distance once or not at all, as the condition holds or not.
                let apart = x.sub(&y).filter(Sum::is_number).map(|d| d.c);
                let asked = match &self.s.bit { Some((b, v)) if *b == c => Some(v.clone()), Some((b, v)) if *b == c.not() => Some(self.sum(Sum::number(1).sub(v))?), _ => None };
                let v = match (apart, asked) {
                    (Some(0), _) => x,
                    // The same question has the same answer.
                    (Some(d), Some(b)) => self.sum(y.plus(&b, d))?,
                    _ => {
                        let new = self.s.names;
                        let v = Sum::name(new);
                        self.s.names = self.some(new.checked_add(1))?;
                        let chosen = match apart { Some(d) => Some(self.sum(y.plus(&v, d))?), None => None };
                        if chosen.is_some() {
                            for f in [v.clone(), self.sum(Sum::number(1).sub(&v))?] { let _ = self.s.know(f); }
                            if c != Cond::Unknown && self.s.flags.is_some() { self.s.bit = Some((c, v.clone())) }
                        }
                        // The helper speaks of the value that was chosen as if it were the newest name.
                        match (self.h.choice(&self.s, c, &x, &y).filter(|f| f.iter().all(|x| self.knows(x))), chosen) {
                            (None, Some(v)) => v,
                            (None, None) => { let w = self.s.fresh(0, (1 << w) - 1); self.sum(w)? }
                            (Some(facts), chosen) => {
                                // Each fact holds for both values, each under what the condition says then.
                                let known = self.s.facts.len();
                                for (value, c) in [(&x, c), (&y, c.not())] {
                                    for f in self.learn(c)? { let _ = self.s.know(f); }
                                    for f in &facts {
                                        let g = self.sum(f.replace(|n| Some(if n == new { value.clone() } else { Sum::name(n) })))?;
                                        self.show(&g)?;
                                    }
                                    self.s.facts.truncate(known);
                                }
                                let v = chosen.unwrap_or(v);
                                for f in facts { let f = self.sum(f.replace(|n| Some(if n == new { v.clone() } else { Sum::name(n) })))?; let _ = self.s.know(f); }
                                v
                            }
                        }
                    }
                };
                self.put(r, v)?;
            }
            Op::Zero(x, w) => {
                let x = self.lin(&x)?;
                match self.exact(&x, w, false)? { Some(v) if v == Sum::number(0) => {} _ => return self.no(Why::Divisor) }
            }
            Op::Divide(q, r, x, y, w, stops) => {
                let (x, y) = (self.lin(&x)?, self.lin(&y)?);
                let x = self.exact_or_new(&x, w)?;
                let d = match self.exact(&y, w, false)? {
                    Some(d) => { let g = self.sum(d.shift(-1))?; if stops || g.is_number() || self.h.reason(&self.s, &g).is_some() { self.show(&g)?; Some(d) } else { None } }
                    None => None,
                };
                let Some(d) = d else {
                    if stops { return self.no(Why::Divisor) }
                    // Whatever is divided by, the quotient is not larger.
                    let a = self.s.fresh(0, (1 << w) - 1);
                    let a = self.sum(a)?;
                    let f = self.sum(x.sub(&a))?;
                    let _ = self.s.know(f);
                    self.put(q, a)?;
                    self.s.regs[r as usize] = None;
                    return Ok(true);
                };
                let a = self.s.fresh(0, (1 << w) - 1);
                let a = self.sum(a)?;
                let b = self.s.fresh(0, (1 << w) - 1);
                let b = self.sum(b)?;
                for f in [x.sub(&a), x.sub(&b), d.sub(&b).and_then(|v| v.shift(-1))] { let f = self.sum(f)?; let _ = self.s.know(f); }
                if d.is_number() {
                    let v = self.sum(x.plus(&a, -d.c).and_then(|v| v.sub(&b)))?;
                    let n = self.sum(v.times(-1))?;
                    let _ = self.s.know(v);
                    let _ = self.s.know(n);
                }
                let p = self.sum(x.sub(&b))?;
                self.s.products.push((a.clone(), d, p));
                self.put(q, a)?;
                self.put(r, b)?;
            }
            Op::Call(_) => { self.call(self.m.pushed)?; if let Some(r) = self.m.link { self.s.regs[r as usize] = None } }
            Op::Return => { self.finish()?; return Ok(false) }
        }
        Ok(true)
    }

    /// One way from a landing, or from the start, to where it ends. `None`: from the start. Gives the place behind it.
    pub fn way(&mut self, from: Option<usize>) -> Done<usize> {
        let code: &[u8] = &self.body.code;
        self.s = self.frame.start.clone();
        self.rank = Vec::new();
        self.at = 0;
        if let Some(i) = from { self.at = self.body.landings[i].at; self.land(i) }
        let next = from.map_or(0, |i| i + 1);
        let next = self.body.landings.get(next).map_or(usize::MAX, |l| l.at);
        let mut ops = Vec::new();
        loop {
            if self.at >= next { let to = self.at as i64; if self.at > next { return self.no(Why::Landings) } self.arrive(to)?; return Ok(self.at) }
            self.h.at(self.at);
            ops.clear();
            let n = match (self.m.decode)(code, self.at, &mut ops) { Some(n) if n > 0 && self.at + n <= code.len() => n, _ => return self.no(Why::Instruction) };
            // A landing is the start of an instruction, so none may reach across it. Else a jump or return could end the
            // way past the next landing, and the padding before that landing would be read backwards, and the slice panic.
            if self.at + n > next { return self.no(Why::Landings) }
            for op in &ops {
                if !self.step(op)? { return Ok(self.at + n) }
            }
            self.at += n;
        }
    }
    /// The whole function.
    pub fn run(&mut self) -> Done<()> {
        let b = self.body;
        let sorted = b.landings.windows(2).all(|p| p[0].at < p[1].at) && b.landings.iter().all(|l| l.at < b.code.len() && l.at % self.m.step == 0);
        if !sorted || b.stack < 0 || b.stack > 1 << 30 || b.calls.windows(2).any(|p| p[0].0 >= p[1].0) || b.code.is_empty() { return self.no(Why::Landings) }
        let kept = |r: &Reg| (*r as usize) < TEMP as usize;
        if !b.landings.iter().all(|l| l.regs.iter().all(|r| kept(&r.0)) && l.regs.iter().any(|r| r.0 == self.m.stack)) { return self.no(Why::Landings) }
        let mut covered = 0;
        for i in 0..=b.landings.len() {
            let from = i.checked_sub(1);
            if let Some(i) = from {
                // Between the end of one way and the next landing nothing can run. It holds nothing that could.
                self.at = covered;
                if !b.code[covered..b.landings[i].at].iter().all(|b| *b == self.m.fill) { return self.no(Why::Padding) }
            }
            covered = self.way(from)?;
        }
        self.at = covered;
        if !b.code[covered..].iter().all(|b| *b == self.m.fill) { return self.no(Why::Padding) }
        // Every way was gone once. The distance of a call is filled in later, so where no call is, nothing may ask for one.
        if self.called != b.calls.len() { return self.no(Why::CallUnknown) }
        Ok(())
    }
}

fn simple(x: &Sum) -> bool { x.t.len() <= 8 && x.t.iter().all(|t| t.1.abs() < 1 << 66) }
/// Is the reason right?  μ·goal - Σ λ·fact  has no names left and is above -μ. Then the goal is above -1, and it is whole.
pub fn holds(facts: &[Sum], goal: &Sum, r: &Reason) -> bool {
    let sum = || {
        let mut s = goal.times(r.times)?;
        for &(i, k) in &r.facts {
            if k < 0 { return None }
            s = s.plus(facts.get(i as usize)?, -k)?;
        }
        Some(s)
    };
    r.times >= 1 && sum().is_some_and(|s| s.is_number() && s.c > -r.times)
}
