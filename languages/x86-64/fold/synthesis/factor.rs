//! A bounded constructor for first-fault transducers. It has no runtime role.
//! Search failure and this optional factorization are separate outcomes.
use crate::{
    ir::{self, Arg, Op, X, Y, Z},
    policy::Policy,
    search::Found,
};

/// The valid-input sets must fit four aligned-with-base intervals of the
/// same power-of-two length. At low index seven we require a miss for every
/// byte. This index belongs exclusively to the absorbing state.
fn window(valid: &[u8; 256]) -> Option<Op> {
    let first = valid.iter().position(|&v| v != 0)?;
    let last = valid.iter().rposition(|&v| v != 0)?;
    for shift in 0..=6 {
        let size = 4 << shift;
        let start = (last + 1).saturating_sub(size);
        for base in start..=first.min(256 - size) {
            let part = &valid[base..base + size];
            let mut mask = 0;
            if part.chunks_exact(1 << shift).enumerate().all(|(i, b)| {
                mask |= u32::from(b[0]) << (8 * i);
                b.iter().all(|v| *v == b[0])
            }) {
                return Some(Op::Window {
                    base: base as u8,
                    shift,
                    mask,
                    miss: true,
                });
            }
        }
    }
    None
}

/// For each live column class, find a three-bit tag. The shared eight-entry
/// dictionary in Replace must agree on every collision of (state OR tag).
fn assign(
    p: &Policy,
    code: &[u8; 16],
    classes: &[usize],
    level: usize,
    mut tags: [u8; 256],
    dict: [Option<u8>; 8],
) -> Option<([u8; 256], u32)> {
    let Some(&x) = classes.get(level) else {
        let word = dict
            .iter()
            .enumerate()
            .fold(0, |w, (i, v)| w | (u32::from(v.unwrap_or(0)) << (4 * i)));
        let bank = std::array::from_fn(|b| tags[usize::from(p.class[b])]);
        return (ir::rows(&bank).len() <= 4).then_some((bank, word));
    };
    'candidate: for t in 0..8 {
        let mut next = dict;
        for (q, row) in p.cell.iter().enumerate() {
            let (d, fail) = row[x];
            if fail || code[q] == 255 {
                continue;
            }
            let k = usize::from(code[q] | t);
            let v = code[usize::from(d)];
            if next[k].is_some_and(|prior| prior != v) {
                continue 'candidate;
            }
            next[k] = Some(v);
        }
        tags[usize::from(p.class[x])] = t;
        if let Some(result) = assign(p, code, classes, level + 1, tags, next) {
            return Some(result);
        }
    }
    None
}

pub fn factor(p: &Policy) -> Option<Found> {
    tagged(p).or_else(|| four_columns(p))
}

/// Exact fallback. The 16 active cells each store two bits of successor
/// and one live bit. A single ER01 Window handles all 256 input bytes.
/// The whole problem is reduced to selecting one of two values per nibble.
pub(super) fn four_columns(p: &Policy) -> Option<Found> {
    if p.states != 5 {
        return None;
    }
    let mut mask = 0u32;
    let mut word = 0u32;
    for (q, row) in p.cell.iter().enumerate() {
        for (x, &(d, emit)) in row.iter().enumerate() {
            if (q == 4 || x >= 4) && d != 4 || emit != (q != 4 && d == 4) {
                return None;
            }
            if d == 4 {
                continue;
            }
            mask |= 1 << (8 * x + q);
            let index = q + 4 * (x & 1);
            let nibble = if x < 2 {
                d
            } else {
                ((d & 1) << 3) | ((d & 2) << 1)
            };
            word |= u32::from(nibble) << (4 * index);
        }
    }
    // This tag is periodic even OUTSIDE the window: q | tag can never
    // become 255 for a live state, including on input 63 or 255.
    let tags = Box::new(std::array::from_fn(|x| ((x & 3) << 2) as u8));
    let ops = vec![
        Op::Bank(tags, 1),
        Op::Window {
            base: 0,
            shift: 0,
            mask,
            miss: true,
        },
        Op::Logic(1, Y, Arg::Reg(Z)),
        Op::Neg(X),
        Op::Set(Y, Arg::Reg(X), 0, Z),
        Op::Emit(Z),
        // Select mask 3 or 12, then fold bit 3 into bit 0. Reversing
        // the high pair at construction time makes collisions agree.
        Op::Set(Y, Arg::Imm(7), 5, Z),
        Op::Neg(Z),
        Op::Logic(0, Z, Arg::Imm(15)),
        Op::Logic(2, Z, Arg::Imm(3)),
        Op::Replace(word),
        Op::Logic(0, Y, Arg::Reg(Z)),
        Op::Set(Y, Arg::Imm(7), 5, Z),
        Op::Logic(2, Y, Arg::Reg(Z)),
        Op::Replace(0x0032_3210),
        Op::Logic(1, Y, Arg::Reg(X)),
    ];
    let mut code = [0; 16];
    code[..5].copy_from_slice(&[0, 1, 2, 3, 255]);
    (ir::typed(&ops) && ir::body(&ops).len() == 179).then_some(Found { ops, code })
}

fn tagged(p: &Policy) -> Option<Found> {
    if !(2..=8).contains(&p.states) {
        return None;
    }
    let fault = (1..p.states).find(|&s| {
        p.cell.iter().enumerate().all(|(q, row)| {
            row.iter().all(|&(d, e)| {
                let hit = usize::from(d) == s;
                if q == s {
                    hit && !e
                } else {
                    e == hit
                }
            })
        })
    })?;
    let mut code = [0; 16];
    for (q, c) in code.iter_mut().take(p.states).enumerate() {
        *c = if q == fault {
            255
        } else {
            (q - usize::from(q > fault)) as u8
        };
    }
    let mut valid = [0; 256];
    let mut classes = vec![];
    let mut seen = [false; 256];
    for (b, v) in valid.iter_mut().enumerate() {
        for (q, row) in p.cell.iter().enumerate() {
            if q != fault && !row[b].1 {
                *v |= 1 << code[q]
            }
        }
        if *v != 0 && !std::mem::replace(&mut seen[usize::from(p.class[b])], true) {
            classes.push(b);
            if classes.len() > 4 {
                return None;
            }
        }
    }
    if let Some(f) = compact(p, &valid, fault) {
        return Some(f);
    }
    let miss = window(&valid)?;
    let (bank, word) = assign(p, &code, &classes, 0, [0; 256], [None; 8])?;
    let mut ops = Vec::new();
    if bank.iter().any(|v| *v != 0) {
        ops.push(Op::Bank(Box::new(bank), ir::rows(&bank).len()));
    }
    ops.push(miss);
    if ops.len() > 1 {
        ops.push(Op::Logic(1, Y, Arg::Reg(Z)));
    }
    // In the no-bank case, Z needs a first full-width definition.
    if ops.len() == 1 {
        ops.push(Op::Copy(Z, Y));
    }
    finish(code, ops, word, false)
}

// A cheaper alternative to Bank. Keep the byte in X until Window has
// read it. A tag may vary within one input class, so check every byte.
// The shift window has fixed occupancy but its mask depends on the encoding.
fn compact(p: &Policy, valid: &[u8; 256], z: usize) -> Option<Found> {
    let mut order = [0u8; 16];
    order[z] = 255;
    fn visit(
        p: &Policy,
        order: &mut [u8; 16],
        z: usize,
        q: usize,
        used: u8,
        base: u8,
        shift: u8,
    ) -> Option<Found> {
        if q == z {
            return visit(p, order, z, q + 1, used, base, shift);
        }
        if q < p.states {
            for j in 1..=6 {
                if used & (1 << j) == 0 {
                    order[q] = j;
                    if let Some(f) = visit(p, order, z, q + 1, used | (1 << j), base, shift) {
                        return Some(f);
                    }
                }
            }
            return None;
        }
        let mut mask = 0;
        for i in 0..4 {
            let x = usize::from(base) + (i << shift);
            for (a, row) in p.cell.iter().enumerate() {
                if a != z && !row[x].1 {
                    mask |= 1u32 << (8 * i + usize::from(order[a]));
                }
            }
        }
        for key in 0..8u8 {
            for negate in [false, true] {
                'combine: for op in [1, 2] {
                    let mut dict = [None; 8];
                    for (s, row) in p.cell.iter().enumerate() {
                        if s == z {
                            continue;
                        }
                        for (x, &(d, bad)) in row.iter().enumerate() {
                            if bad {
                                continue;
                            }
                            let mut tag = x as u8 ^ key;
                            if negate {
                                tag = tag.wrapping_neg();
                            }
                            tag &= 7;
                            let link = if op == 1 {
                                order[s] | tag
                            } else {
                                order[s] ^ tag
                            };
                            let slot = &mut dict[usize::from(link)];
                            let next = order[usize::from(d)];
                            if slot.is_some_and(|v| v != next) {
                                continue 'combine;
                            }
                            *slot = Some(next);
                        }
                    }
                    let word = dict
                        .iter()
                        .enumerate()
                        .fold(0, |w, (i, v)| w | (u32::from(v.unwrap_or(0)) << (4 * i)));
                    let mut ops = vec![Op::Copy(Z, X)];
                    if key != 0 {
                        ops.push(Op::Logic(2, Z, Arg::Imm(key)));
                    }
                    if negate {
                        ops.push(Op::Neg(Z));
                    }
                    ops.extend([
                        Op::Logic(0, Z, Arg::Imm(7)),
                        Op::Window {
                            base,
                            shift,
                            mask,
                            miss: true,
                        },
                        Op::Logic(op, Y, Arg::Reg(Z)),
                    ]);
                    return finish(*order, ops, word, op == 2);
                }
            }
        }
        None
    }
    let Op::Window { base, shift, .. } = window(valid)? else {
        return None;
    };
    visit(p, &mut order, z, 1, 1, base, shift)
}

fn finish(code: [u8; 16], mut ops: Vec<Op>, word: u32, xor: bool) -> Option<Found> {
    if xor {
        // XOR can change 255 to any value in 248..255, so equality
        // with the fault code is not enough. Test high bits instead.
        ops.extend([
            Op::Set(Y, Arg::Imm(7), 5, Z),
            Op::Logic(2, Z, Arg::Reg(X)),
            Op::Emit(Z),
            Op::Neg(X),
        ]);
    } else {
        // OR preserves 255. A live-to-fault edge is exactly the case
        // where the tagged state is strictly below the failure mask.
        ops.extend([Op::Neg(X), Op::Set(Y, Arg::Reg(X), 0, Z), Op::Emit(Z)]);
    }
    ops.extend([Op::Replace(word), Op::Logic(1, Y, Arg::Reg(X))]);
    (ir::typed(&ops) && ir::body(&ops).len() <= ir::MAX_BODY).then_some(Found { ops, code })
}
