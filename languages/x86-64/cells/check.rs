//! EH02, an Emperor profile for x86-64. The rules are in `README.md`.
//!
//! Every instruction is judged alone. Then every jump is judged by where it
//! lands. There is no analysis of values and no policy.
//!
//! What acceptance means: the code reads and writes only the memory it was
//! given, stays inside itself, and stops after a number of steps its caller sets.
//! After n steps it has run at most (n + 1) * 32,016 bytes of instructions.
#![forbid(unsafe_code)]

/// Where the two exits lie, as offsets from the first byte of the code.
pub const STOP: i64 = -64;
pub const POWER: i64 = -48;

use std::io::{self, Read};
use std::process::ExitCode;

const RCX: u8 = 1;
const RBX: u8 = 3;
const RSP: u8 = 4;
const R14: u8 = 14;
const R15: u8 = 15;

/// The most bytes of code on a way without a count. A call belongs to the way, and what it calls has ways of its own.
/// So this is no limit for the time between two counts: when many calls return one after the other, each runs its rest.
pub const LONGEST: u16 = 32_000;

/// Registers a program may read. RSP and R15 are addresses, and R14 counts the steps left.
fn free(r: u8) -> bool {
    r != RSP && r != R14 && r != R15
}
/// Registers it may write. RCX and RBX take part in addresses, so they only ever hold 32 bits.
fn dst(r: u8, wide: bool) -> bool {
    free(r) && !(wide && (r == RCX || r == RBX))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plain,
    /// Counts steps and leaves when none are left. A loop has to pass one.
    Charge,
    /// `ret`, or `jmp`. What follows needs a jump to be reached.
    End,
}

/// Length and kind of the instruction at the start of `c`, or nothing if the profile does not have it.
/// A target is where the instruction may jump, relative to its end.
pub fn decode(c: &[u8]) -> Option<(usize, Kind, Option<(i64, bool)>)> {
    let imm = |i: usize| Some(i32::from_le_bytes([*c.get(i)?, *c.get(i + 1)?, *c.get(i + 2)?, *c.get(i + 3)?]));
    match *c {
        [0xc3, ..] => return Some((1, Kind::End, None)),
        [0xe9, ..] => return Some((5, Kind::End, Some((imm(1)? as i64, false)))),
        [0xe8, ..] => return Some((5, Kind::Plain, Some((imm(1)? as i64, true)))),
        [0x0f, 0x80..=0x8f, ..] => return Some((6, Kind::Plain, Some((imm(2)? as i64, false)))),
        // sub r14, n; jb STOP. The jump has to go to STOP, which `receive` checks.
        [0x49, 0x83, 0xee, 1..=127, 0x0f, 0x82, ..] => return Some((10, Kind::Charge, Some((imm(6)? as i64, false)))),
        // The same after mov eax, n, which tells the caller where it stopped.
        [0x40, 0xb8, _, _, _, _, 0x49, 0x83, 0xee, 1..=127, 0x0f, 0x82, ..] => return Some((16, Kind::Charge, Some((imm(12)? as i64, false)))),
        _ => {}
    }
    let (prefix, c0) = match *c {
        [p @ (0x66 | 0xf3), ..] => (p, 1),
        _ => (0, 0),
    };
    let &rex = c.get(c0).filter(|b| **b & 0xf0 == 0x40)?;
    let (wide, x) = (rex & 8 != 0, rex & 2 != 0);
    let &op = c.get(c0 + 1)?;
    let (two, op, at) = if op == 0x0f { (true, *c.get(c0 + 2)?, c0 + 3) } else { (false, op, c0 + 2) };
    let plain = |n: usize, ok: bool| if ok && c.len() >= n { Some((n, Kind::Plain, None)) } else { None };

    // Instructions without a second register byte.
    if prefix == 0 && !x {
        let low = (op & 7) | (rex & 1) << 3;
        match (two, op) {
            (false, 0x99) => return plain(at, rex == 0x48), // cqo
            (false, 0xb8..=0xbf) => return plain(at + if wide { 8 } else { 4 }, rex & 4 == 0 && dst(low, wide)),
            (true, 0xc8..=0xcf) => return plain(at, rex & 4 == 0 && dst(low, wide)),
            _ => {}
        }
    }
    let &m = c.get(at)?;
    let (g, r, b) = (m >> 3 & 7, (m >> 3 & 7) | (rex & 4) << 1, (m & 7) | (rex & 1) << 3);
    let digit = rex & 4 == 0; // the middle field is a number, not a register

    if m >> 6 == 3 && !x {
        let end = at + 1;
        return match (prefix, two, op) {
            (0, false, 0x01 | 0x09 | 0x21 | 0x29 | 0x31 | 0x89) => plain(end, free(r) && dst(b, wide)),
            (0, false, 0x39 | 0x85) => plain(end, free(r) && free(b)),
            (0, false, 0x81 | 0x83) => plain(end + if op == 0x81 { 4 } else { 1 }, digit && if g == 7 { free(b) } else { matches!(g, 0 | 1 | 4..=6) && dst(b, wide) }),
            (0, false, 0xc7) => plain(end + 4, digit && g == 0 && dst(b, wide)),
            (0, false, 0xc1) => plain(end + 1, digit && matches!(g, 1 | 4 | 5 | 7) && dst(b, wide)),
            (0, false, 0xd3) => plain(end, digit && matches!(g, 1 | 4 | 5 | 7) && dst(b, wide)),
            // not and neg change b. mul, div and idiv read it, and rax and rdx with it, and change those two.
            (0, false, 0xf7) => plain(end, digit && if matches!(g, 4 | 6 | 7) { free(b) } else { matches!(g, 2 | 3) && dst(b, wide) }),
            (0, true, 0x40..=0x4f | 0xaf | 0xb6 | 0xb7) => plain(end, dst(r, wide) && free(b)),
            (0, true, 0x90..=0x9f) => plain(end, digit && g == 0 && !wide && free(b)),
            (0xf3, true, 0xb8 | 0xbc) => plain(end, dst(r, wide) && free(b)),
            // Vector registers hold no addresses.
            (0x66, true, 0x74 | 0xef) => plain(end, !wide),
            (0x66, true, 0x6e) => plain(end, !wide && free(b)),
            (0x66, true, 0x70) => plain(end + 1, !wide),
            (0x66, true, 0xd7) => plain(end, !wide && dst(r, false)),
            _ => None,
        };
    }
    // Every address has the long form with an index byte, and a number of one or four bytes.
    let end = at + match m & 0xc7 { 0x44 => 3, 0x84 => 6, _ => return None };
    let &s = c.get(at + 1)?;
    if (prefix, two, op) == (0, false, 0x8d) {
        // lea computes and touches no memory.
        let (base, index) = ((s & 7) | (rex & 1) << 3, (s >> 3 & 7) | (rex & 2) << 2);
        return plain(end, dst(r, wide) && free(base) && (index == RSP || free(index)));
    }
    // Memory is always R15, plus RCX, RBX or nothing, plus a number from -128 to 2^31 - 1.
    if x || rex & 1 == 0 || !matches!(s, 0x0f | 0x1f | 0x27) || m >> 6 == 2 && imm(at + 2)? < 0 {
        return None;
    }
    match (prefix, two, op) {
        (0, false, 0x8b) => plain(end, dst(r, wide)),
        (0, false, 0x89) => plain(end, free(r)),
        (0, false, 0x88) | (0x66, false, 0x89) => plain(end, free(r) && !wide),
        // mov byte, n and cmp byte, n
        (0, false, 0xc6) => plain(end + 1, digit && g == 0 && !wide),
        (0, false, 0x80) => plain(end + 1, digit && g == 7 && !wide),
        (0, true, 0xb6 | 0xb7) => plain(end, dst(r, wide)),
        (0xf3, true, 0x6f | 0x7f) => plain(end, !wide),
        _ => None,
    }
}

/// Accept the code, or name an offset where a rule is broken. Instructions are looked at first, jumps and ways after that.
/// `marks` needs one element for each byte of code.
pub fn receive(code: &[u8], marks: &mut [u16]) -> Result<(), usize> {
    // For the start of an instruction the longest way by jumps forward to it, in bytes since steps were counted, and
    // START more, or COUNT more where they are counted. 0 where no instruction starts.
    const START: u16 = 1;
    const COUNT: u16 = START + LONGEST + 1;
    let marks = marks.get_mut(..code.len()).ok_or(0usize)?;
    marks.fill(0);
    let (mut at, mut last) = (0, Kind::Plain);
    while at < code.len() {
        let (n, kind, _) = decode(&code[at..]).ok_or(at)?;
        marks[at] = if kind == Kind::Charge { COUNT } else { START };
        last = kind;
        at += n;
    }
    if last != Kind::End {
        return Err(code.len());
    }
    let (mut at, mut way) = (0, 0u16);
    while at < code.len() {
        let (n, kind, target) = decode(&code[at..]).ok_or(at)?;
        way = way.max(marks[at] - if marks[at] < COUNT { START } else { COUNT });
        way += n as u16;
        if way > LONGEST {
            return Err(at);
        }
        if let Some((d, call)) = target {
            let to = (at + n) as i64 + d;
            let forward = to > at as i64;
            let mark = usize::try_from(to).ok().and_then(|t| marks.get_mut(t));
            let ok = match mark {
                None => to == STOP && !call || to == POWER && call,
                _ if kind == Kind::Charge => false,
                Some(m) if forward && !call && *m != 0 || *m >= COUNT => {
                    if forward && !call {
                        let base = if *m < COUNT { START } else { COUNT };
                        *m = (*m).max(base + way);
                    }
                    true
                }
                _ => false,
            };
            if !ok {
                return Err(at);
            }
        }
        if kind != Kind::Plain {
            way = 0;
        }
        at += n;
    }
    Ok(())
}

/// The largest program this command reads.
const MOST: u64 = 1 << 26;

fn main() -> ExitCode {
    let mut code = Vec::new();
    if std::env::args().len() != 1 || io::stdin().lock().take(MOST + 1).read_to_end(&mut code).is_err() || code.len() as u64 > MOST {
        eprintln!("usage: check < program.bin");
        return ExitCode::from(2);
    }
    let mut marks = vec![0; code.len()];
    match receive(&code, &mut marks) {
        Ok(()) => ExitCode::SUCCESS,
        Err(at) => {
            eprintln!("not accepted at offset {at}");
            ExitCode::from(1)
        }
    }
}
