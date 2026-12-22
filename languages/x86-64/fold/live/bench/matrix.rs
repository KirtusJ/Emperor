//! Bounded local first-fault proposals. The receiver still checks the
//! exact ER01 and SF01 bytes against its own canonical FT01 policy.

use emperor_fold::Abi;

// Share the byte encoder with synthesis without its search or file driver.
#[allow(dead_code)]
#[path = "../../synthesis/ir.rs"]
mod ir;

const FAULT: u8 = 4;

fn validate(t: &[u8; 16]) {
    assert!(t.iter().all(|&d| d <= FAULT), "expected destinations 0..=4");
}

/// For q,x < 4, t[4*q+x] gives the next logical state. All other edges
/// lead to 4. Only entering 4 from a live state emits. Cells must be 0..=4.
pub fn policy(t: &[u8; 16]) -> Vec<u8> {
    validate(t);
    let mut out = Vec::with_capacity(5 + 3 * (4 * 5 + 1));
    out.extend(*b"FT01\x04");
    for row in t.as_chunks::<4>().0 {
        for (x, &d) in row.iter().enumerate() {
            // A trailing run of faults continues through byte 255.
            if d != row.get(x + 1).copied().unwrap_or(FAULT) {
                out.extend([x as u8, d, u8::from(d == FAULT)]);
            }
        }
        out.extend([255, FAULT, 1]);
    }
    out.extend([255, FAULT, 0]);
    out
}

/// Construct (ER01 image, SF01 map) using the general four-column layout
/// from synthesis/factor.rs. Variant 1 cycles the nonzero live states and
/// exchanges the low and high column pairs, including for constant matrices.
/// The caller must supply cells in 0..=4 and a selector in 0..=1.
pub fn proposal(abi: Abi, t: &[u8; 16], variant: u8) -> (Vec<u8>, Vec<u8>) {
    use ir::{Arg, Op, X, Y, Z};
    validate(t);
    let (map, flip) = match variant {
        0 => ([0u8, 1, 2, 3, 255], 0),
        1 => ([0u8, 2, 3, 1, 255], 2),
        _ => panic!("expected matrix variant 0 or 1"),
    };

    let mut mask = 0u32;
    let mut word = 0u32;
    for (i, &d) in t.iter().enumerate() {
        if d == FAULT {
            continue;
        }
        let q = usize::from(map[i / 4]);
        let x = i % 4;
        // The window sees the original byte. Only the dictionary receives
        // the permuted tag. Each nibble holds two independent successors.
        mask |= 1 << (8 * x + q);
        let column = x ^ flip;
        let next = map[usize::from(d)];
        let bits = if column < 2 {
            next
        } else {
            ((next & 1) << 3) | ((next & 2) << 1)
        };
        word |= u32::from(bits) << (4 * (q + 4 * (column & 1)));
    }

    // Even outside the window, a tagged live state is at most 15. The old
    // sink stays 255. Only a live state can be below the miss mask.
    let tags = Box::new(std::array::from_fn(|x| (((x & 3) ^ flip) << 2) as u8));
    let ops = [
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
        // Select half of the nibble and undo the upper pair's bit reversal.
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
    let tag = match abi {
        Abi::SystemV => 1,
        Abi::Windows => 2,
    };
    let mut witness = Vec::with_capacity(11);
    witness.extend(*b"SF01");
    witness.extend([tag, FAULT]);
    witness.extend(map);
    (ir::image(&ops, abi == Abi::Windows), witness)
}

#[cfg(test)]
mod tests {
    use super::*;
    use emperor_fold::register;
    use splendida::fold::{
        check_profile, first_fault::FirstFault, Abi as Target, Error, Profile::Er01,
    };

    const TARGETS: [(Abi, Target, usize); 2] = [
        (Abi::SystemV, Target::SystemV, 221),
        (Abi::Windows, Target::Windows, 219),
    ];
    const INTERLOCK: [u8; 16] = [0, 1, 2, 4, 1, 4, 3, 0, 2, 3, 4, 0, 3, 4, 4, 0];

    fn check_matrix(t: &[u8; 16]) {
        let table = policy(t);
        let law = FirstFault::check(&table, 4).unwrap();
        for (abi, target, len) in TARGETS {
            let variants = [proposal(abi, t, 0), proposal(abi, t, 1)];
            assert_ne!(variants[0].0, variants[1].0);
            assert_ne!(variants[0].1, variants[1].1);
            for (image, witness) in &variants {
                assert_eq!(image.len(), len);
                let model = register::check(abi, image).unwrap();
                let checked = check_profile(Er01, target, image, &table, witness).unwrap();
                assert_eq!(law.representative(&checked), Ok(255));
                for q in 0..=4u8 {
                    let seed = checked.encode(q).unwrap();
                    for x in 0..=u8::MAX {
                        let d = if q < 4 && x < 4 {
                            t[usize::from(4 * q + x)]
                        } else {
                            4
                        };
                        let (raw, event) = model.step(seed, x);
                        assert_eq!((checked.decode(raw), event), (Some(d), q != 4 && d == 4));
                    }
                    let out = model.model(&[4, 0, 63, 255], seed).unwrap();
                    assert_eq!((out.state, out.count), (255, u32::from(q != 4)));
                }
            }
        }
    }

    #[test]
    fn constants_interlock_and_the_two_columns_challenges() {
        for d in 0..=4 {
            check_matrix(&[d; 16]);
        }
        check_matrix(&INTERLOCK);
        check_matrix(&[2, 0, 3, 1, 4, 2, 1, 3, 0, 4, 2, 3, 1, 3, 0, 4]);
        check_matrix(&[1, 2, 0, 4, 2, 3, 4, 0, 3, 0, 1, 2, 4, 1, 2, 0]);
    }

    #[test]
    fn each_packed_pair_takes_every_combination() {
        for q in 0..4 {
            for x in 0..2 {
                for lo in 0..=4 {
                    for hi in 0..=4 {
                        let mut t = std::array::from_fn(|i| ((i + 3 * q + x) % 5) as u8);
                        t[4 * q + x] = lo;
                        t[4 * q + x + 2] = hi;
                        check_matrix(&t);
                    }
                }
            }
        }
    }

    #[test]
    fn a_valid_raw_byte_can_mean_a_different_logical_state() {
        let table = policy(&INTERLOCK);
        for (abi, target, _) in TARGETS {
            for variant in [0, 1] {
                let (a, ma) = proposal(abi, &INTERLOCK, variant);
                let (b, mb) = proposal(abi, &INTERLOCK, variant ^ 1);
                let from = check_profile(Er01, target, &a, &table, &ma).unwrap();
                let to = check_profile(Er01, target, &b, &table, &mb).unwrap();
                let (raw, event) = register::check(abi, &a).unwrap().step(0, 1);
                assert_eq!((from.decode(raw), event), (Some(1), false));
                assert!(matches!(to.decode(raw), Some(2 | 3)));
                let next = register::check(abi, &b).unwrap();
                let seed = to.encode(from.decode(raw).unwrap()).unwrap();
                assert_eq!(next.step(seed, 2), (to.encode(3).unwrap(), false));
                assert_eq!(next.step(raw, 2), (255, true));
            }
        }
    }

    #[test]
    fn a_changed_unreachable_cell_is_still_rejected() {
        let table = policy(&[0; 16]);
        let mut changed = [0; 16];
        changed[15] = 4;
        for (abi, target, _) in TARGETS {
            for variant in [0, 1] {
                let (image, map) = proposal(abi, &changed, variant);
                register::check(abi, &image).unwrap();
                assert!(matches!(
                    check_profile(Er01, target, &image, &table, &map),
                    Err(Error::Step {
                        state: 3,
                        byte: 3,
                        ..
                    })
                ));
            }
        }
    }

    #[test]
    #[should_panic(expected = "expected destinations")]
    fn invalid_cells_are_not_truncated() {
        let _ = proposal(Abi::Windows, &[255; 16], 0);
    }
}
