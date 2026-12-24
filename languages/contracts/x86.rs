//! What x86-64 instructions do, as far as Canary's rules are concerned. An Emperor profile: it decides from the exact bytes.
//!
//! An instruction that is not here does not exist. One that is here is read completely, or not at all.
use crate::check::{Cond, Join, Lin, Machine, Op, Part, Reg, TEMP};
use alloc::vec::Vec;

/// System V: arguments in rdi, rsi, rdx, rcx, r8, r9.
pub static MACHINE: Machine = Machine {
    stack: 4, kept: &[3, 5, 12, 13, 14, 15], inputs: &[7, 6, 2, 1, 8, 9], output: 0, pushed: 8, red: 128, entry: 8, step: 1, call: 5, link: None, level: 1, fill: 0xcc, decode,
};
/// What a processor needs beyond the first x86-64: the levels v2 and v3, AES and carry-less products, SHA.
pub const V2: u32 = 1;
pub const V3: u32 = 2;
pub const AES: u32 = 4;
pub const SHA: u32 = 8;

const T: Reg = TEMP;
const U: Reg = TEMP + 1;
const RSP: Reg = 4;
const ALL: u64 = u64::MAX;

/// Vector instructions. Map and prefix, first and last opcode, size of the memory operand, what is special.
struct Row(u8, u8, u8, u8, Size, u32);
#[derive(Clone, Copy, PartialEq)]
enum Size { V, H, Q4, Q8, B, W, D, Q, X, Dq }
use Size::*;
const N: u32 = 1; // a third operand in VEX
const I: u32 = 2; // a byte of immediate follows
const S: u32 = 4; // writes memory, or its r/m register
const UN: u32 = 8; // any address, also without VEX
const AL: u32 = 16; // aligned, also with VEX
const R: u32 = 32; // registers only
const M: u32 = 64; // memory only
const VX: u32 = 128; // only with VEX
const LG: u32 = 256; // only without
const Y1: u32 = 512; // 32 bytes only
const X1: u32 = 1024; // 16 bytes only
const F: u32 = 2048; // changes flags
const W0: u32 = 1 << 12;
const W1: u32 = 1 << 13;
const L2: u32 = 1 << 15; // needs v2 without VEX
const AE: u32 = 1 << 16;
const SH: u32 = 1 << 17;
const S1: u32 = 1 << 18; // the third operand is there only with a register, or only with a load from a register
const OP: u32 = 1 << 19; // the fourth operand is in the immediate, its lowest bits are 0
/// Prefixes: 0 none, 1 66, 2 F3, 3 F2.
const TABLE: &[Row] = &[
    Row(1, 0, 0x10, 0x10, V, UN), Row(1, 1, 0x10, 0x10, V, UN), Row(1, 2, 0x10, 0x10, D, S1), Row(1, 3, 0x10, 0x10, Q, S1),
    Row(1, 0, 0x11, 0x11, V, UN | S), Row(1, 1, 0x11, 0x11, V, UN | S), Row(1, 2, 0x11, 0x11, D, S | S1), Row(1, 3, 0x11, 0x11, Q, S | S1),
    Row(1, 0, 0x12, 0x12, Q, N | X1), Row(1, 1, 0x12, 0x12, Q, N | X1 | M), Row(1, 2, 0x12, 0x12, V, L2), Row(1, 3, 0x12, 0x12, Dq, L2 | UN),
    Row(1, 0, 0x13, 0x13, Q, S | M | X1), Row(1, 1, 0x13, 0x13, Q, S | M | X1), Row(1, 0, 0x14, 0x15, V, N), Row(1, 1, 0x14, 0x15, V, N),
    Row(1, 0, 0x16, 0x16, Q, N | X1), Row(1, 1, 0x16, 0x16, Q, N | X1 | M), Row(1, 2, 0x16, 0x16, V, L2), Row(1, 0, 0x17, 0x17, Q, S | M | X1), Row(1, 1, 0x17, 0x17, Q, S | M | X1),
    Row(1, 0, 0x28, 0x28, V, AL), Row(1, 1, 0x28, 0x28, V, AL), Row(1, 0, 0x29, 0x29, V, AL | S), Row(1, 1, 0x29, 0x29, V, AL | S),
    Row(1, 0, 0x2b, 0x2b, V, AL | S | M), Row(1, 1, 0x2b, 0x2b, V, AL | S | M),
    Row(1, 0, 0x2e, 0x2f, D, F), Row(1, 1, 0x2e, 0x2f, Q, F),
    Row(1, 0, 0x51, 0x51, V, 0), Row(1, 1, 0x51, 0x51, V, 0), Row(1, 2, 0x51, 0x51, D, N), Row(1, 3, 0x51, 0x51, Q, N),
    Row(1, 0, 0x52, 0x53, V, 0), Row(1, 2, 0x52, 0x53, D, N), Row(1, 0, 0x54, 0x57, V, N), Row(1, 1, 0x54, 0x57, V, N),
    Row(1, 0, 0x58, 0x59, V, N), Row(1, 1, 0x58, 0x59, V, N), Row(1, 2, 0x58, 0x59, D, N), Row(1, 3, 0x58, 0x59, Q, N),
    Row(1, 0, 0x5a, 0x5a, H, UN), Row(1, 1, 0x5a, 0x5a, V, 0), Row(1, 2, 0x5a, 0x5a, D, N), Row(1, 3, 0x5a, 0x5a, Q, N),
    Row(1, 0, 0x5b, 0x5b, V, 0), Row(1, 1, 0x5b, 0x5b, V, 0), Row(1, 2, 0x5b, 0x5b, V, 0),
    Row(1, 0, 0x5c, 0x5f, V, N), Row(1, 1, 0x5c, 0x5f, V, N), Row(1, 2, 0x5c, 0x5f, D, N), Row(1, 3, 0x5c, 0x5f, Q, N),
    Row(1, 1, 0x60, 0x6d, V, N), Row(1, 1, 0x6f, 0x6f, V, AL), Row(1, 2, 0x6f, 0x6f, V, UN),
    Row(1, 1, 0x70, 0x70, V, I), Row(1, 2, 0x70, 0x70, V, I), Row(1, 3, 0x70, 0x70, V, I),
    Row(1, 1, 0x74, 0x76, V, N), Row(1, 1, 0x7c, 0x7d, V, N | L2), Row(1, 3, 0x7c, 0x7d, V, N | L2), Row(1, 2, 0x7e, 0x7e, Q, X1),
    Row(1, 1, 0x7f, 0x7f, V, AL | S), Row(1, 2, 0x7f, 0x7f, V, UN | S),
    Row(1, 0, 0xc2, 0xc2, V, N | I), Row(1, 1, 0xc2, 0xc2, V, N | I), Row(1, 2, 0xc2, 0xc2, D, N | I), Row(1, 3, 0xc2, 0xc2, Q, N | I),
    Row(1, 0, 0xc6, 0xc6, V, N | I), Row(1, 1, 0xc6, 0xc6, V, N | I), Row(1, 1, 0xd0, 0xd0, V, N | L2), Row(1, 3, 0xd0, 0xd0, V, N | L2),
    Row(1, 1, 0xd1, 0xd3, X, N), Row(1, 1, 0xd4, 0xd5, V, N), Row(1, 1, 0xd6, 0xd6, Q, S | X1), Row(1, 1, 0xd8, 0xe0, V, N), Row(1, 1, 0xe1, 0xe2, X, N), Row(1, 1, 0xe3, 0xe5, V, N),
    Row(1, 1, 0xe6, 0xe6, V, 0), Row(1, 2, 0xe6, 0xe6, H, UN), Row(1, 3, 0xe6, 0xe6, V, 0), Row(1, 1, 0xe7, 0xe7, V, AL | S | M), Row(1, 1, 0xe8, 0xef, V, N),
    Row(1, 3, 0xf0, 0xf0, V, UN | M | L2), Row(1, 1, 0xf1, 0xf3, X, N), Row(1, 1, 0xf4, 0xf6, V, N), Row(1, 1, 0xf8, 0xfe, V, N),
    Row(2, 1, 0x00, 0x0b, V, N | L2), Row(2, 1, 0x10, 0x10, V, LG | L2), Row(2, 1, 0x14, 0x15, V, LG | L2), Row(2, 1, 0x17, 0x17, V, F | L2),
    Row(2, 1, 0x18, 0x18, D, VX | W0), Row(2, 1, 0x19, 0x19, Q, VX | W0 | Y1), Row(2, 1, 0x1a, 0x1a, X, VX | W0 | Y1 | M), Row(2, 1, 0x1c, 0x1e, V, L2),
    Row(2, 1, 0x20, 0x20, H, UN | L2), Row(2, 1, 0x21, 0x21, Q4, UN | L2), Row(2, 1, 0x22, 0x22, Q8, UN | L2), Row(2, 1, 0x23, 0x23, H, UN | L2), Row(2, 1, 0x24, 0x24, Q4, UN | L2), Row(2, 1, 0x25, 0x25, H, UN | L2),
    Row(2, 1, 0x28, 0x29, V, N | L2), Row(2, 1, 0x2a, 0x2a, V, AL | M | L2), Row(2, 1, 0x2b, 0x2b, V, N | L2),
    Row(2, 1, 0x2c, 0x2d, V, N | VX | M | W0), Row(2, 1, 0x2e, 0x2f, V, N | VX | M | S | W0),
    Row(2, 1, 0x30, 0x30, H, UN | L2), Row(2, 1, 0x31, 0x31, Q4, UN | L2), Row(2, 1, 0x32, 0x32, Q8, UN | L2), Row(2, 1, 0x33, 0x33, H, UN | L2), Row(2, 1, 0x34, 0x34, Q4, UN | L2), Row(2, 1, 0x35, 0x35, H, UN | L2),
    Row(2, 1, 0x36, 0x36, V, N | VX | W0 | Y1), Row(2, 1, 0x37, 0x40, V, N | L2), Row(2, 1, 0x41, 0x41, X, X1 | L2), Row(2, 1, 0x45, 0x45, V, N | VX), Row(2, 1, 0x46, 0x46, V, N | VX | W0), Row(2, 1, 0x47, 0x47, V, N | VX),
    Row(2, 1, 0x58, 0x58, D, VX | W0), Row(2, 1, 0x59, 0x59, Q, VX | W0), Row(2, 1, 0x5a, 0x5a, X, VX | W0 | Y1 | M), Row(2, 1, 0x78, 0x78, B, VX | W0), Row(2, 1, 0x79, 0x79, W, VX | W0),
    Row(2, 1, 0x8c, 0x8c, V, N | VX | M), Row(2, 1, 0x8e, 0x8e, V, N | VX | M | S),
    Row(2, 1, 0x96, 0x98, V, N | VX), Row(2, 1, 0x9a, 0x9a, V, N | VX), Row(2, 1, 0x9c, 0x9c, V, N | VX), Row(2, 1, 0x9e, 0x9e, V, N | VX),
    Row(2, 1, 0xa6, 0xa8, V, N | VX), Row(2, 1, 0xaa, 0xaa, V, N | VX), Row(2, 1, 0xac, 0xac, V, N | VX), Row(2, 1, 0xae, 0xae, V, N | VX),
    Row(2, 1, 0xb6, 0xb8, V, N | VX), Row(2, 1, 0xba, 0xba, V, N | VX), Row(2, 1, 0xbc, 0xbc, V, N | VX), Row(2, 1, 0xbe, 0xbe, V, N | VX),
    Row(2, 1, 0x99, 0x99, D, N | VX | W0), Row(2, 1, 0x9b, 0x9b, D, N | VX | W0), Row(2, 1, 0x9d, 0x9d, D, N | VX | W0), Row(2, 1, 0x9f, 0x9f, D, N | VX | W0),
    Row(2, 1, 0xa9, 0xa9, D, N | VX | W0), Row(2, 1, 0xab, 0xab, D, N | VX | W0), Row(2, 1, 0xad, 0xad, D, N | VX | W0), Row(2, 1, 0xaf, 0xaf, D, N | VX | W0),
    Row(2, 1, 0xb9, 0xb9, D, N | VX | W0), Row(2, 1, 0xbb, 0xbb, D, N | VX | W0), Row(2, 1, 0xbd, 0xbd, D, N | VX | W0), Row(2, 1, 0xbf, 0xbf, D, N | VX | W0),
    Row(2, 1, 0x99, 0x99, Q, N | VX | W1), Row(2, 1, 0x9b, 0x9b, Q, N | VX | W1), Row(2, 1, 0x9d, 0x9d, Q, N | VX | W1), Row(2, 1, 0x9f, 0x9f, Q, N | VX | W1),
    Row(2, 1, 0xa9, 0xa9, Q, N | VX | W1), Row(2, 1, 0xab, 0xab, Q, N | VX | W1), Row(2, 1, 0xad, 0xad, Q, N | VX | W1), Row(2, 1, 0xaf, 0xaf, Q, N | VX | W1),
    Row(2, 1, 0xb9, 0xb9, Q, N | VX | W1), Row(2, 1, 0xbb, 0xbb, Q, N | VX | W1), Row(2, 1, 0xbd, 0xbd, Q, N | VX | W1), Row(2, 1, 0xbf, 0xbf, Q, N | VX | W1),
    Row(2, 1, 0xdb, 0xdb, X, X1 | AE), Row(2, 1, 0xdc, 0xdf, X, N | X1 | AE), Row(2, 0, 0xc8, 0xcd, X, LG | SH),
    Row(3, 1, 0x00, 0x01, V, I | VX | Y1 | W1), Row(3, 1, 0x02, 0x02, V, N | I | VX | W0), Row(3, 1, 0x04, 0x05, V, I | VX | W0), Row(3, 1, 0x06, 0x06, V, N | I | VX | Y1 | W0),
    Row(3, 1, 0x08, 0x09, V, I | L2), Row(3, 1, 0x0a, 0x0a, D, N | I | L2), Row(3, 1, 0x0b, 0x0b, Q, N | I | L2), Row(3, 1, 0x0c, 0x0f, V, N | I | L2),
    Row(3, 1, 0x18, 0x18, X, N | I | VX | Y1 | W0), Row(3, 1, 0x19, 0x19, X, I | S | VX | Y1 | W0), Row(3, 1, 0x38, 0x38, X, N | I | VX | Y1 | W0), Row(3, 1, 0x39, 0x39, X, I | S | VX | Y1 | W0),
    Row(3, 1, 0x40, 0x40, V, N | I | L2), Row(3, 1, 0x41, 0x41, X, N | I | X1 | L2), Row(3, 1, 0x42, 0x42, V, N | I | L2), Row(3, 1, 0x44, 0x44, X, N | I | X1 | AE), Row(3, 1, 0x46, 0x46, V, N | I | VX | Y1 | W0),
    Row(3, 1, 0x4a, 0x4c, V, N | I | VX | W0 | OP), Row(3, 1, 0xdf, 0xdf, X, I | X1 | AE), Row(3, 0, 0xcc, 0xcc, X, I | LG | SH),
];

#[derive(Clone, Copy)]
enum Place { Reg(u8), Mem(Lin) }
struct Code<'a> { b: &'a [u8], at: usize, start: usize }
impl Code<'_> {
    fn byte(&mut self) -> Option<u8> { let v = *self.b.get(self.at)?; self.at += 1; if self.at - self.start > 15 { None } else { Some(v) } }
    fn number(&mut self, n: u32) -> Option<i64> {
        let mut v = 0u64;
        for i in 0..n { v |= (self.byte()? as u64) << (8 * i) }
        let k = 64 - 8 * n;
        Some((v << k) as i64 >> k)
    }
    /// The register field and the other operand. For a place counted from the instruction, the end is added later.
    fn operands(&mut self, r: u8, x: u8, b: u8) -> Option<(u8, Place)> {
        let m = self.byte()?;
        let reg = m >> 3 & 7 | r << 3;
        if m >> 6 == 3 { return Some((reg, Place::Reg(m & 7 | b << 3))) }
        let mut e = Lin::number(0);
        let mut base = Some(m & 7 | b << 3);
        if m & 7 == 4 {
            let s = self.byte()?;
            let index = s >> 3 & 7 | x << 3;
            base = Some(s & 7 | b << 3);
            if index != 4 { e.t[1] = (index, 1 << (s >> 6)) }
            if s & 7 == 5 && m >> 6 == 0 { base = None; e.c = self.number(4)?; }
        } else if m & 7 == 5 && m >> 6 == 0 {
            base = None;
            e.c = self.number(4)?;
            e.here = true;
        }
        if let Some(b) = base { e.t[0] = (b, 1) } else if !e.here && e.t[1].1 == 0 { return None }
        match m >> 6 { 1 => e.c = self.number(1)?, 2 => e.c = self.number(4)?, _ => {} }
        Some((reg, Place::Mem(e)))
    }
}
fn full(w: u32) -> u64 { if w == 64 { ALL } else { (1 << w) - 1 } }
fn reg(r: Reg) -> Lin { Lin::reg(r) }
/// a + k·b, each of at most one register
fn plus(a: Lin, k: i64, b: Lin) -> Lin { Lin { c: a.c.wrapping_add(b.c.wrapping_mul(k)), t: [a.t[0], (b.t[0].0, b.t[0].1 * k)], here: false } }
const CONDS: [Cond; 16] = {
    use Cond::*;
    [Unknown, Unknown, Below, AboveEq, Eq, Ne, BelowEq, Above, Minus, Plus, Unknown, Unknown, Less, GreaterEq, LessEq, Greater]
};

pub fn decode(b: &[u8], start: usize, out: &mut Vec<Op>) -> Option<usize> {
    let mut c = Code { b, at: start, start };
    let (mut p66, mut rep, mut lock, mut cs) = (0, 0u8, false, false);
    let mut o = c.byte()?;
    loop {
        match o {
            0x66 => p66 += 1,
            0xf2 | 0xf3 if rep == 0 => rep = o,
            0xf0 if !lock => lock = true,
            0x2e if !cs => cs = true,
            _ => break,
        }
        o = c.byte()?;
    }
    if o == 0xc4 || o == 0xc5 { if p66 > 0 || rep != 0 || lock || cs { return None } return vex(c, o, out) }
    let mut rex = 0;
    if o & 0xf0 == 0x40 { rex = o; o = c.byte()? }
    let (r, x, bb) = (rex >> 2 & 1, rex >> 1 & 1, rex & 1);
    let word = if rex & 8 != 0 { 64 } else if p66 > 0 { 16 } else { 32 };
    // Prefixes without a meaning are for filling only.
    let two = if o == 0x0f { Some(c.byte()?) } else { None };
    if (cs || p66 > 1) && !(two == Some(0x1f) || o == 0x90) { return None }
    let plain = !lock && rep == 0;
    let jump = |end: usize, d: i64| end as i64 + d;
    let Some(o2) = two else {
        return match o {
            // add or adc sbb and sub xor cmp
            0x00..=0x3d if o & 7 < 6 => {
                let w = if o & 1 == 0 { 8 } else { word };
                if rep != 0 { return None }
                if o & 7 >= 4 {
                    if lock { return None }
                    let v = c.number(w.min(32) / 8)?;
                    return binary(c, o >> 3, Place::Reg(0), Lin::number(v), w, false, rex, out);
                }
                let (g, m) = c.operands(r, x, bb)?;
                let (g, high) = narrow(g, w, rex, out);
                if o & 2 == 0 { return binary(c, o >> 3, m, reg(g), w, lock, rex, out) }
                if lock { return None }
                let v = source(&c, m, w, rex, out)?;
                if high { if o >> 3 == 7 { out.push(Op::NoFlags); return end(c) } return None }
                binary(c, o >> 3, Place::Reg(g), v, w, false, rex, out)
            }
            0x50..=0x57 if plain && p66 == 0 => {
                let g = o & 7 | bb << 3;
                if g == RSP { return None }
                out.extend([Op::Set(RSP, reg(RSP).more(-8), 64), Op::Store(reg(RSP), 8, Some(reg(g)))]);
                end(c)
            }
            0x58..=0x5f if plain && p66 == 0 => {
                let g = o & 7 | bb << 3;
                if g == RSP { return None }
                out.extend([Op::Load(g, reg(RSP), 8, 0), Op::Set(RSP, reg(RSP).more(8), 64)]);
                end(c)
            }
            0x63 if plain && word == 64 => {
                let (g, m) = c.operands(r, x, bb)?;
                match m { Place::Reg(m) => out.push(Op::Sign(g, reg(m), 32, 64)), Place::Mem(e) => out.push(Op::Load(g, fix(e, c.at), 4, 64)) }
                if g == RSP { None } else { end(c) }
            }
            0x69 | 0x6b if plain && word > 16 => {
                let (g, m) = c.operands(r, x, bb)?;
                let k = c.number(if o == 0x69 { 4 } else { 1 })?;
                let v = source(&c, m, word, rex, out)?;
                if g == RSP { return None }
                out.extend([Op::Times(g, v, Lin::number(k), word), Op::NoFlags]);
                end(c)
            }
            0x70..=0x7f if plain && p66 == 0 && rex == 0 => { let d = c.number(1)?; branch(o & 15, jump(c.at, d), out); end(c) }
            0x80 | 0x81 | 0x83 => {
                let w = if o == 0x80 { 8 } else { word };
                if rep != 0 { return None }
                let (g, m) = c.operands(0, x, bb)?;
                let v = c.number(if o == 0x81 { w.min(32) / 8 } else { 1 })?;
                binary(c, g & 7, m, Lin::number(v), w, lock, rex, out)
            }
            0x84 | 0x85 if plain => {
                let w = if o == 0x84 { 8 } else { word };
                let (g, m) = c.operands(r, x, bb)?;
                let same = matches!(m, Place::Reg(k) if k == g);
                let (g, high) = narrow(g, w, rex, out);
                source(&c, m, w, rex, out)?;
                out.push(if same && !high { Op::Flags(reg(g), Lin::number(0), w, true) } else { Op::NoFlags });
                end(c)
            }
            0x86 | 0x87 if rep == 0 => {
                let w = if o == 0x86 { 8 } else { word };
                let (g, m) = c.operands(r, x, bb)?;
                if w == 8 && rex == 0 && g > 3 || g == RSP { return None }
                match m {
                    Place::Reg(k) => {
                        if lock || w < 32 && !(w == 16 && k == g) || k == RSP { return None }
                        if w >= 32 { out.extend([Op::Set(T, reg(g), 64), Op::Set(g, reg(k), w), Op::Set(k, reg(T), w)]) }
                    }
                    Place::Mem(e) => { out.extend([Op::Atomic(fix(e, c.at), w / 8), Op::Any(T, full(w))]); keep(g, w, out) }
                }
                end(c)
            }
            0x88 | 0x89 if plain => {
                let w = if o == 0x88 { 8 } else { word };
                let (g, m) = c.operands(r, x, bb)?;
                let (g, high) = narrow(g, w, rex, out);
                match m {
                    Place::Reg(k) => { if w < 32 { if high { out.push(Op::Any(T, 255)) } else { out.push(Op::Set(T, reg(g), w)) } } put(&c, k, reg(g), w, rex, out)? }
                    Place::Mem(e) => out.push(Op::Store(fix(e, c.at), w / 8, if high { None } else { Some(reg(g)) })),
                }
                end(c)
            }
            0x8a | 0x8b if plain => {
                let w = if o == 0x8a { 8 } else { word };
                let (g, m) = c.operands(r, x, bb)?;
                match m {
                    Place::Mem(e) if w >= 32 => { if g == RSP { return None } out.push(Op::Load(g, fix(e, c.at), w / 8, 0)) }
                    _ => { let v = source(&c, m, w, rex, out)?; if w < 32 && v.t[0].0 != T { out.push(Op::Set(T, v, w)) } put(&c, g, v, w, rex, out)? }
                }
                end(c)
            }
            0x8d if plain && word > 16 => {
                let (g, m) = c.operands(r, x, bb)?;
                let Place::Mem(e) = m else { return None };
                if e.here && word != 64 { return None }
                out.push(Op::Set(g, fix(e, c.at), word));
                if g == RSP && word != 64 { None } else { end(c) }
            }
            0x90 if !lock && (rep == 0 || rep == 0xf3 && p66 == 0) && bb == 0 => end(c), // nop, pause
            0x91..=0x97 if plain && word > 16 => {
                let g = o & 7 | bb << 3;
                if g == RSP { return None }
                out.extend([Op::Set(T, reg(0), 64), Op::Set(0, reg(g), word), Op::Set(g, reg(T), word)]);
                end(c)
            }
            0x98 if plain && word > 16 => { out.push(Op::Sign(0, reg(0), word / 2, word)); end(c) }
            0x99 if plain && word > 16 => { out.push(Op::Split(2, reg(0), word, word - 1, Part::Signed)); end(c) }
            // Repeated moves and fills. The direction flag is never set.
            0xa4 | 0xa5 | 0xaa | 0xab if rep == 0xf3 && !lock && p66 == 0 => {
                let n = if o & 1 == 0 { 1 } else { word / 8 } as i64;
                out.push(Op::Span(reg(7), reg(1), n as u32, true));
                if o < 0xa8 { out.push(Op::Span(reg(6), reg(1), n as u32, false)); out.push(Op::Set(6, Lin::two(6, 1, 1, n, 0), 64)) }
                out.extend([Op::Set(7, Lin::two(7, 1, 1, n, 0), 64), Op::Set(1, Lin::number(0), 64)]);
                end(c)
            }
            0xa8 | 0xa9 if plain => {
                let w = if o == 0xa8 { 8 } else { word };
                let k = c.number(w.min(32) / 8)?;
                masked(T, reg(0), k as u64 & full(w), w, out);
                out.push(Op::Flags(reg(T), Lin::number(0), w, true));
                end(c)
            }
            0xb0..=0xb7 if plain && p66 == 0 => { let v = c.number(1)?; out.push(Op::Set(T, Lin::number(v & 255), 64)); put(&c, o & 7 | bb << 3, reg(T), 8, rex, out)?; end(c) }
            0xb8..=0xbf if plain => {
                let g = o & 7 | bb << 3;
                if g == RSP || word == 16 { return None }
                let v = if word == 64 { c.number(8)? } else { c.number(4)? & 0xffff_ffff };
                out.push(Op::Set(g, Lin::number(v), 64));
                end(c)
            }
            0xc0 | 0xc1 | 0xd0 | 0xd1 | 0xd2 | 0xd3 if plain => {
                let w = if o & 1 == 0 { 8 } else { word };
                let (g, m) = c.operands(0, x, bb)?;
                let k = match o { 0xc0 | 0xc1 => Some(c.number(1)? as u32 & if w == 64 { 63 } else { 31 }), 0xd0 | 0xd1 => Some(1), _ => None };
                shift(c, g & 7, m, k, w, rex, out)
            }
            0xc3 if !lock && rep != 0xf2 && p66 == 0 && rex == 0 => { out.push(Op::Return); end(c) }
            0xc6 | 0xc7 if plain => {
                let w = if o == 0xc6 { 8 } else { word };
                let (g, m) = c.operands(0, x, bb)?;
                if g != 0 { return None }
                let v = Lin::number(c.number(w.min(32) / 8)?);
                match m {
                    Place::Mem(e) => out.push(Op::Store(fix(e, c.at), w / 8, Some(v))),
                    Place::Reg(k) => { if w < 32 { out.push(Op::Set(T, v, w)) } put(&c, k, v, w, rex, out)? }
                }
                end(c)
            }
            0xc9 if plain && p66 == 0 => { out.extend([Op::Set(RSP, reg(5), 64), Op::Load(5, reg(RSP), 8, 0), Op::Set(RSP, reg(RSP).more(8), 64)]); end(c) }
            0xe8 if plain && p66 == 0 && rex == 0 => { let d = c.number(4)?; out.push(Op::Call(jump(c.at, d))); end(c) }
            0xe9 | 0xeb if plain && p66 == 0 && rex == 0 => { let d = c.number(if o == 0xe9 { 4 } else { 1 })?; out.push(Op::Go(jump(c.at, d))); end(c) }
            0xf6 | 0xf7 if rep == 0 => {
                let w = if o == 0xf6 { 8 } else { word };
                let (g, m) = c.operands(0, x, bb)?;
                match g & 7 {
                    0 if !lock => {
                        let k = c.number(w.min(32) / 8)?;
                        let v = source(&c, m, w, rex, out)?;
                        masked(T, v, k as u64 & full(w), w, out);
                        out.push(Op::Flags(reg(T), Lin::number(0), w, true));
                        end(c)
                    }
                    n @ (2 | 3) => {
                        if lock { let Place::Mem(e) = m else { return None }; out.extend([Op::Atomic(fix(e, c.at), w / 8), Op::NoFlags]); return end(c) }
                        let v = source(&c, m, w, rex, out)?;
                        let v = Lin { c: if n == 2 { -1 } else { 0 }, t: [(v.t[0].0, -1), (0, 0)], here: false };
                        if n == 3 { out.push(Op::Flags(v, Lin::number(0), w, false)) }
                        write(&c, m, v, w, rex, out)?;
                        end(c)
                    }
                    4 | 5 if w > 16 && !lock => { source(&c, m, w, rex, out)?; out.extend([Op::Any(0, full(w)), Op::Any(2, full(w)), Op::NoFlags]); end(c) }
                    6 if w > 16 && !lock => {
                        let v = source(&c, m, w, rex, out)?;
                        out.extend([Op::Zero(reg(2), w), Op::Divide(0, 2, reg(0), v, w, true), Op::NoFlags]);
                        end(c)
                    }
                    _ => None,
                }
            }
            0xfe | 0xff if rep == 0 => {
                let w = if o == 0xfe { 8 } else { word };
                let (g, m) = c.operands(0, x, bb)?;
                if g > 1 { return None }
                if lock { let Place::Mem(e) = m else { return None }; out.extend([Op::Atomic(fix(e, c.at), w / 8), Op::NoFlags]); return end(c) }
                let v = source(&c, m, w, rex, out)?.more(if g == 0 { 1 } else { -1 });
                out.push(Op::Flags(v, Lin::number(0), w, false));
                write(&c, m, v, w, rex, out)?;
                end(c)
            }
            _ => None,
        };
    };
    if lock && !matches!(o2, 0xb0 | 0xb1 | 0xc0 | 0xc1) { return None }
    match o2 {
        0x1e if rep == 0xf3 && p66 == 0 && rex == 0 => { if c.byte()? == 0xfa { end(c) } else { None } } // endbr64
        0x1f if rep == 0 => { c.operands(r, x, bb)?; end(c) }
        0xae if plain && p66 == 0 && rex == 0 => { if matches!(c.byte()?, 0xe8 | 0xf0 | 0xf8) { end(c) } else { None } } // fences
        0x40..=0x4f if plain && word > 16 => {
            let (g, m) = c.operands(r, x, bb)?;
            let v = source(&c, m, word, rex, out)?;
            if g == RSP { return None }
            out.push(Op::Pick(g, CONDS[o2 as usize & 15], v, reg(g), word));
            end(c)
        }
        0x80..=0x8f if plain && p66 == 0 && rex == 0 => { let d = c.number(4)?; branch(o2 & 15, jump(c.at, d), out); end(c) }
        0x90..=0x9f if plain && p66 == 0 => {
            let (_, m) = c.operands(0, x, bb)?;
            out.push(Op::Pick(T, CONDS[o2 as usize & 15], Lin::number(1), Lin::number(0), 64));
            write(&c, m, reg(T), 8, rex, out)?;
            end(c)
        }
        0xa3 | 0xba if plain && word > 16 => {
            let (g, m) = c.operands(r, x, bb)?;
            if o2 == 0xba {
                c.number(1)?;
                if g & 7 < 4 { return None }
                if g & 7 > 4 { let Place::Reg(k) = m else { return None }; if k == RSP { return None } out.push(Op::Any(k, full(word))) } else { source(&c, m, word, rex, out)?; }
            } else if let Place::Mem(_) = m { return None }
            out.push(Op::NoFlags);
            end(c)
        }
        0xab | 0xb3 | 0xbb if plain && word > 16 => {
            let (_, m) = c.operands(r, x, bb)?;
            let Place::Reg(k) = m else { return None };
            if k == RSP { return None }
            out.extend([Op::Any(k, full(word)), Op::NoFlags]);
            end(c)
        }
        0xa4 | 0xac | 0xa5 | 0xad if plain && word > 16 => {
            let (_, m) = c.operands(r, x, bb)?;
            let Place::Reg(k) = m else { return None };
            if o2 & 1 == 0 { c.number(1)?; }
            if k == RSP { return None }
            out.extend([Op::Any(k, full(word)), Op::NoFlags]);
            end(c)
        }
        0xaf if plain && word > 16 => {
            let (g, m) = c.operands(r, x, bb)?;
            let v = source(&c, m, word, rex, out)?;
            if g == RSP { return None }
            out.extend([Op::Times(g, reg(g), v, word), Op::NoFlags]);
            end(c)
        }
        0xb0 | 0xb1 if lock && rep == 0 => {
            let w = if o2 == 0xb0 { 8 } else { word };
            let (_, m) = c.operands(r, x, bb)?;
            let Place::Mem(e) = m else { return None };
            out.extend([Op::Atomic(fix(e, c.at), w / 8), Op::Any(T, full(w))]);
            // If the comparison holds, eax is not written, and what stood above it stays.
            if w == 32 { out.push(Op::Any(0, ALL)) } else { keep(0, w, out) }
            out.push(Op::NoFlags);
            end(c)
        }
        0xc0 | 0xc1 if lock && rep == 0 => {
            let w = if o2 == 0xc0 { 8 } else { word };
            let (g, m) = c.operands(r, x, bb)?;
            let Place::Mem(e) = m else { return None };
            if g == RSP || w == 8 && rex == 0 && g > 3 { return None }
            out.extend([Op::Atomic(fix(e, c.at), w / 8), Op::Any(T, full(w))]);
            keep(g, w, out);
            out.push(Op::NoFlags);
            end(c)
        }
        0xb6 | 0xb7 | 0xbe | 0xbf if plain && word > 16 => {
            let w = if o2 & 1 == 0 { 8 } else { 16 };
            let (g, m) = c.operands(r, x, bb)?;
            if g == RSP { return None }
            let sign = if o2 > 0xba { word } else { 0 };
            match m {
                Place::Mem(e) => out.push(Op::Load(g, fix(e, c.at), w / 8, sign)),
                Place::Reg(_) => { let v = source(&c, m, w, rex, out)?; out.push(if sign == 0 { Op::Set(g, v, w) } else { Op::Sign(g, v, w, word) }) }
            }
            end(c)
        }
        0xb8 | 0xbc | 0xbd if !lock && word > 16 && rep != 0xf2 && (o2 != 0xb8 || rep == 0xf3) => {
            let (g, m) = c.operands(r, x, bb)?;
            let v = source(&c, m, word, rex, out)?;
            if g == RSP { return None }
            // Without the newer instructions the same bytes mean the older ones, which leave the result open for zero.
            match o2 { 0xb8 => out.extend([Op::Needs(V2), Op::Any(g, word as u64)]), 
                // On a processor that does not know lzcnt the same bytes are bsr, which counts from the other end. What is true of both counts.
                0xbd if rep == 0xf3 => out.extend([Op::Needs(V3), Op::Top(g, v, word)]), _ => out.push(Op::Find(g, v, word, false)) }
            out.push(Op::NoFlags);
            end(c)
        }
        0xc8..=0xcf if plain && word > 16 => { let g = o2 & 7 | bb << 3; if g == RSP { return None } out.push(Op::Any(g, full(word))); end(c) }
        0x38 => {
            let o3 = c.byte()?;
            if o3 >= 0xf0 {
                if o3 > 0xf1 || rep == 0xf3 || rep != 0 && p66 > 0 { return None }
                let (g, m) = c.operands(r, x, bb)?;
                if rep == 0xf2 {
                    let w = if o3 == 0xf0 { 8 } else { word };
                    source(&c, m, w, rex, out)?;
                    if g == RSP { return None }
                    out.extend([Op::Needs(V2), Op::Any(g, 0xffff_ffff)]);
                    return end(c);
                }
                let Place::Mem(e) = m else { return None };
                if word == 16 { return None }
                out.push(Op::Needs(V3));
                if o3 == 0xf0 { if g == RSP { return None } out.extend([Op::Load(T, fix(e, c.at), word / 8, 0), Op::Any(g, full(word))]) } else { out.push(Op::Store(fix(e, c.at), word / 8, None)) }
                return end(c);
            }
            vector(c, 2, o3, p66, rep, Vex { legacy: true, r, x, b: bb, w: rex >> 3 & 1, v: 15, l: 0 }, out)
        }
        0x3a => { let o3 = c.byte()?; vector(c, 3, o3, p66, rep, Vex { legacy: true, r, x, b: bb, w: rex >> 3 & 1, v: 15, l: 0 }, out) }
        _ => vector(c, 1, o2, p66, rep, Vex { legacy: true, r, x, b: bb, w: rex >> 3 & 1, v: 15, l: 0 }, out),
    }
}
fn end(c: Code) -> Option<usize> { Some(c.at - c.start) }
/// A place counted from the end of the instruction becomes one counted from the start of the function.
fn fix(mut e: Lin, end: usize) -> Lin { if e.here { e.c = e.c.wrapping_add(end as i64) } e }
/// The registers ah, ch, dh, bh: their contents are not followed.
fn narrow(g: u8, w: u32, rex: u8, out: &mut Vec<Op>) -> (Reg, bool) {
    if w == 8 && rex == 0 && (4..8).contains(&g) { out.push(Op::Any(U, 255)); (U, true) } else { (g, false) }
}
/// The operand as a value. From memory it comes into the first place T.
fn source(c: &Code, m: Place, w: u32, rex: u8, out: &mut Vec<Op>) -> Option<Lin> {
    Some(match m {
        Place::Reg(k) if w == 8 && rex == 0 && (4..8).contains(&k) => { out.push(Op::Any(T, 255)); reg(T) }
        Place::Reg(k) => reg(k),
        Place::Mem(e) => { out.push(Op::Load(T, fix(e, c.at), w / 8, 0)); reg(T) }
    })
}
/// The lowest bits of g become those in T, the others stay.
fn keep(g: Reg, w: u32, out: &mut Vec<Op>) {
    if w >= 32 { out.push(Op::Set(g, reg(T), w)) } else { out.extend([Op::Split(U, reg(g), 64, w, Part::Align), Op::Set(g, Lin::two(U, 1, T, 1, 0), 64)]) }
}
/// Write a register. For 8 and 16 bits the value is in T already.
fn put(_: &Code, k: u8, v: Lin, w: u32, rex: u8, out: &mut Vec<Op>) -> Option<()> {
    if w < 32 {
        if w == 8 && rex == 0 && (4..8).contains(&k) { out.push(Op::Any(k & 3, ALL)); return Some(()) }
        if k == RSP { return None }
        keep(k, w, out);
    } else if k == RSP && w != 64 { return None } else { out.push(Op::Set(k, v, w)) }
    Some(())
}
fn write(c: &Code, m: Place, v: Lin, w: u32, rex: u8, out: &mut Vec<Op>) -> Option<()> {
    match m {
        Place::Mem(e) => { out.push(Op::Store(fix(e, c.at), w / 8, Some(v))); Some(()) }
        Place::Reg(k) => { if w < 32 { out.push(Op::Set(T, v, w)) } put(c, k, v, w, rex, out) }
    }
}
fn branch(k: u8, to: i64, out: &mut Vec<Op>) { out.push(Op::Jump(CONDS[k as usize], to)) }

#[allow(clippy::too_many_arguments)]
fn binary(c: Code, op: u8, m: Place, v: Lin, w: u32, lock: bool, rex: u8, out: &mut Vec<Op>) -> Option<usize> {
    if lock {
        let Place::Mem(e) = m else { return None };
        if op == 7 { return None }
        out.extend([Op::Atomic(fix(e, c.at), w / 8), Op::NoFlags]);
        return end(c);
    }
    let same = matches!(m, Place::Reg(k) if v == reg(k)) && (w > 8 || rex != 0 || v.t[0].0 < 4);
    // mov-like shortcuts first: they do not depend on what was there.
    if same && matches!(op, 5 | 6) {
        out.push(Op::Flags(Lin::number(0), Lin::number(0), w, true));
        write(&c, m, Lin::number(0), w, rex, out)?;
        return end(c);
    }
    // A number known at once is loaded into T and the other operand may be in U.
    let d = source(&c, m, w, rex, out)?;
    let zero = Lin::number(0);
    let bits = v.t.iter().all(|t| t.1 == 0).then_some(v.c as u64 & full(w));
    match op {
        7 => { out.push(Op::Flags(d, v, w, true)); return end(c) }
        5 => { out.push(Op::Flags(d, v, w, true)); write(&c, m, plus(d, -1, v), w, rex, out)? }
        0 => { let s = plus(d, 1, v); out.push(Op::Flags(s, zero, w, false)); write(&c, m, s, w, rex, out)? }
        2 | 3 => {
            let k = if op == 2 { 1 } else { -1 };
            if same && op == 3 { out.extend([Op::Pick(T, Cond::Below, Lin::number(1), Lin::number(0), 64), Op::NoFlags]); write(&c, m, Lin::two(T, -1, 0, 0, 0), w, rex, out)? }
            else { out.extend([Op::Set(U, plus(d, k, v), 64), Op::Pick(T, Cond::Below, Lin::number(1), Lin::number(0), 64), Op::Set(T, Lin::two(U, 1, T, k, 0), w), Op::NoFlags]); write(&c, m, reg(T), w, rex, out)? }
        }
        _ => {
            // and, or, xor
            match (op, bits) {
                (4, Some(b)) => masked(T, d, b, w, out),
                (4, None) if same => out.push(Op::Set(T, d, w)),
                (4, None) => out.push(Op::Bits(T, d, v, w, Join::And)),
                (1, Some(b)) if b == full(w) => out.push(Op::Set(T, Lin::number(-1), w)),
                (1, _) if v.t.iter().all(|t| t.1 == 0) || !same => out.push(Op::Bits(T, d, v, w, Join::Or)),
                (6, Some(b)) if b == full(w) => out.push(Op::Set(T, Lin { c: -1, t: [(d.t[0].0, -1), (0, 0)], here: false }, w)),
                (1, None) => out.push(Op::Set(T, d, w)),
                _ => out.push(Op::Bits(T, d, v, w, Join::Xor)),
            }
            out.push(Op::Flags(reg(T), zero, w, true));
            write(&c, m, reg(T), w, rex, out)?;
        }
    }
    end(c)
}
/// r := those bits of d that the mask b holds
pub(crate) fn masked(r: Reg, d: Lin, b: u64, w: u32, out: &mut Vec<Op>) {
    let a = b.trailing_zeros();
    let run = b != 0 && b != full(w) && b >> a & (b >> a).wrapping_add(1) == 0;
    if run && a == 0 { out.push(Op::Split(r, d, w, b.count_ones(), Part::Low)) }
    else if run && a + b.count_ones() == w { out.push(Op::Split(r, d, w, a, Part::Align)) }
    // Some bits in the middle: the lowest a + b bits without the lowest a.
    else if run { out.extend([Op::Split(U, d, w, a, Part::Low), Op::Split(T, d, w, a + b.count_ones(), Part::Low), Op::Set(r, Lin::two(T, 1, U, -1, 0), 64)]) }
    else { out.push(Op::Any(r, b)) }
}
fn shift(c: Code, op: u8, m: Place, k: Option<u32>, w: u32, rex: u8, out: &mut Vec<Op>) -> Option<usize> {
    if op == 6 || op == 2 || op == 3 { return None }
    let d = source(&c, m, w, rex, out)?;
    if k == Some(0) { if matches!(m, Place::Mem(_)) || w == 32 { write(&c, m, d, w, rex, out)? } out.push(Op::NoFlags); return end(c) }
    match (op, k) {
        (4, Some(k)) if k < 32.max(w) && k < 63 => { let v = Lin { c: 0, t: [(d.t[0].0, 1 << k), (0, 0)], here: false }; out.push(Op::Flags(v, Lin::number(0), w, false)); write(&c, m, v, w, rex, out)?; return end(c) }
        (5, Some(k)) if k < w => out.push(Op::Split(T, d, w, k, Part::Shift)),
        (7, Some(k)) if k < w => out.push(Op::Split(T, d, w, k, Part::Signed)),
        (5, None) => { out.extend([Op::Bits(T, d, d, w, Join::Under), Op::NoFlags]); write(&c, m, reg(T), w, rex, out)?; return end(c) }
        _ => { out.extend([Op::Any(T, full(w)), Op::NoFlags]); write(&c, m, reg(T), w, rex, out)?; return end(c) }
    }
    out.push(Op::Flags(reg(T), Lin::number(0), w, false));
    write(&c, m, reg(T), w, rex, out)?;
    end(c)
}

struct Vex { legacy: bool, r: u8, x: u8, b: u8, w: u8, v: u8, l: u8 }
fn vex(mut c: Code, o: u8, out: &mut Vec<Op>) -> Option<usize> {
    let a = c.byte()?;
    let (map, v, x, b, w) = if o == 0xc5 { (1, a, 0, 0, 0) } else { let v = c.byte()?; (a & 31, v, !a >> 6 & 1, !a >> 5 & 1, v >> 7) };
    let e = Vex { legacy: false, r: !a >> 7, x, b, w, v: !v >> 3 & 15, l: v >> 2 & 1 };
    let (p66, rep) = [(0, 0), (1, 0), (0, 0xf3), (0, 0xf2)][v as usize & 3];
    let o = c.byte()?;
    if !(1..=3).contains(&map) { return None }
    // Whole numbers in ordinary registers.
    if map == 2 && o >= 0xf2 || map == 3 && o == 0xf0 {
        if e.l != 0 { return None }
        let n = if w == 1 { 64 } else { 32 };
        let (g, m) = c.operands(e.r, e.x, e.b)?;
        if map == 3 { if rep != 0xf2 || e.v != 0 { return None } c.byte()?; }
        let s = source(&c, m, n, 0x40, out)?;
        let two = |k: bool| if k { Some(()) } else { None };
        out.push(Op::Needs(V3));
        let (g, op) = match (map, o, p66, rep) {
            (3, _, _, _) => (g, Op::Any(g, full(n))),
            (_, 0xf2, 0, 0) => (g, Op::Bits(g, s, s, n, Join::Under)),          // andn
            (_, 0xf3, 0, 0) => { two((1..4).contains(&(g & 7)) && g < 8)?; let _ = s; (e.v, if g == 2 { Op::Any(e.v, full(n)) } else { Op::Bits(e.v, s, if g == 1 { s.more(-1) } else { s }, n, if g == 1 { Join::And } else { Join::Under }) }) } // blsr, blsmsk, blsi
            (_, 0xf5, 0, 0) => (g, Op::Bits(g, s, s, n, Join::Under)),          // bzhi
            (_, 0xf5, 0, 0xf2 | 0xf3) => (g, Op::Any(g, full(n))),            // pdep, pext
            (_, 0xf6, 0, 0xf2) => { two(e.v != RSP)?; out.push(Op::Any(e.v, full(n))); (g, Op::Any(g, full(n))) } // mulx
            (_, 0xf7, 0, 0 | 0xf3) | (_, 0xf7, 1, 0) => (g, Op::Any(g, full(n))), // bextr, sarx, shlx
            (_, 0xf7, 0, 0xf2) => (g, Op::Bits(g, s, s, n, Join::Under)),       // shrx
            _ => return None,
        };
        two(g != RSP)?;
        out.push(op);
        if matches!((o, p66, rep), (0xf2 | 0xf3, _, _) | (0xf5 | 0xf7, 0, 0)) { out.push(Op::Flags(reg(g), Lin::number(0), n, false)) }
        return end(c);
    }
    if map == 1 && o == 0x77 { if p66 == 0 && rep == 0 && e.v == 0 { out.push(Op::Needs(V3)); return end(c) } return None }
    vector(c, map, o, p66, rep, e, out)
}
fn vector(mut c: Code, map: u8, o: u8, p66: i32, rep: u8, e: Vex, out: &mut Vec<Op>) -> Option<usize> {
    if p66 > 1 || p66 > 0 && rep != 0 { return None }
    let p = match rep { 0xf3 => 2, 0xf2 => 3, _ => p66 as u8 };
    let wide = if e.l == 1 { 32 } else { 16 };
    let n = if e.w == 1 { 64 } else { 32 };
    let none = e.legacy || e.v == 0;
    let v3 = |out: &mut Vec<Op>| if !e.legacy { out.push(Op::Needs(V3)) };
    // To and from ordinary registers.
    match (map, p, o) {
        (1, 1, 0x6e) | (1, 1, 0x7e) => {
            if !none || e.l != 0 { return None }
            let (_, m) = c.operands(e.r, e.x, e.b)?;
            v3(out);
            match (m, o) {
                (Place::Mem(a), _) => out.push(Op::Touch { at: fix(a, c.at), size: n / 8, write: o == 0x7e, align: 1 }),
                (Place::Reg(k), 0x7e) => { if k == RSP { return None } out.push(Op::Any(k, full(n))) }
                _ => {}
            }
            return end(c);
        }
        (1, 0 | 1, 0x50) | (1, 1, 0xd7) => {
            let (g, m) = c.operands(e.r, e.x, e.b)?;
            let Place::Reg(_) = m else { return None };
            if !none || g == RSP { return None }
            v3(out);
            let k = match (o, p) { (0x50, 0) => wide / 4, (0x50, _) => wide / 8, _ => wide };
            out.push(Op::Any(g, (1 << k) - 1));
            return end(c);
        }
        (1, 1, 0xc4) | (3, 1, 0x20 | 0x22) => {
            if e.l != 0 { return None }
            let (_, m) = c.operands(e.r, e.x, e.b)?;
            c.byte()?;
            v3(out);
            if map == 3 && e.legacy { out.push(Op::Needs(V2)) }
            let size = match o { 0xc4 => 2, 0x20 => 1, _ => n / 8 };
            if let Place::Mem(a) = m { out.push(Op::Touch { at: fix(a, c.at), size, write: false, align: 1 }) }
            return end(c);
        }
        (1, 1, 0xc5) | (3, 1, 0x14..=0x17) => {
            if e.l != 0 || !none { return None }
            let (g, m) = c.operands(e.r, e.x, e.b)?;
            c.byte()?;
            v3(out);
            if map == 3 && e.legacy { out.push(Op::Needs(V2)) }
            let size = match o { 0xc5 | 0x15 => 2, 0x14 => 1, 0x17 => 4, _ => n / 8 };
            match m {
                Place::Reg(k) => { let k = if o == 0xc5 { g } else { k }; if k == RSP { return None } out.push(Op::Any(k, full(size * 8))) }
                Place::Mem(_) if o == 0xc5 => return None,
                Place::Mem(a) => out.push(Op::Touch { at: fix(a, c.at), size, write: true, align: 1 }),
            }
            return end(c);
        }
        (1, 2 | 3, 0x2a) => {
            let (_, m) = c.operands(e.r, e.x, e.b)?;
            v3(out);
            if let Place::Mem(a) = m { out.push(Op::Touch { at: fix(a, c.at), size: n / 8, write: false, align: 1 }) }
            return end(c);
        }
        (1, 2 | 3, 0x2c | 0x2d) => {
            let (g, m) = c.operands(e.r, e.x, e.b)?;
            if !none || g == RSP { return None }
            v3(out);
            if let Place::Mem(a) = m { out.push(Op::Touch { at: fix(a, c.at), size: if p == 2 { 4 } else { 8 }, write: false, align: 1 }) }
            out.push(Op::Any(g, full(n)));
            return end(c);
        }
        (1, 1, 0x71..=0x73) => {
            let (g, m) = c.operands(0, e.x, e.b)?;
            let Place::Reg(_) = m else { return None };
            c.byte()?;
            // The third operand is the destination, any register.
            let ok = matches!((o, g), (0x71 | 0x72, 2 | 4 | 6) | (0x73, 2 | 3 | 6 | 7));
            v3(out);
            return if ok { end(c) } else { None };
        }
        _ => {}
    }
    for row in TABLE {
        if row.0 != map || row.1 != p || !(row.2..=row.3).contains(&o) { continue }
        let f = row.5;
        if f & W0 != 0 && e.w != 0 || f & W1 != 0 && e.w == 0 { continue }
        if e.legacy && f & VX != 0 || !e.legacy && f & LG != 0 { return None }
        if f & Y1 != 0 && e.l == 0 || f & X1 != 0 && e.l != 0 { return None }
        let (_, m) = c.operands(e.r, e.x, e.b)?;
        if f & I != 0 {
            let v = c.byte()?;
            // Bits the manuals reserve: in the operand that names a register, in the kind of comparison, in the way of rounding.
            let most = match (map, o) { (1, 0xc2) if e.legacy => 7, (1, 0xc2) => 31, (3, 0x08..=0x0b) => 15, _ => 255 };
            if f & OP != 0 && v & 15 != 0 || v > most { return None }
        }
        let mem = matches!(m, Place::Mem(_));
        if f & R != 0 && mem || f & M != 0 && !mem { return None }
        let third = f & N != 0 || f & S1 != 0 && !mem;
        if !e.legacy && !third && e.v != 0 { return None }
        if !e.legacy { out.push(Op::Needs(V3)) } else if f & L2 != 0 { out.push(Op::Needs(V2)) }
        if f & AE != 0 { out.push(Op::Needs(AES)) }
        if f & SH != 0 { out.push(Op::Needs(SHA)) }
        if let Place::Mem(a) = m {
            let size = match row.4 { V => wide, H => wide / 2, Q4 => wide / 4, Q8 => wide / 8, B => 1, W => 2, D => 4, Q => 8, X => 16, Dq => if e.l == 1 { 32 } else { 8 } };
            let align = if f & AL != 0 { size } else if e.legacy && size == 16 && f & UN == 0 { 16 } else { 1 };
            out.push(Op::Touch { at: fix(a, c.at), size, write: f & S != 0, align });
        }
        if f & F != 0 { out.push(Op::NoFlags) }
        return end(c);
    }
    None
}
