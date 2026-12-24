//! What ARM64 instructions do, as far as Canary's rules are concerned. An Emperor profile: it decides from the exact word.
//!
//! An instruction that is not here does not exist. The basics are ARMv8.0 with vectors; everything newer is asked for.
use crate::check::{Cond, Join, Lin, Machine, Op, Part, Reg, TEMP, VECTORS};
use crate::x86::masked;
use alloc::vec::Vec;

/// AAPCS64: arguments in x0 to x7, the address to return to in x30. x18 belongs to the system,
/// and the lower halves of v8 to v15 to the caller.
pub static MACHINE: Machine = Machine {
    stack: 31, kept: &[19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34, 35, 36, 37, 38, 39], inputs: &[0, 1, 2, 3, 4, 5, 6, 7], output: 0,
    pushed: 0, red: 0, entry: 0, step: 4, call: 4, link: Some(30), level: 16, fill: 0, decode,
};
/// Beyond ARMv8.0: single instructions for shared memory, CRC-32, AES with carry-less products, SHA-1 and SHA-256.
pub const LSE: u32 = 1;
pub const CRC: u32 = 2;
pub const AES: u32 = 4;
pub const SHA: u32 = 8;

const T: Reg = TEMP;
const U: Reg = TEMP + 1;
const SP: Reg = 31;
const ALL: u64 = u64::MAX;
const CONDS: [Cond; 16] = {
    use Cond::*;
    [Eq, Ne, AboveEq, Below, Minus, Plus, Unknown, Unknown, Above, BelowEq, GreaterEq, Less, Greater, LessEq, Unknown, Unknown]
};

fn full(w: u32) -> u64 { if w == 64 { ALL } else { (1 << w) - 1 } }
/// Register 31 is the number 0, or for some operands the stack pointer.
fn x(r: Reg) -> Lin { if r == 31 { Lin::number(0) } else { Lin::reg(r) } }
fn plus(a: Lin, k: i64, b: Lin) -> Lin { Lin { c: a.c.wrapping_add(b.c.wrapping_mul(k)), t: [a.t[0], (b.t[0].0, b.t[0].1.wrapping_mul(k))], here: false } }
fn signed(v: u32, bits: u32) -> i64 { ((v as i64) << (64 - bits)) >> (64 - bits) }
/// The place T, unless the result goes nowhere or into a register that is not the function's.
fn into(r: Reg) -> Option<Reg> { match r { 18 => None, 31 => Some(T), r => Some(r) } }
/// A vector is written. Only those that belong to the caller are followed.
fn vector(v: u32, out: &mut Vec<Op>) -> Option<()> { if let Some(r) = held(v & 31) { out.push(Op::Any(r, ALL)) } Some(()) }
fn held(v: u32) -> Option<Reg> { if (8..16).contains(&v) { Some(VECTORS + v as u8 - 8) } else { None } }
/// Vectors to or from memory. The halves that belong to the caller are put away and brought back like numbers.
fn vectors(v: &[Reg], mut at: Lin, size: u32, load: bool, out: &mut Vec<Op>) -> Option<()> {
    if size != 8 || v.iter().all(|v| held(*v as u32).is_none()) { out.push(Op::Touch { at, size: size * v.len() as u32, write: !load, align: 1 }); if load { for v in v { vector(*v as u32, out)? } } return Some(()) }
    for v in v {
        out.push(match held(*v as u32) { Some(r) if load => Op::Load(r, at, 8, 0), Some(r) => Op::Store(at, 8, Some(Lin::reg(r))), None => Op::Touch { at, size: 8, write: !load, align: 1 } });
        at = at.more(8);
    }
    Some(())
}
fn when(b: bool) -> Option<()> { if b { Some(()) } else { None } }

pub fn decode(b: &[u8], at: usize, out: &mut Vec<Op>) -> Option<usize> {
    if at & 3 != 0 { return None }
    let i = u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?);
    let f = |low: u32, n: u32| i >> low & ((1 << n) - 1);
    match f(25, 4) {
        8 | 9 => immediate(i, at, out)?,
        10 | 11 => branch(i, at, out)?,
        4 | 6 | 12 | 14 => memory(i, at, out)?,
        5 | 13 => registers(i, out)?,
        7 | 15 => fractions(i, out)?,
        _ => return None,
    }
    Some(4)
}

/// The mask an instruction of logic carries.
fn mask(n: u32, s: u32, r: u32, w: u32) -> Option<u64> {
    let len = 31u32.checked_sub((n << 6 | !s & 63).leading_zeros())?;
    if len == 0 || w == 32 && n == 1 { return None }
    let size = 1u32 << len;
    let (s, r) = (s & (size - 1), r & (size - 1));
    if s == size - 1 { return None }
    let one = (1u64 << (s + 1)) - 1;
    let mut e = if r == 0 { one } else { (one >> r | one << (size - r)) & full(size) };
    let mut k = size;
    while k < 64 { e |= e << k; k *= 2 }
    Some(e & full(w))
}
/// x + k·y with the flags, if they are asked for.
fn add(rd: Reg, a: Lin, k: i64, y: Lin, w: u32, flags: bool, sp: bool, out: &mut Vec<Op>) -> Option<()> {
    let number = y.t[0].1 == 0;
    let v = plus(a, k, y);
    if flags {
        // To add a number above 0 is to take away its negative, in every flag.
        out.push(if k < 0 { Op::Flags(a, y, w, true) } else if number && y.c > 0 { Op::Flags(a, Lin::number(-y.c), w, true) } else { Op::Flags(v, Lin::number(0), w, false) });
    }
    if rd == 31 && sp { when(w == 64)?; out.push(Op::Set(SP, v, 64)) } else { let r = into(rd)?; if r != T { out.push(Op::Set(r, v, w)) } }
    Some(())
}
fn logic(rd: Reg, a: Lin, op: u32, y: Lin, w: u32, sp: bool, out: &mut Vec<Op>) -> Option<()> {
    let to = if rd == 31 && sp { when(w == 64)?; SP } else { into(rd)? };
    let same = a == y;
    let zero = a == Lin::number(0);
    let number = y.t[0].1 == 0;
    let r = if op == 3 { T } else { to };
    match op {
        0 | 3 if number => masked(r, a, y.c as u64 & full(w), w, out),
        0 | 3 => out.push(if same { Op::Set(r, a, w) } else { Op::Bits(r, a, y, w, Join::And) }),
        1 => out.push(if zero || same { Op::Set(r, y, w) } else { Op::Bits(r, a, y, w, Join::Or) }),
        _ => out.push(if same { Op::Set(r, Lin::number(0), w) } else if zero { Op::Set(r, y, w) } else { Op::Bits(r, a, y, w, Join::Xor) }),
    }
    // Unlike after a comparison with 0, the carry is not set: only what is equal, not what is above.
    if op == 3 { out.push(Op::Flags(Lin::reg(T), Lin::number(0), w, false)); if to != T { out.push(Op::Set(to, Lin::reg(T), 64)) } }
    Some(())
}

fn immediate(i: u32, at: usize, out: &mut Vec<Op>) -> Option<()> {
    let f = |low: u32, n: u32| i >> low & ((1 << n) - 1);
    let (w, rd, rn) = (32 << f(31, 1), f(0, 5) as Reg, f(5, 5) as Reg);
    match f(23, 3) {
        0 | 1 => {
            // adr. The other one counts in pages and depends on where the code is.
            when(f(31, 1) == 0)?;
            let to = at as i64 + signed(f(5, 19) << 2 | f(29, 2), 21);
            let r = into(rd)?;
            if r != T { out.push(Op::Set(r, Lin { here: true, ..Lin::number(to) }, 64)) }
        }
        2 => add(rd, Lin::reg(rn), if f(30, 1) == 0 { 1 } else { -1 }, Lin::number((f(10, 12) << (12 * f(22, 1))) as i64), w, f(29, 1) == 1, f(29, 1) == 0, out)?,
        4 => logic(rd, x(rn), f(29, 2), Lin::number(mask(f(22, 1), f(10, 6), f(16, 6), w)? as i64), w, f(29, 2) != 3, out)?,
        5 => {
            let (s, v, r) = (16 * f(21, 2), f(5, 16) as i64, into(rd)?);
            when(s < w)?;
            match f(29, 2) {
                0 => out.push(Op::Set(r, Lin::number(!(v << s)), w)),
                2 => out.push(Op::Set(r, Lin::number(v << s), w)),
                // Sixteen bits are taken out and others put in their place.
                3 => out.extend([Op::Split(T, x(rd), 64, s + 16, Part::Low), Op::Split(T, Lin::reg(T), 64, s, Part::Shift), Op::Set(r, plus(x(rd), (1i64 << s).wrapping_neg(), Lin::reg(T)).more(v << s), w)]),
                _ => return None,
            }
        }
        6 => {
            let (r, s) = (f(16, 6), f(10, 6));
            when(f(22, 1) == f(31, 1) && r < w && s < w)?;
            let (d, a) = (into(rd)?, x(rn));
            match f(29, 2) {
                0 if s == w - 1 => out.push(Op::Split(d, a, w, r, Part::Signed)),
                0 if s >= r => { out.extend([Op::Sign(T, a, s + 1, 64), if r == 0 { Op::Needs(0) } else { Op::Split(T, Lin::reg(T), 64, r, Part::Signed) }, Op::Set(d, Lin::reg(T), w)]) }
                0 => { out.push(Op::Sign(T, a, s + 1, 64)); out.push(Op::Set(d, Lin::two(T, 1i64 << (w - r), 0, 0, 0), w)) }
                2 if s == w - 1 => out.push(Op::Split(d, a, w, r, Part::Shift)),
                2 if s >= r => { out.push(Op::Split(T, a, w, s + 1, Part::Low)); out.push(Op::Split(d, Lin::reg(T), 64, r, Part::Shift)) }
                2 if s + 1 == r => out.push(Op::Set(d, plus(Lin::number(0), 1i64 << (w - r), a), w)),
                2 => { out.push(Op::Split(T, a, w, s + 1, Part::Low)); out.push(Op::Set(d, Lin::two(T, 1i64 << (w - r), 0, 0, 0), w)) }
                // A field is taken out, and the lowest bits of another number, or a field of it, are put in its place.
                1 => {
                    let (from, to, n) = if s >= r { (r, 0, s - r + 1) } else { (0, w - r, s + 1) };
                    let old = x(rd);
                    if to > 0 { out.extend([Op::Split(T, old, 64, to + n, Part::Low), Op::Split(T, Lin::reg(T), 64, to, Part::Shift)]) } else { out.push(Op::Split(T, old, 64, n, Part::Low)) }
                    out.push(Op::Set(T, plus(old, (1i64 << to).wrapping_neg(), Lin::reg(T)), w));
                    if from > 0 { out.extend([Op::Split(U, a, w, from, Part::Shift), Op::Split(U, Lin::reg(U), 64, n, Part::Low)]) } else if to + n < w { out.push(Op::Split(U, a, 64, n, Part::Low)) } else { out.push(Op::Set(U, a, 64)) }
                    out.push(Op::Set(d, Lin::two(T, 1, U, 1i64 << to, 0), w));
                }
                _ => return None,
            }
        }
        7 => { when(f(29, 2) == 0 && f(21, 1) == 0 && f(22, 1) == f(31, 1) && f(10, 6) < w)?; out.push(Op::Any(into(rd)?, full(w))) }
        _ => return None,
    }
    Some(())
}

fn branch(i: u32, at: usize, out: &mut Vec<Op>) -> Option<()> {
    let f = |low: u32, n: u32| i >> low & ((1 << n) - 1);
    let to = |low: u32, n: u32| at as i64 + 4 * signed(f(low, n), n);
    let a = x(f(0, 5) as Reg);
    match i >> 24 {
        0x14..=0x17 => out.push(Op::Go(to(0, 26))),
        0x94..=0x97 => out.push(Op::Call(to(0, 26))),
        0x54 if f(4, 1) == 0 && f(0, 4) < 14 => out.push(Op::Jump(CONDS[f(0, 4) as usize], to(5, 19))),
        // These leave the flags as they are, and what the flags held is forgotten.
        0x34 | 0x35 | 0xb4 | 0xb5 => out.extend([Op::Flags(a, Lin::number(0), 32 << f(31, 1), true), Op::Jump(if f(24, 1) == 0 { Cond::Eq } else { Cond::Ne }, to(5, 19)), Op::NoFlags]),
        0x36 | 0x37 | 0xb6 | 0xb7 => {
            let k = f(31, 1) << 5 | f(19, 5);
            let set = f(24, 1) == 1;
            if k == 31 || k == 63 { out.extend([Op::Flags(a, Lin::number(0), k + 1, true), Op::Jump(if set { Cond::Less } else { Cond::GreaterEq }, to(5, 14)), Op::NoFlags]) }
            else { out.extend([Op::Split(T, a, 64, k + 1, Part::Low), Op::Split(T, Lin::reg(T), 64, k, Part::Shift), Op::Flags(Lin::reg(T), Lin::number(0), 64, true), Op::Jump(if set { Cond::Ne } else { Cond::Eq }, to(5, 14)), Op::NoFlags]) }
        }
        0xd6 => { when(i == 0xd65f03c0)?; out.push(Op::Return) }
        // nop, yield, bti; the barriers dmb, dsb, isb and clrex
        0xd5 => when(matches!(i, 0xd503201f | 0xd503203f | 0xd503241f | 0xd503245f | 0xd503249f | 0xd50324df | 0xd5033fdf | 0xd5033f5f) || i & !0xf00 == 0xd50330bf && f(8, 4) & 3 != 0 || matches!(i, 0xd5033b9f | 0xd5033f9f))?,
        _ => return None,
    }
    Some(())
}

/// The second operand: shifted by a number, or extended first.
fn shifted(r: Reg, kind: u32, k: u32, w: u32, out: &mut Vec<Op>) -> Option<Lin> {
    when(k < w)?;
    if k == 0 { return Some(x(r)) }
    match kind {
        0 => return Some(plus(Lin::number(0), 1i64 << k, x(r))).map(first),
        1 => out.push(Op::Split(T, x(r), w, k, Part::Shift)),
        2 => out.push(Op::Split(T, x(r), w, k, Part::Signed)),
        _ => out.push(Op::Any(T, full(w))),
    }
    Some(Lin::reg(T))
}
/// The only register of a sum in the first place, where the others look for it
fn first(e: Lin) -> Lin { if e.t[0].1 == 0 { Lin { t: [e.t[1], (0, 0)], ..e } } else { e } }
fn extended(r: Reg, kind: u32, k: u32, out: &mut Vec<Op>) -> Lin {
    let bits = 8 << (kind & 3);
    let v = match (r, kind) { (31, _) => Lin::number(0), (_, 3 | 7) => x(r), (_, 0..=2) => { out.push(Op::Set(T, x(r), bits)); Lin::reg(T) } _ => { out.push(Op::Sign(T, x(r), bits, 64)); Lin::reg(T) } };
    first(plus(Lin::number(0), 1 << k, v))
}

fn registers(i: u32, out: &mut Vec<Op>) -> Option<()> {
    let f = |low: u32, n: u32| i >> low & ((1 << n) - 1);
    let (w, rd, rn, rm) = (32 << f(31, 1), f(0, 5) as Reg, f(5, 5) as Reg, f(16, 5) as Reg);
    let cond = CONDS[f(12, 4) as usize];
    match f(21, 8) {
        // and, or, exclusive or, and with flags; the second operand as it is or turned over
        0x50..=0x57 => {
            let y = shifted(rm, f(22, 2), f(10, 6), w, out)?;
            logic(rd, x(rn), f(29, 2), if f(21, 1) == 1 { Lin { c: -1, t: [(y.t[0].0, y.t[0].1.wrapping_neg()), (0, 0)], here: false } } else { y }, w, false, out)
        }
        0x58 | 0x5a | 0x5c => { let y = shifted(rm, f(22, 2), f(10, 6), w, out)?; add(rd, x(rn), if f(30, 1) == 0 { 1 } else { -1 }, y, w, f(29, 1) == 1, false, out) }
        0x59 => {
            when(f(10, 3) <= 4)?;
            let y = extended(rm, f(13, 3), f(10, 3), out);
            add(rd, Lin::reg(rn), if f(30, 1) == 0 { 1 } else { -1 }, y, w, f(29, 1) == 1, f(29, 1) == 0, out)
        }
        0xd0 => { when(f(10, 6) == 0)?; out.push(Op::Any(into(rd)?, full(w))); if f(29, 1) == 1 { out.push(Op::NoFlags) } Some(()) }
        // A comparison that is made only if another held before
        0xd2 => {
            when(f(29, 1) == 1 && f(10, 1) == 0 && f(4, 1) == 0)?;
            let y = if f(11, 1) == 1 { Lin::number(rm as i64) } else { x(rm) };
            let a = x(rn);
            let number = y.t[0].1 == 0;
            let (a, y, all) = if f(30, 1) == 1 { (a, y, true) } else if number && y.c > 0 { (a, Lin::number(-y.c), true) } else { (plus(a, 1, y), Lin::number(0), false) };
            out.push(Op::Also(cond, a, y, w, all, f(0, 4) as u8));
            Some(())
        }
        0xd4 => {
            when(f(29, 1) == 0 && f(11, 1) == 0)?;
            let m = x(rm);
            let y = match (f(30, 1), f(10, 1)) { (0, 0) => m, (0, _) => m.more(1), (_, 0) => Lin { c: -1, t: [(m.t[0].0, -m.t[0].1), (0, 0)], here: false }, _ => Lin { c: 0, t: [(m.t[0].0, -m.t[0].1), (0, 0)], here: false } };
            out.push(Op::Pick(into(rd)?, cond, x(rn), y, w));
            Some(())
        }
        0xd6 if f(29, 2) == 0 => {
            let d = into(rd)?;
            let o = f(10, 6);
            match o {
                2 => out.extend([Op::Divide(T, U, x(rn), x(rm), w, false), Op::Set(d, Lin::reg(T), 64)]),
                3 | 8 | 10 | 11 => out.push(Op::Any(d, full(w))),
                // Not above what is shifted
                9 => out.push(Op::Bits(d, x(rn), x(rn), w, Join::Under)),
                16..=23 => { when((o & 3 == 3) == (w == 64))?; out.extend([Op::Needs(CRC), Op::Any(d, full(32))]) }
                _ => return None,
            }
            Some(())
        }
        0xd6 if f(29, 2) == 2 && rm == 0 => {
            let d = into(rd)?;
            match f(10, 6) {
                0..=2 => out.push(Op::Any(d, full(w))),
                3 if w == 64 => out.push(Op::Any(d, full(w))),
                4 | 5 => out.push(Op::Any(d, w as u64)),
                _ => return None,
            }
            Some(())
        }
        0xd8..=0xdf => {
            when(f(29, 2) == 0)?;
            let (d, minus, ra) = (into(rd)?, f(15, 1) == 1, x(f(10, 5) as Reg));
            let k = if minus { -1 } else { 1 };
            match f(21, 3) {
                0 => out.push(Op::Times(T, x(rn), x(rm), w)),
                1 if w == 64 => out.extend([Op::Sign(T, x(rn), 32, 64), Op::Sign(U, x(rm), 32, 64), Op::Times(T, Lin::reg(T), Lin::reg(U), 64)]),
                5 if w == 64 => out.extend([Op::Set(T, x(rn), 32), Op::Set(U, x(rm), 32), Op::Times(T, Lin::reg(T), Lin::reg(U), 64)]),
                2 if w == 64 && !minus && f(10, 5) == 31 => { out.push(Op::Any(d, ALL)); return Some(()) }
                // The upper half of a product is above neither factor.
                6 if w == 64 && !minus && f(10, 5) == 31 => { out.push(Op::Bits(d, x(rn), x(rm), 64, Join::Under)); return Some(()) }
                _ => return None,
            }
            out.push(Op::Set(d, plus(ra, k, Lin::reg(T)), w));
            Some(())
        }
        _ => None,
    }
}

fn memory(i: u32, at: usize, out: &mut Vec<Op>) -> Option<()> {
    let f = |low: u32, n: u32| i >> low & ((1 << n) - 1);
    let (rt, rn, size) = (f(0, 5) as Reg, f(5, 5) as Reg, f(30, 2));
    let base = Lin::reg(rn);
    let v = f(26, 1) == 1;
    match f(27, 3) {
        // One or several vectors, whole or a part of each
        1 if v => {
            when(f(31, 1) == 0)?;
            let (q, load, post, o) = (f(30, 1), f(22, 1) == 1, f(23, 1) == 1, f(12, 4));
            let (count, bytes) = match f(24, 1) {
                0 => {
                    when(f(21, 1) == 0)?;
                    let (n, apart) = match o { 0 => (4, true), 2 => (4, false), 4 => (3, true), 6 => (3, false), 7 => (1, false), 8 => (2, true), 10 => (2, false), _ => return None };
                    when(!apart || f(10, 2) != 3 || q == 1)?;
                    (n, n * (8 << q))
                }
                _ => {
                    let n = (f(13, 1) << 1 | f(21, 1)) + 1;
                    let one = match f(14, 2) { 0 => 1, 1 => { when(f(10, 1) == 0)?; 2 } 2 if f(10, 2) == 0 => 4, 2 => { when(f(10, 2) == 1 && f(12, 1) == 0)?; 8 } _ => { when(load && f(12, 1) == 0)?; 1 << f(10, 2) } };
                    (n, n * one)
                }
            };
            when(post || f(16, 5) == 0)?;
            out.push(Op::Touch { at: base, size: bytes, write: !load, align: 1 });
            if load { for k in 0..count { vector(rt as u32 + k, out)? } }
            if post { let m = f(16, 5) as Reg; out.push(Op::Set(rn, if m == 31 { base.more(bytes as i64) } else { plus(base, 1, x(m)) }, 64)); when(rn != 18)? }
            Some(())
        }
        // Shared memory
        1 if f(24, 1) == 0 => {
            let (bytes, rs) = (1 << size, f(16, 5) as Reg);
            let t = into(rt)?;
            when(f(10, 5) == 31)?;
            match (f(23, 1), f(22, 1), f(21, 1), f(15, 1)) {
                (0, 0, 0, _) => { let s = into(rs)?; when(rs == 31 || rs != rt && rs != rn)?; out.extend([Op::Atomic(base, bytes), Op::Any(s, 1)]) }
                (0, 1, 0, _) | (1, 1, 0, 1) => { when(rs == 31)?; out.extend([Op::Touch { at: base, size: bytes, write: false, align: bytes }, Op::Any(t, full(8 * bytes))]) }
                (1, 0, 0, 1) => { when(rs == 31)?; out.push(Op::Touch { at: base, size: bytes, write: true, align: bytes }) }
                (1, _, 1, _) => { let s = into(rs)?; out.extend([Op::Needs(LSE), Op::Atomic(base, bytes), Op::Any(s, full(8 * bytes))]) }
                _ => return None,
            }
            Some(())
        }
        // Constant data at a distance
        3 if f(24, 1) == 0 => {
            let a = Lin { here: true, ..Lin::number(at as i64 + 4 * signed(f(5, 19), 19)) };
            if v { when(size < 3)?; vectors(&[rt], a, 4 << size, true, out)? }
            else { when(size < 3)?; out.push(Op::Load(into(rt)?, a, if size == 1 { 8 } else { 4 }, if size == 2 { 64 } else { 0 })) }
            Some(())
        }
        // Two registers
        5 => {
            let (t2, load, mode) = (f(10, 5) as Reg, f(22, 1) == 1, f(23, 2));
            when(f(25, 1) == 0 && size < 3)?;
            let one = if v { 4 << size } else if size == 2 { 8 } else { 4 };
            when(v || size != 1 || load && mode != 0)?;
            let d = signed(f(15, 7), 7) * one as i64;
            when(!load || rt != t2)?;
            let back = mode & 1 == 1;
            when(!back || rn != 18 && (v || rn == 31 || rn != rt && rn != t2))?;
            if mode == 3 { out.push(Op::Set(rn, base.more(d), 64)) }
            let mut a = if back { base } else { base.more(d) };
            if v { vectors(&[rt, t2], a, one, load, out)? } else {
                if load && rt == rn && rn != 31 { out.push(Op::Set(U, a, 64)); a = Lin::reg(U) }
                for (r, a) in [(rt, a), (t2, a.more(one as i64))] {
                    out.push(if load { Op::Load(into(r)?, a, one, if size == 1 { 64 } else { 0 }) } else { Op::Store(a, one, Some(x(r))) });
                }
            }
            if mode == 1 { out.push(Op::Set(rn, base.more(d), 64)) }
            Some(())
        }
        7 => {
            let o = f(22, 2);
            let one = if v { when(o < 2 || size == 0)?; if o > 1 { 16 } else { 1 << size } } else { 1 << size };
            let load = o != 0 && !(v && o == 2);
            let hint = !v && size == 3 && o == 2;
            when(v || size < 2 || o != 3)?;
            let mut back = None;
            let a = if f(24, 1) == 1 { base.more(f(10, 12) as i64 * one as i64) } else if f(21, 1) == 0 {
                let d = signed(f(12, 9), 9);
                match f(10, 2) {
                    0 => base.more(d),
                    1 => { back = Some(d); base }
                    3 => { back = Some(0); out.push(Op::Set(rn, base.more(d), 64)); base }
                    _ => return None,
                }
            } else if f(10, 2) == 2 {
                when(f(14, 1) == 1)?;
                let y = extended(f(16, 5) as Reg, f(13, 3), f(12, 1) * (one as u32).trailing_zeros(), out);
                plus(base, 1, y)
            } else {
                // One indivisible change
                when(!v && f(10, 2) == 0 && (f(15, 1) == 0 || f(12, 3) == 0))?;
                let t = into(rt)?;
                out.extend([Op::Needs(LSE), Op::Atomic(base, one), Op::Any(t, full(8 * one))]);
                return Some(());
            };
            when(back.is_none() || !hint && rn != 18 && (v || rn == 31 || rn != rt))?;
            if hint { out.clear(); return Some(()) }
            if v { vectors(&[rt], a, one, load, out)? }
            else if load { out.push(Op::Load(into(rt)?, a, one, match o { 2 => 64, 3 => 32, _ => 0 })) }
            else { out.push(Op::Store(a, one, Some(x(rt)))) }
            if let Some(d @ (1.. | ..=-1)) = back { out.push(Op::Set(rn, base.more(d), 64)) }
            Some(())
        }
        _ => None,
    }
}

/// Fractions and vectors. Their contents do not matter, but which exist, and what goes into a register for numbers.
fn fractions(i: u32, out: &mut Vec<Op>) -> Option<()> {
    let f = |low: u32, n: u32| i >> low & ((1 << n) - 1);
    let (rd, u, q, size, w) = (f(0, 5), f(29, 1), f(30, 1), f(22, 2), 32 << f(31, 1));
    let whole = size < 3 || q == 1;
    let (upper, double) = (size >> 1, size & 1);
    let general = |out: &mut Vec<Op>, w: u32| { out.push(Op::Any(into(rd as Reg)?, full(w))); Some(()) };
    if f(24, 5) == 0x1f { when(f(29, 3) == 0 && size < 2)?; return vector(rd, out) }
    if f(24, 5) == 0x1e && f(29, 2) == 0 {
        // One number
        if f(21, 1) == 0 {
            when(size < 2 && (f(15, 1) == 1 || w == 64))?;
            return match (f(19, 2), f(16, 3)) { (0, 2 | 3) => vector(rd, out), (3, 0 | 1) => general(out, w), _ => None };
        }
        if f(10, 6) == 0 {
            let (mode, o) = (f(19, 2), f(16, 3));
            return match o {
                6 | 7 => { when(mode == 0 && size == f(31, 1) || mode == 1 && size == 2 && w == 64)?; if o == 6 { general(out, w) } else { vector(rd, out) } }
                _ if size > 1 => None,
                0 | 1 => general(out, w),
                2 | 3 if mode == 0 => vector(rd, out),
                4 | 5 if mode == 0 => general(out, w),
                _ => None,
            };
        }
        when(f(31, 1) == 0)?;
        let o = f(15, 6);
        if f(10, 5) == 16 { return match (size, o) { (0, 4) | (1, 5) => None, (0 | 1, 0..=5 | 7..=12 | 14 | 15) | (3, 4 | 5) => vector(rd, out), _ => None } }
        when(size < 2)?;
        return match f(10, 2) {
            0 if f(12, 1) == 1 => { when(f(5, 5) == 0)?; vector(rd, out) }
            0 if f(10, 6) == 8 && rd & 7 == 0 => { when(rd & 8 == 0 || f(16, 5) == 0)?; out.push(Op::NoFlags); Some(()) }
            1 => { out.push(Op::NoFlags); Some(()) }
            2 => { when(f(12, 4) < 9)?; vector(rd, out) }
            3 => vector(rd, out),
            _ => None,
        };
    }
    when(f(31, 1) == 0)?;
    let scalar = f(28, 1) == 1;
    when(!scalar || q == 1)?;
    let o = f(12, 5);
    let real = double == 0 || q == 1;
    let shape = f(24, 4);
    let good = if shape == 0xe && f(21, 1) == 1 && f(10, 1) == 1 {
        let o = f(11, 5);
        match (scalar, o) {
            (false, 0 | 2 | 4 | 12..=15 | 18 | 20 | 21) => size < 3,
            (false, 19) => if u == 0 { size < 3 } else { size == 0 },
            (_, 22) => size == 1 || size == 2,
            (false, 3) => true,
            (false, 23) => u == 0 && whole,
            (false, 1 | 5..=11 | 16 | 17) => whole,
            (true, 1 | 5 | 9 | 11) => true,
            (true, 6 | 7 | 8 | 10 | 16 | 17) => size == 3,
            (false, 24 | 26 | 30) => real,
            (false, 25) => u == 0 && real,
            (false, 27) => upper == 0 && real,
            (false, 28) => (u == 1 || upper == 0) && real,
            (false, 29) => u == 1 && real,
            (false, 31) => (u == 0 || upper == 0) && real,
            (true, 26) => u == 1 && upper == 1,
            (true, 27) => u == 0 && upper == 0,
            (true, 28) => u == 1 || upper == 0,
            (true, 29) => u == 1,
            (true, 31) => u == 0,
            _ => false,
        }
    } else if shape == 0xe && f(21, 1) == 1 && f(10, 2) == 0 {
        match f(12, 4) {
            9 | 11 | 13 => u == 0 && (size == 1 || size == 2),
            14 if !scalar && u == 0 => { if size == 3 { out.push(Op::Needs(AES)) } size == 0 || size == 3 }
            15 | 14 => false,
            _ => !scalar && size < 3,
        }
    } else if shape == 0xe && f(17, 5) == 0x10 && f(10, 2) == 2 {
        match (scalar, u, o) {
            (false, 0, 0 | 2 | 4 | 6 | 18 | 20) | (false, 1, 2 | 4 | 6 | 18 | 19 | 20) => size < 3,
            (false, 0, 1 | 5) => size == 0,
            (false, 1, 0 | 5) => size < 2,
            (false, 0, 10) | (false, _, 3 | 7 | 8 | 9 | 11) => whole,
            (true, _, 3 | 7) => true,
            (true, 0, 10) | (true, _, 8 | 9 | 11) => size == 3,
            (true, 0, 20) | (true, 1, 18 | 20) => size < 3,
            (false, 0, 22 | 23) => upper == 0,
            (_, 1, 22) => size == 1,
            (false, _, 24) => (u == 0 || upper == 0) && real,
            (false, _, 25) => real,
            (_, _, 26 | 27) => scalar || real,
            (false, _, 28) => if upper == 0 { real } else { double == 0 },
            (true, _, 28) => upper == 0,
            (_, _, 29) => scalar || real,
            (_, _, 12 | 13) | (_, 0, 14) => upper == 1 && (scalar || real),
            (false, _, 15) => upper == 1 && real,
            (false, 1, 31) => upper == 1 && real,
            (true, 0, 31) => upper == 1,
            _ => false,
        }
    } else if shape == 0xe && f(17, 5) == 0x18 && f(10, 2) == 2 {
        match (scalar, u, o) {
            (false, _, 3 | 10 | 26) | (false, 0, 27) => size < 2 || size == 2 && q == 1,
            (false, 1, 12 | 15) => double == 0 && q == 1,
            (true, 0, 27) => size == 3,
            (true, 1, 12 | 15) => true,
            (true, 1, 13) => upper == 0,
            _ => false,
        }
    } else if shape == 0xe && f(17, 5) == 0x14 && f(10, 2) == 2 {
        // AES: 0100 1110 0010 1000; SHA: 0101 1110 0010 1000
        when(size == 0 && u == 0 && q == 1)?;
        if scalar { out.push(Op::Needs(SHA)); o < 3 } else { out.push(Op::Needs(AES)); (4..8).contains(&o) }
    } else if shape == 0xe && f(21, 1) == 0 && scalar && f(10, 2) == 0 && f(15, 1) == 0 {
        out.push(Op::Needs(SHA));
        size == 0 && u == 0 && f(12, 3) < 7
    } else if shape == 0xe && size == 0 && f(21, 1) == 0 && f(15, 1) == 0 && f(10, 1) == 1 {
        // To and from a part of a vector
        let (k, how) = (f(16, 4).trailing_zeros(), f(11, 4));
        when(f(16, 4) != 0)?;
        match (scalar, u, how) {
            (true, 0, 0) => true,
            (true, ..) => false,
            (_, 1, _) => q == 1 && how & ((1 << k) - 1) == 0,
            (_, _, 0) => k < 3 || q == 1,
            (_, _, 1) => f(16, 5) == 1 << k && (k < 3 || q == 1),
            (_, _, 3) => q == 1,
            (_, _, 5) => { when(k < 2 + q)?; return general(out, 32 << q) }
            (_, _, 7) => { when((k == 3) == (q == 1))?; return general(out, 8 << k) }
            _ => false,
        }
    } else if shape == 0xe && f(21, 1) == 0 && !scalar && f(15, 1) == 0 && f(10, 1) == 0 {
        match (u, f(11, 1)) {
            (1, _) => size == 0 && (q == 1 || f(14, 1) == 0),
            (_, 0) => size == 0,
            _ => f(12, 2) != 0 && whole,
        }
    } else if shape == 0xf && f(10, 1) == 1 && f(23, 1) == 0 {
        let (high, o) = (f(19, 4), f(11, 5));
        if high == 0 { !scalar && f(11, 1) == 0 && (u == 0 || q == 1 || f(12, 4) != 15) } else {
            let big = high >= 8;
            let all = if scalar { big } else { !big || q == 1 };
            match o {
                0 | 2 | 4 | 6 | 10 => all,
                8 => u == 1 && all,
                12 => u == 1 && (scalar || all),
                14 => scalar || all,
                16 | 17 => !big && (!scalar || u == 1),
                18 | 19 => !big,
                20 => !big && !scalar,
                28 | 31 => high >= 4 && (scalar || all),
                _ => false,
            }
        }
    } else if shape == 0xf && f(10, 1) == 0 {
        let some = size == 1 || size == 2;
        match (u, f(12, 4)) {
            (0, 3 | 7 | 11 | 12 | 13) => some,
            (0, 2 | 6 | 8 | 10) | (1, 0 | 2 | 4 | 6 | 10) => some && !scalar,
            (0, 1 | 5 | 9) | (1, 9) => size == 2 || size == 3 && f(21, 1) == 0 && q == 1,
            _ => false,
        }
    } else { false };
    when(good)?;
    vector(rd, out)
}
