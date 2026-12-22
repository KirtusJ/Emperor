//! Untrusted, deterministic ER01 proposals for one family of FT01 policies.
//! The receiver must select its policy independently and check the exact pair
//! of image and SF01 bytes. No proposal is installed or run here.

use emperor_fold::Abi;

/// Logical state 1 means the previous byte was `a`. Matching `b` emits
/// before updating this state, so `aaa` contains two occurrences of `aa`.
pub fn policy(a: u8, b: u8) -> Vec<u8> {
    let mut table = Vec::with_capacity(5 + 3 * (3 + 5));
    table.extend(*b"FT01\x01");
    for previous_a in [false, true] {
        let cell = |x| (u8::from(x == a), u8::from(previous_a && x == b));
        let mut run = cell(0);
        for x in 1..=u8::MAX {
            let next = cell(x);
            if next != run {
                table.extend([x - 1, run.0, run.1]);
                run = next;
            }
        }
        table.extend([u8::MAX, run.0, run.1]);
    }
    table
}

/// Return (ER01 image, SF01 witness). Only selectors 0 and 1 are defined.
/// They use different representatives of logical state 1. A continuation
/// across variants must go through the checked logical state.
pub fn proposal(abi: Abi, a: u8, b: u8, variant: u8) -> (Vec<u8>, Vec<u8>) {
    let (tag, entry): (u8, &[u8]) = match abi {
        Abi::SystemV => (1, &[0x49, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2]),
        Abi::Windows => (2, &[0x49, 0x89, 0xc9, 0x45, 0x0f, 0xb6, 0xd0]),
    };
    // Keep one line per ER01 rule.
    #[rustfmt::skip]
    let (active, body): (u8, &[u8]) = match variant {
        // Z takes the current match bit, then retains it only in state 1.
        0 => (1, &[
            0x45, 0x89, 0xc3, // initialize scratch before its partial write
            0x41, 0x80, 0xf8, b, 0x41, 0x0f, 0x94, 0xc3,
            0x45, 0x21, 0xd3,
            0x44, 0x01, 0xd8,
            0x41, 0x80, 0xf8, a, 0x41, 0x0f, 0x94, 0xc2,
        ]),
        // No scratch. Emit iff ((X ^ b) | (Y ^ 255)) == 0. X still
        // holds X ^ b, so compare to a ^ b and negate the bit.
        1 => (255, &[
            0x41, 0x80, 0xf0, b,
            0x41, 0x80, 0xf2, 0xff,
            0x45, 0x09, 0xc2,
            0x41, 0x80, 0xfa, 0, 0x41, 0x0f, 0x94, 0xc2,
            0x44, 0x01, 0xd0,
            0x41, 0x80, 0xf8, a ^ b, 0x41, 0x0f, 0x94, 0xc2,
            0x41, 0xf6, 0xda,
        ]),
        _ => panic!("expected proposal variant 0 or 1"),
    };

    let distance = 15 + body.len() as i32;
    let mut image = Vec::with_capacity(entry.len() + 33 + body.len());
    image.extend_from_slice(entry);
    image.extend([0x31, 0xc0, 0x85, 0xd2, 0x0f, 0x84]);
    image.extend(distance.to_le_bytes());
    image.extend([0x45, 0x0f, 0xb6, 0x01]);
    image.extend_from_slice(body);
    image.extend([0x49, 0xff, 0xc1, 0xff, 0xca, 0x0f, 0x85]);
    image.extend((-distance).to_le_bytes());
    image.extend([0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09, 0xd0, 0xc3]);
    (image, vec![b'S', b'F', b'0', b'1', tag, 1, 0, active])
}

#[cfg(test)]
mod tests {
    use super::*;
    use emperor_fold::register;
    use splendida::fold::{check_profile, Abi as Target, Error, Profile::Er01};

    const TARGETS: [(Abi, Target); 2] = [
        (Abi::Windows, Target::Windows),
        (Abi::SystemV, Target::SystemV),
    ];

    fn check_pair(a: u8, b: u8) {
        let table = policy(a, b);
        for (abi, target) in TARGETS {
            for (variant, active) in [(0, 1), (1, 255)] {
                let (image, map) = proposal(abi, a, b, variant);
                let typed = register::check(abi, &image).unwrap();
                let checked = check_profile(Er01, target, &image, &table, &map).unwrap();
                assert_eq!(checked.encode(0), Some(0));
                assert_eq!(checked.encode(1), Some(active));
                for seed in [0, active] {
                    for x in 0..=u8::MAX {
                        let expected = (if x == a { active } else { 0 }, seed == active && x == b);
                        assert_eq!(typed.step(seed, x), expected);
                    }
                }
            }
        }
    }

    #[test]
    fn boundary_pairs_and_overlaps() {
        let bytes = [0, 1, b'\n', b'\r', b'A', b'B', 127, 128, 254, 255];
        for a in bytes {
            for b in bytes {
                check_pair(a, b);
            }
            for (abi, _) in TARGETS {
                for variant in [0, 1] {
                    let (image, _) = proposal(abi, a, a, variant);
                    let typed = register::check(abi, &image).unwrap();
                    for len in 0..=4 {
                        let out = typed.model(&[a; 4][..len], 0).unwrap();
                        assert_eq!(out.count, len.saturating_sub(1) as u32);
                    }
                }
            }
        }
    }

    #[test]
    fn raw_carry_can_appear_to_work_in_one_direction() {
        let (a, b) = (b'\r', b'\n');
        let table = policy(a, b);
        for (abi, target) in TARGETS {
            for variant in [0, 1] {
                let (first, first_map) = proposal(abi, a, b, variant);
                let (second, second_map) = proposal(abi, a, b, variant ^ 1);
                let from = check_profile(Er01, target, &first, &table, &first_map).unwrap();
                let to = check_profile(Er01, target, &second, &table, &second_map).unwrap();
                let raw = register::check(abi, &first).unwrap().step(0, a).0;
                let next = register::check(abi, &second).unwrap();
                let seed = to.encode(from.decode(raw).unwrap()).unwrap();
                assert_eq!(next.step(seed, b), (0, true));
                // Neither target accepts the other map's active byte.
                // Only variant 0 happens to retain the low bit of 255.
                assert_eq!(to.decode(raw), None);
                assert_eq!(next.step(raw, b), (0, variant == 1));
            }
        }
    }

    #[test]
    fn well_typed_wrong_event_and_mismatched_map_are_rejected() {
        let (a, b) = (b'\r', b'\n');
        let table = policy(a, b);
        for (abi, target) in TARGETS {
            for variant in [0, 1] {
                let (wrong, map) = proposal(abi, a, b ^ 1, variant);
                register::check(abi, &wrong).unwrap();
                let err = check_profile(Er01, target, &wrong, &table, &map).unwrap_err();
                assert!(
                    matches!(err, Error::Step { state: 1, byte, expected, actual }
                    if byte == b && expected.next == actual.next && expected.event && !actual.event)
                );

                let (other, _) = proposal(abi, a, b, variant ^ 1);
                assert!(matches!(
                    check_profile(Er01, target, &other, &table, &map),
                    Err(Error::Step { .. })
                ));
            }
        }
    }

    #[test]
    #[ignore = "full byte-pair sweep, run in an optimized test build"]
    fn all_pairs() {
        for a in 0..=u8::MAX {
            for b in 0..=u8::MAX {
                check_pair(a, b);
            }
        }
    }
}
