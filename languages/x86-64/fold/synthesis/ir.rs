//! Program representation, byte encoding and processor cost estimate.
//! Everything here is untrusted. The receivers decide what a result means.

pub const X: usize = 0;
pub const Y: usize = 1;
pub const Z: usize = 2;
/// Low register-field bits of R8, R10 and R11.
const CODE: [u8; 3] = [0, 2, 3];
pub const MAX_BODY: usize = 192;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arg {
    Reg(usize),
    Imm(u8),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Op {
    Copy(usize, usize),
    Neg(usize),
    /// 0 AND, 1 OR, 2 XOR
    Logic(u8, usize, Arg),
    /// Condition 0..=5 in the order < >= == != <= >
    Set(usize, Arg, u8, usize),
    Emit(usize),
    /// Nibble for every value of the unmodified input byte, and its row count.
    Bank(Box<[u8; 256]>, usize),
    Window {
        base: u8,
        shift: u8,
        mask: u32,
        miss: bool,
    },
    Replace(u32),
}

/// Cuts and words with the fewest rows. A row stays usable while no two
/// inputs in it need different values at the same low nibble. Any part of a
/// usable interval is usable, so extending each row as far as possible is optimal.
pub fn rows(f: &[u8; 256]) -> Vec<(u8, u64)> {
    let mut out = vec![];
    let mut at = f.iter().position(|&v| v != 0).unwrap_or(0);
    while at < 256 {
        let (first, mut word, mut used) = (at, 0u64, 0u16);
        while at < 256 {
            let j = at % 16;
            if used >> j & 1 == 1 {
                if (word >> (4 * j) & 15) as u8 != f[at] {
                    break;
                }
            } else {
                used |= 1 << j;
                word |= u64::from(f[at]) << (4 * j);
            }
            at += 1;
        }
        out.push((first as u8, word));
    }
    out
}

impl Op {
    pub fn size(&self) -> usize {
        match self {
            Op::Copy(..) | Op::Neg(_) | Op::Emit(_) | Op::Logic(_, _, Arg::Reg(_)) => 3,
            Op::Logic(_, _, Arg::Imm(_)) => 4,
            Op::Set(_, Arg::Reg(_), ..) => 7,
            Op::Set(_, Arg::Imm(_), ..) => 8,
            Op::Bank(_, n) => 19 + 18 * n,
            Op::Window { .. } => 52,
            Op::Replace(_) => 19,
        }
    }
    fn write(&self, o: &mut Vec<u8>) {
        let m = |x: usize, reg: u8| 0xc0 + 8 * reg + CODE[x];
        match self {
            Op::Copy(x, y) => o.extend([0x45, 0x89, m(*x, CODE[*y])]),
            Op::Neg(x) => o.extend([0x41, 0xf6, m(*x, 3)]),
            Op::Logic(k, x, Arg::Reg(y)) => {
                o.extend([0x45, [0x21, 0x09, 0x31][*k as usize], m(*x, CODE[*y])])
            }
            Op::Logic(k, x, Arg::Imm(v)) => {
                o.extend([0x41, 0x80, m(*x, [4, 1, 6][*k as usize]), *v])
            }
            Op::Set(x, a, cc, z) => {
                match a {
                    Arg::Reg(y) => o.extend([0x45, 0x39, m(*x, CODE[*y])]),
                    Arg::Imm(v) => o.extend([0x41, 0x80, m(*x, 7), *v]),
                }
                o.extend([0x41, 0x0f, 0x92 + cc, m(*z, 0)]);
            }
            Op::Emit(y) => o.extend([0x44, 0x01, 0xc0 + 8 * CODE[*y]]),
            Op::Bank(f, _) => {
                o.extend([0x41, 0xbb, 0, 0, 0, 0]);
                for (cut, word) in rows(f) {
                    o.extend([0x41, 0x80, 0xf8, cut, 0x48, 0xb9]);
                    o.extend(word.to_le_bytes());
                    o.extend([0x4c, 0x0f, 0x43, 0xd9]);
                }
                o.extend([
                    0x44, 0x89, 0xc1, 0xc1, 0xe1, 2, 0x49, 0xd3, 0xeb, 0x41, 0x83, 0xe3, 15,
                ]);
            }
            Op::Window {
                base,
                shift,
                mask,
                miss,
            } => {
                o.extend([0x44, 0x89, 0xc1, 0x81, 0xe9, *base, 0, 0, 0, 0x81, 0xf9]);
                o.extend((4u32 << shift).to_le_bytes());
                o.extend([0x45, 0x19, 0xc0, 0x41, 0x81, 0xe0]);
                o.extend(mask.to_le_bytes());
                o.extend([
                    0xc1, 0xe9, *shift, 0xc1, 0xe1, 3, 0x41, 0xd3, 0xe8, 0x44, 0x89, 0xd1,
                ]);
                o.extend([
                    0x83,
                    0xe1,
                    7,
                    0x41,
                    0x0f,
                    0xa3,
                    0xc8,
                    0x41,
                    0x0f,
                    0x92 + u8::from(*miss),
                ]);
                o.extend([0xc0, 0x45, 0x0f, 0xb6, 0xc0]);
            }
            Op::Replace(w) => {
                o.extend([0x44, 0x89, 0xd1, 0xc1, 0xe1, 2, 0x41, 0xba]);
                o.extend(w.to_le_bytes());
                o.extend([0x41, 0xd3, 0xea, 0x41, 0x83, 0xe2, 15]);
            }
        }
    }
    fn read(c: &[u8]) -> Option<(Op, usize)> {
        let lane = |v: u8| CODE.iter().position(|&k| k == v & 7);
        Some(match c {
            [0x41, 0xbb, _, _, _, _, rest @ ..] => {
                let mut table = Box::new([0u8; 256]);
                let mut n = 0;
                while rest[18 * n] == 0x41 && rest[18 * n + 1] == 0x80 {
                    let row = &rest[18 * n..];
                    let word = u64::from_le_bytes(row[6..14].try_into().ok()?);
                    for x in usize::from(row[3])..256 {
                        table[x] = (word >> (4 * (x % 16)) & 15) as u8;
                    }
                    n += 1;
                }
                let least = rows(&table).len();
                (Op::Bank(table, least), 19 + 18 * n)
            }
            [0x44, 0x89, 0xc1, 0x81, 0xe9, base, ..] => {
                let mask = u32::from_le_bytes(c[21..25].try_into().ok()?);
                (
                    Op::Window {
                        base: *base,
                        shift: c[27],
                        mask,
                        miss: c[46] == 0x93,
                    },
                    52,
                )
            }
            [0x44, 0x89, 0xd1, _, _, _, _, _, a, b, x, d, ..] => {
                (Op::Replace(u32::from_le_bytes([*a, *b, *x, *d])), 19)
            }
            [0x44, 0x01, m, ..] => (Op::Emit(lane(m >> 3)?), 3),
            [0x41, 0xf6, m, ..] => (Op::Neg(lane(*m)?), 3),
            [0x45, 0x89, m, ..] => (Op::Copy(lane(*m)?, lane(m >> 3)?), 3),
            [0x45, 0x39, m, _, _, cc, z, ..] => (
                Op::Set(lane(*m)?, Arg::Reg(lane(m >> 3)?), cc - 0x92, lane(*z)?),
                7,
            ),
            [0x45, k, m, ..] => {
                let k = [0x21, 0x09, 0x31].iter().position(|v| v == k)? as u8;
                (Op::Logic(k, lane(*m)?, Arg::Reg(lane(m >> 3)?)), 3)
            }
            [0x41, 0x80, m, v, rest @ ..] if m >> 3 & 7 == 7 => (
                Op::Set(lane(*m)?, Arg::Imm(*v), rest[2] - 0x92, lane(rest[3])?),
                8,
            ),
            [0x41, 0x80, m, v, ..] => {
                let k = [4, 1, 6].iter().position(|k| *k == m >> 3 & 7)? as u8;
                (Op::Logic(k, lane(*m)?, Arg::Imm(*v)), 4)
            }
            _ => return None,
        })
    }
}

pub fn body(p: &[Op]) -> Vec<u8> {
    let mut o = vec![];
    p.iter().for_each(|op| op.write(&mut o));
    o
}

/// The complete ER01 image.
pub fn image(p: &[Op], windows: bool) -> Vec<u8> {
    let b = body(p);
    let d = 15 + b.len() as i32;
    let mut o: Vec<u8> = if windows {
        vec![0x49, 0x89, 0xc9, 0x45, 0x0f, 0xb6, 0xd0]
    } else {
        vec![0x49, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2]
    };
    o.extend([0x31, 0xc0, 0x85, 0xd2, 0x0f, 0x84]);
    o.extend(d.to_le_bytes());
    o.extend([0x45, 0x0f, 0xb6, 0x01]);
    o.extend(b);
    o.extend([0x49, 0xff, 0xc1, 0xff, 0xca, 0x0f, 0x85]);
    o.extend((-d).to_le_bytes());
    o.extend([0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09, 0xd0, 0xc3]);
    o
}

/// Rules of an existing System V image, EF01 or ER01, already accepted by a receiver.
pub fn parse(image: &[u8], er: bool) -> Option<Vec<Op>> {
    let mut b = if er {
        image.get(23..image.len() - 19)?
    } else {
        image.get(24..image.len() - 16)?
    };
    let mut out = vec![];
    while !b.is_empty() {
        let (op, n) = Op::read(b)?;
        out.push(op);
        b = &b[n..];
    }
    Some(out)
}

/// The two obligations a receiver imposes on lanes: a value before each read,
/// and exactly one emission of a proven bit. X must still be the input byte
/// at a bank or window. The last rule belongs to this search, not to ER01.
pub fn typed(p: &[Op]) -> bool {
    let mut bit = [Some(false), Some(false), None];
    let (mut fresh, mut emitted) = (true, false);
    for op in p {
        let arg = |a: Arg| match a {
            Arg::Reg(y) => bit[y],
            Arg::Imm(k) => Some(k <= 1),
        };
        let (to, ty) = match *op {
            Op::Copy(x, y) => (x, bit[y]),
            Op::Neg(x) => (x, bit[x].map(|_| false)),
            Op::Logic(k, x, a) => {
                let (Some(l), Some(r)) = (bit[x], arg(a)) else {
                    return false;
                };
                (
                    x,
                    Some([l || r, l && r, l && r || a == Arg::Reg(x)][k as usize]),
                )
            }
            Op::Set(x, a, _, z) => {
                if bit[x].is_none() || arg(a).is_none() || bit[z].is_none() {
                    return false;
                }
                (z, Some(true))
            }
            Op::Emit(y) => {
                if emitted || bit[y] != Some(true) {
                    return false;
                }
                emitted = true;
                continue;
            }
            Op::Bank(ref f, n) => {
                if !fresh || n > 8 || f.iter().all(|&v| v == 0) {
                    return false;
                }
                (Z, Some(false))
            }
            Op::Window { .. } => {
                if !fresh {
                    return false;
                }
                (X, Some(true))
            }
            Op::Replace(_) => (Y, Some(false)),
        };
        if ty.is_none() {
            return false;
        }
        bit[to] = ty;
        fresh &= to != X;
    }
    emitted
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    /// Cycles on the path from one state to the next.
    pub chain: i32,
    pub uops: i32,
    pub bytes: i32,
}

/// Longest state-to-state path. A low-byte write keeps the old upper bytes,
/// so SETcc and byte arithmetic depend on the previous destination.
pub fn cost(p: &[Op]) -> Cost {
    const NEVER: i32 = -1000;
    let mut t = [NEVER, 0, NEVER];
    let mut c = Cost {
        chain: 0,
        uops: 4,
        bytes: 0,
    };
    for op in p {
        c.bytes += op.size() as i32;
        let arg = |a: Arg| if let Arg::Reg(y) = a { t[y] } else { NEVER };
        let (to, time, uops) = match *op {
            Op::Copy(x, y) => (x, t[y] + 1, 1),
            Op::Neg(x) => (x, t[x] + 1, 1),
            Op::Logic(2, x, Arg::Reg(y)) if x == y => (x, NEVER, 1),
            Op::Logic(_, x, a) => (x, t[x].max(arg(a)) + 1, 1),
            Op::Set(x, a, cc, z) => {
                // SETBE and SETA read two flag groups.
                let n = 1 + i32::from(cc >= 4);
                (z, (t[x].max(arg(a)) + 1).max(t[z]) + n, 1 + n)
            }
            Op::Emit(_) => {
                c.uops += 1;
                continue;
            }
            Op::Bank(_, n) => (Z, NEVER, 6 + 3 * n as i32),
            Op::Window { .. } => (X, t[Y] + 5, 15),
            Op::Replace(_) => (Y, t[Y] + 5, 6),
        };
        t[to] = time.max(NEVER);
        c.uops += uops;
    }
    c.chain = t[Y].max(0);
    c
}
