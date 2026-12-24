//! The file: contracts, code, landings and reasons, closed by a fingerprint. Every byte has one meaning, and there is one way to write it.
use crate::{check::*, sum::Sum};
use alloc::{string::String, vec::Vec};

pub const MAGIC: &[u8; 4] = b"CN01";
/// The processors, by their number in the file.
pub fn machine(n: u8) -> Option<&'static Machine> {
    match n { 1 => Some(&crate::x86::MACHINE), 2 => Some(&crate::arm::MACHINE), _ => None }
}
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Module { pub machine: u8, pub names: Vec<String>, pub functions: Vec<Function>, pub proofs: Vec<Vec<u8>> }

pub struct Reader<'a> { pub b: &'a [u8], pub at: usize }
impl<'a> Reader<'a> {
    pub fn byte(&mut self) -> Option<u8> { let v = *self.b.get(self.at)?; self.at += 1; Some(v) }
    /// Seven bits in each byte, the lowest first. A longer form than needed is refused.
    pub fn big(&mut self) -> Option<u128> {
        let (mut v, mut k) = (0u128, 0);
        loop {
            let b = self.byte()?;
            if k > 112 || k > 0 && b == 0 { return None }
            v |= ((b & 127) as u128) << k;
            if b < 128 { return Some(v) }
            k += 7;
        }
    }
    pub fn size(&mut self) -> Option<usize> { let v = self.big()?; if v < 1 << 31 { Some(v as usize) } else { None } }
    /// A count of things that take at least a byte each.
    pub fn count(&mut self) -> Option<usize> { let v = self.size()?; if v <= self.b.len() - self.at { Some(v) } else { None } }
    pub fn whole(&mut self) -> Option<i128> { let v = self.big()?; Some((v >> 1) as i128 ^ -((v & 1) as i128)) }
    pub fn bytes(&mut self) -> Option<&'a [u8]> { let n = self.count()?; let b = &self.b[self.at..self.at + n]; self.at += n; Some(b) }
    pub fn list<T>(&mut self, f: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> { let n = self.count()?; (0..n).map(|_| f(self)).collect() }
    pub fn sum(&mut self) -> Option<Sum> {
        let c = self.whole()?;
        let mut t: Vec<(u32, i128)> = Vec::new();
        for _ in 0..self.count()? {
            let (x, k) = (self.size()? as u32, self.whole()?);
            if k == 0 || t.last().is_some_and(|l| l.0 >= x) { return None }
            t.push((x, k));
        }
        if c.abs() >= 1 << 100 || t.iter().any(|t| t.1.abs() >= 1 << 100) { return None }
        Some(Sum { c, t })
    }
    pub fn reason(&mut self) -> Option<Reason> {
        let times = self.big()?;
        let facts = self.list(|r| { let i = r.size()? as u32; let k = r.big()?; if k < 1 << 118 { Some((i, k as i128)) } else { None } })?;
        if times < 1 << 118 { Some(Reason { times: times as i128, facts }) } else { None }
    }
    pub fn proof(&mut self) -> Option<Proof> { Some(Proof { first: self.list(|r| Some((r.sum()?, r.reason()?)))?, last: self.reason()? }) }
    fn kind(&mut self) -> Option<Kind> {
        Some(match self.byte()? {
            0 => Kind::Number(self.byte()? as u32, false),
            1 => Kind::Number(self.byte()? as u32, true),
            2 => Kind::Fraction(self.byte()? as u32),
            6 => Kind::Same(self.size()? as u32),
            n @ 3..=5 => Kind::Memory { element: self.byte()? as u32, bytes: self.sum()?, mode: [Mode::Read, Mode::Write, Mode::Shared][n as usize - 3] },
            _ => return None,
        })
    }
    fn contract(&mut self) -> Option<Contract> {
        let inputs = self.list(|r| r.kind())?;
        let free = self.size()? as u32;
        let output = match self.byte()? { 0 => None, 1 => Some(self.kind()?), _ => return None };
        Some(Contract { inputs, free, output, needs: self.list(|r| r.sum())?, gives: self.list(|r| r.sum())? })
    }
    fn body(&mut self) -> Option<Body> {
        let (code, data) = (self.bytes()?.to_vec(), self.bytes()?.to_vec());
        let calls = self.list(|r| Some((r.size()?, r.size()?)))?;
        let locals = (-(self.size()? as i64), -(self.size()? as i64));
        let round = (-(self.size()? as i64), self.byte()? as u32);
        let parts = self.list(|r| Some((r.sum()?, r.byte()? as u32)))?;
        let stack = self.size()? as i64;
        let features = self.size()? as u32;
        let ends = match self.byte()? { 0 => false, 1 => true, _ => return None };
        let landings = self.list(|r| Some(Landing {
            at: r.size()?, names: r.size()? as u32,
            regs: r.list(|r| Some((r.byte()?, r.sum()?)))?,
            slots: r.list(|r| Some(Slot { at: -(r.size()? as i64), size: r.byte()? as u32, value: r.sum()? }))?,
            facts: r.list(|r| r.sum())?, rank: r.list(|r| r.sum())?,
        }))?;
        Some(Body { code, data, calls, locals, round, parts, features, stack, ends, landings })
    }
}
#[derive(Default)]
pub struct Writer { pub b: Vec<u8> }
impl Writer {
    pub fn big(&mut self, mut v: u128) { while v > 127 { self.b.push(v as u8 | 128); v >>= 7 } self.b.push(v as u8) }
    pub fn size(&mut self, v: usize) { self.big(v as u128) }
    pub fn whole(&mut self, v: i128) { self.big((v << 1 ^ v >> 127) as u128) }
    pub fn bytes(&mut self, v: &[u8]) { self.size(v.len()); self.b.extend(v) }
    pub fn list<T>(&mut self, l: &[T], f: impl Fn(&mut Self, &T)) { self.size(l.len()); for x in l { f(self, x) } }
    pub fn sum(&mut self, s: &Sum) { self.whole(s.c); self.list(&s.t, |w, t| { w.size(t.0 as usize); w.whole(t.1) }) }
    pub fn reason(&mut self, r: &Reason) { self.big(r.times as u128); self.list(&r.facts, |w, f| { w.size(f.0 as usize); w.big(f.1 as u128) }) }
    pub fn proof(&mut self, p: &Proof) { self.list(&p.first, |w, f| { w.sum(&f.0); w.reason(&f.1) }); self.reason(&p.last) }
    fn kind(&mut self, k: &Kind) {
        match k {
            Kind::Number(w, s) => self.b.extend([*s as u8, *w as u8]),
            Kind::Fraction(n) => self.b.extend([2, *n as u8]),
            Kind::Same(i) => { self.b.push(6); self.size(*i as usize) }
            Kind::Memory { element, bytes, mode } => { self.b.extend([3 + *mode as u8, *element as u8]); self.sum(bytes) }
        }
    }
    pub fn contract(&mut self, c: &Contract) {
        self.list(&c.inputs, |w, k| w.kind(k));
        self.size(c.free as usize);
        match &c.output { None => self.b.push(0), Some(k) => { self.b.push(1); self.kind(k) } }
        self.list(&c.needs, |w, s| w.sum(s));
        self.list(&c.gives, |w, s| w.sum(s));
    }
    fn body(&mut self, b: &Body) {
        self.bytes(&b.code);
        self.bytes(&b.data);
        self.list(&b.calls, |w, c| { w.size(c.0); w.size(c.1) });
        self.size(-b.locals.0 as usize);
        self.size(-b.locals.1 as usize);
        self.size(-b.round.0 as usize);
        self.b.push(b.round.1 as u8);
        self.list(&b.parts, |w, p| { w.sum(&p.0); w.b.push(p.1 as u8) });
        self.size(b.stack as usize);
        self.size(b.features as usize);
        self.b.push(b.ends as u8);
        self.list(&b.landings, |w, l| {
            w.size(l.at);
            w.size(l.names as usize);
            w.list(&l.regs, |w, r| { w.b.push(r.0); w.sum(&r.1) });
            w.list(&l.slots, |w, s| { w.size(-s.at as usize); w.b.push(s.size as u8); w.sum(&s.value) });
            w.list(&l.facts, |w, f| w.sum(f));
            w.list(&l.rank, |w, f| w.sum(f));
        });
    }
}
impl Module {
    /// The bytes of the file. Its last 32 are the SHA-256 of all before them.
    pub fn write(&self) -> Vec<u8> {
        let mut w = Writer { b: MAGIC.to_vec() };
        w.b.push(self.machine);
        w.size(self.functions.len());
        for ((n, f), p) in self.names.iter().zip(&self.functions).zip(&self.proofs) {
            w.bytes(n.as_bytes());
            w.contract(&f.contract);
            match &f.body { None => w.b.push(0), Some(b) => { w.b.push(1); w.body(b); w.bytes(p) } }
        }
        let h = sha256(&w.b);
        w.b.extend(h);
        w.b
    }
    pub fn read(file: &[u8]) -> Option<Module> {
        let n = file.len().checked_sub(32)?;
        if file[n..] != sha256(&file[..n]) || file.get(..4)? != MAGIC { return None }
        let mut r = Reader { b: &file[..n], at: 4 };
        let mut m = Module { machine: r.byte()?, ..Default::default() };
        machine(m.machine)?;
        for _ in 0..r.count()? {
            let name = core::str::from_utf8(r.bytes()?).ok()?;
            let mut letters = name.bytes();
            let first = letters.next()?;
            if !(first.is_ascii_alphabetic() || first == b'_') || !letters.all(|b| b.is_ascii_alphanumeric() || b == b'_') || name.len() > 64 || m.names.iter().any(|n| n == name) { return None }
            m.names.push(name.into());
            let contract = r.contract()?;
            let body = match r.byte()? { 0 => None, 1 => Some(r.body()?), _ => return None };
            m.proofs.push(if body.is_some() { r.bytes()?.to_vec() } else { Vec::new() });
            m.functions.push(Function { contract, body });
        }
        if r.at == n { Some(m) } else { None }
    }
    /// Check everything. An error names the function and the place.
    pub fn check(&self) -> Result<(), (usize, Refusal)> {
        self.check_on(machine(self.machine).ok_or((0, Refusal { at: 0, why: Why::Contract, goal: None }))?)
    }
    /// The same where no byte below the stack pointer is safe: on Windows, and in code that interrupts can meet.
    pub fn check_bare(&self) -> Result<(), (usize, Refusal)> {
        self.check_on(&Machine { red: 0, ..*machine(self.machine).ok_or((0, Refusal { at: 0, why: Why::Contract, goal: None }))? })
    }
    fn check_on(&self, m: &Machine) -> Result<(), (usize, Refusal)> {
        let none = |f| (f, Refusal { at: 0, why: Why::Contract, goal: None });
        if self.names.len() != self.functions.len() || self.proofs.len() != self.functions.len() { return Err(none(0)) }
        for (i, f) in self.functions.iter().enumerate() {
            let Some(_) = &f.body else { frame(m, &f.contract, &Body::default()).ok_or(none(i))?; continue };
            let stored = Stored(Reader { b: &self.proofs[i], at: 0 });
            let mut c = Checker::new(m, &self.functions, i, stored).map_err(|r| (i, r))?;
            c.run().map_err(|r| (i, r))?;
            if c.h.0.at != self.proofs[i].len() { return Err((i, Refusal { at: 0, why: Why::WrongReason, goal: None })) }
        }
        Ok(())
    }
}

/// The helper that has written down everything before.
pub struct Stored<'a>(pub Reader<'a>);
impl Stored<'_> {
    /// No answer is 0, an answer is 1 and what it says. A file with anything else is no module: it is read past its end, so it
    /// can not come out even. An answer that cannot be read is not the same as none.
    fn may<T>(&mut self, f: impl Fn(&mut Reader) -> Option<T>) -> Option<T> {
        let v = match self.0.byte()? { 0 => return None, 1 => f(&mut self.0), _ => None };
        if v.is_none() { self.0.at = usize::MAX }
        v
    }
}
impl Helper for Stored<'_> {
    fn reason(&mut self, _: &State, _: &Sum) -> Option<Proof> { self.may(|r| r.proof()) }
    fn wrap(&mut self, _: &State, _: &Sum, _: u32, _: bool) -> Option<Sum> { self.may(|r| r.sum()) }
    fn differ(&mut self, _: &State, _: &Sum, _: u32, _: bool) -> Option<(Sum, bool)> { self.may(|r| Some((r.sum()?, match r.byte()? { 0 => false, 1 => true, _ => return None }))) }
    fn memory(&mut self, _: &State, _: &Sum, _: u32, _: bool) -> Option<(usize, Sum)> { self.may(|r| Some((r.size()?, r.sum()?))) }
    fn bits(&mut self, _: &State, _: &Sum) -> Option<u32> { self.may(|r| Some(r.byte()? as u32)) }
    fn table(&mut self, _: &State, _: &Sum, _: u32) -> Option<(usize, usize)> { self.may(|r| Some((r.size()?, r.size()?))) }
    fn arrive(&mut self, _: &State, _: Option<usize>) -> Option<Way> { match self.0.byte()? { 1 => Some(Way::Names(self.0.list(|r| r.sum())?)), 2 => Some(Way::Never(self.0.proof()?)), _ => None } }
    fn choice(&mut self, _: &State, _: Cond, _: &Sum, _: &Sum) -> Option<Vec<Sum>> { self.may(|r| r.list(|r| r.sum())) }
    fn call(&mut self, _: &State, _: usize, _: &[Sum]) -> Option<Vec<Sum>> { self.may(|r| r.list(|r| r.sum())) }
}
/// Any helper, and a record of what it said.
pub struct Recorded<H>(pub H, pub Writer);
impl<H> Recorded<H> {
    fn may<T>(&mut self, v: Option<T>, f: impl Fn(&mut Writer, &T)) -> Option<T> { self.1.b.push(v.is_some() as u8); if let Some(v) = &v { f(&mut self.1, v) } v }
}
impl<H: Helper> Helper for Recorded<H> {
    fn reason(&mut self, s: &State, g: &Sum) -> Option<Proof> { let v = self.0.reason(s, g); self.may(v, |w, v| w.proof(v)) }
    fn wrap(&mut self, s: &State, x: &Sum, n: u32, signed: bool) -> Option<Sum> { let v = self.0.wrap(s, x, n, signed); self.may(v, |w, v| w.sum(v)) }
    fn differ(&mut self, s: &State, d: &Sum, n: u32, e: bool) -> Option<(Sum, bool)> { let v = self.0.differ(s, d, n, e); self.may(v, |w, v| { w.sum(&v.0); w.b.push(v.1 as u8) }) }
    fn memory(&mut self, s: &State, a: &Sum, n: u32, x: bool) -> Option<(usize, Sum)> { let v = self.0.memory(s, a, n, x); self.may(v, |w, v| { w.size(v.0); w.sum(&v.1) }) }
    fn bits(&mut self, s: &State, x: &Sum) -> Option<u32> { let v = self.0.bits(s, x); self.may(v, |w, v| w.b.push(*v as u8)) }
    fn table(&mut self, s: &State, o: &Sum, n: u32) -> Option<(usize, usize)> { let v = self.0.table(s, o, n); self.may(v, |w, v| { w.size(v.0); w.size(v.1) }) }
    fn arrive(&mut self, s: &State, l: Option<usize>) -> Option<Way> {
        let v = self.0.arrive(s, l);
        match &v { None => self.1.b.push(0), Some(Way::Names(n)) => { self.1.b.push(1); self.1.list(n, |w, s| w.sum(s)) } Some(Way::Never(r)) => { self.1.b.push(2); self.1.proof(r) } }
        v
    }
    fn choice(&mut self, s: &State, c: Cond, x: &Sum, y: &Sum) -> Option<Vec<Sum>> { let v = self.0.choice(s, c, x, y); self.may(v, |w, v| w.list(v, |w, s| w.sum(s))) }
    fn call(&mut self, s: &State, f: usize, i: &[Sum]) -> Option<Vec<Sum>> { let v = self.0.call(s, f, i); self.may(v, |w, v| w.list(v, |w, s| w.sum(s))) }
    fn at(&mut self, p: usize) { self.0.at(p) }
}

/// FIPS 180-4.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut block = |b: &[u8]| {
        let mut w = [0u32; 64];
        for i in 0..16 { w[i] = u32::from_be_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]) }
        for i in 16..64 {
            let (a, c) = (w[i - 15], w[i - 2]);
            w[i] = w[i - 16].wrapping_add(a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3).wrapping_add(w[i - 7]).wrapping_add(c.rotate_right(17) ^ c.rotate_right(19) ^ c >> 10);
        }
        let mut v = h;
        for i in 0..64 {
            let t = v[7].wrapping_add(v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25)).wrapping_add(v[4] & v[5] ^ !v[4] & v[6]).wrapping_add(K[i]).wrapping_add(w[i]);
            let u = (v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22)).wrapping_add(v[0] & v[1] ^ v[0] & v[2] ^ v[1] & v[2]);
            v = [t.wrapping_add(u), v[0], v[1], v[2], v[3].wrapping_add(t), v[4], v[5], v[6]];
        }
        for i in 0..8 { h[i] = h[i].wrapping_add(v[i]) }
    };
    let whole = data.len() / 64 * 64;
    for b in data[..whole].chunks(64) { block(b) }
    let mut last = data[whole..].to_vec();
    last.push(0x80);
    while last.len() % 64 != 56 { last.push(0) }
    last.extend((data.len() as u64 * 8).to_be_bytes());
    for b in last.chunks(64) { block(b) }
    let mut out = [0; 32];
    for i in 0..8 { out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes()) }
    out
}
/// The first 32 bits of the fractional parts of the cube roots of the first 64 primes.
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];
