//! These tests never transfer control into the input slice.
use emperor_fold::{check, Abi, Lane, Outcome, Reason, Type, MAX_IMAGE};

const P: &[u8] = include_bytes!("../examples/pair-windows.bin");
const CASES: [(Abi, &[u8], u8); 4] = [
    (Abi::Windows, P, 1),
    (
        Abi::Windows,
        include_bytes!("../examples/mask-windows.bin"),
        255,
    ),
    (Abi::SystemV, include_bytes!("../examples/pair-sysv.bin"), 1),
    (
        Abi::SystemV,
        include_bytes!("../examples/mask-sysv.bin"),
        255,
    ),
];

fn wrap(body: &[u8]) -> Vec<u8> {
    assert!(body.len() <= 114);
    let delta = 13 + body.len() as u8;
    let mut result = [&P[..19], body, &P[44..]].concat();
    result[13] = delta;
    let pos = result.len() - 9;
    result[pos] = delta.wrapping_neg();
    result
}

fn rejects(body: &[u8], reason: Reason) {
    assert_eq!(check(Abi::Windows, &wrap(body)).unwrap_err().reason, reason);
}

#[test]
fn reference_across_all_seed_and_input_bytes() {
    for (abi, bytes, one) in CASES {
        let t = check(abi, bytes).unwrap();
        assert_eq!(t.image(), bytes);
        assert_eq!(t.abi(), abi);
        for state in 0..=255u8 {
            assert_eq!(
                t.model(b"", state).unwrap().packed(),
                u64::from(state) << 32
            );
            for x in 0..=255u8 {
                // Both concrete functions take their pending flag from bit 0.
                // Only 0 and the chosen encoding of 1 are contract states.
                assert_eq!(
                    t.step(state, x),
                    (if x == 13 { one } else { 0 }, state & 1 == 1 && x == 10)
                );
            }
        }
        for input in [
            b"\r\n\r\n\0\xff\r".as_slice(),
            b"\r\r\n",
            b"\r",
            b"\n",
            b"",
            b"\x1a\r\0\n",
        ] {
            let all = t.model(input, 0).unwrap();
            assert_eq!(
                all.count as usize,
                input.windows(2).filter(|w| *w == b"\r\n").count()
            );
            assert_eq!(all.state, if input.last() == Some(&13) { one } else { 0 });
            for cut in 0..=input.len() {
                let first = t.model(&input[..cut], 0).unwrap();
                let second = t.model(&input[cut..], first.state).unwrap();
                assert_eq!(
                    all,
                    Outcome {
                        state: second.state,
                        count: first.count + second.count
                    }
                );
            }
        }
        assert!(t.facts().last().unwrap().emitted);
    }
}

#[test]
fn loss_of_history_is_well_typed() {
    for (abi, b) in [
        (
            Abi::Windows,
            include_bytes!("../examples/lost-carry-windows.bin").as_slice(),
        ),
        (
            Abi::SystemV,
            include_bytes!("../examples/lost-carry-sysv.bin").as_slice(),
        ),
    ] {
        let t = check(abi, b).unwrap();
        let mut different = vec![];
        for s in 0..=1 {
            for x in 0..=255 {
                let (next, bit) = t.step(s, x);
                assert_eq!(bit, s == 1 && x == 10);
                if next != u8::from(x == 13) {
                    different.push((s, x))
                }
            }
        }
        assert_eq!(different, [(1, 13)]);
        assert_eq!(t.model(b"\r\r\n", 0).unwrap().count, 0);
    }
}

#[test]
fn no_inferred_abi_and_no_unused_bytes() {
    for (abi, b, _) in CASES {
        let other = if abi == Abi::SystemV {
            Abi::Windows
        } else {
            Abi::SystemV
        };
        assert!(check(other, b).is_err());
        for k in 0..b.len() {
            assert!(check(abi, &b[..k]).is_err());
        }
        for v in 0..=255u8 {
            assert!(check(abi, &[b, &[v]].concat()).is_err());
            assert!(check(abi, &[&[v], b].concat()).is_err());
        }
        let start = check(abi, b).unwrap().facts()[0].offset as usize;
        for i in (0..start).chain(b.len() - 16..b.len()) {
            for v in 0..=255u8 {
                if v == b[i] {
                    continue;
                }
                let mut changed = b.to_vec();
                changed[i] = v;
                assert!(check(abi, &changed).is_err(), "{abi:?} {i} {v}");
            }
        }
    }
    assert!(check(Abi::Windows, &[0; MAX_IMAGE + 1]).is_err());
}

#[test]
fn corrupt_type_and_control_obligations() {
    let emit = [0x44, 1, 0xc0];
    let bit = [0x45, 0x31, 0xc0]; // zero by self xor of a defined byte
    let keep = [0x45, 0x89, 0xc0];
    let dead = Reason::Uninitialized(Lane::Scratch);
    for pre in [
        [0x45, 0x31, 0xdb],
        [0x45, 0x89, 0xd8],
        [0x45, 0x21, 0xc3],
        [0x41, 0xf6, 0xdb],
    ] {
        rejects(&[pre, emit].concat(), dead);
    }
    rejects(&[keep, emit].concat(), Reason::ExpectedBit(Lane::Input));
    rejects(
        &[bit, [0x41, 0xf6, 0xd8], emit].concat(),
        Reason::ExpectedBit(Lane::Input),
    );
    rejects(&[bit, emit, emit].concat(), Reason::SecondEmission);
    rejects(&[bit, keep].concat(), Reason::MissingEmission);
    rejects(
        &[0x41, 0x80, 0xf8, 0, 0x41, 0x0f, 0x94, 0xc3, 0x44, 1, 0xd8],
        dead,
    );
    rejects(&[0x41, 0x80, 0xf8, 0, 0x41, 0x0f, 0x94], Reason::Condition);
    rejects(
        &[0x41, 0x80, 0xf8, 0, 0x41, 0x0f, 0x9c, 0xc0, 0x44, 1, 0xc0],
        Reason::Condition,
    );
    rejects(
        &[0x41, 0x0f, 0x94, 0xc0, 0x44, 1, 0xc0],
        Reason::Instruction,
    );
    for bad in [
        [0x45, 0x89, 0xc1],
        [0x45, 0x89, 0x00],
        [0x45, 0x89, 0xd4],
        [0x45, 0x89, 0xc8],
        [0x44, 0x01, 0xc2],
        [0x44, 0x01, 0xc1],
        [0x44, 0x01, 0xc8],
    ] {
        rejects(&[bit, bad, emit].concat(), Reason::Instruction);
    }
    let mut full = keep.repeat(36);
    full.extend([bit, emit].concat());
    let data = wrap(&full);
    assert_eq!(data[13], 127);
    assert_eq!(data[data.len() - 9], 129);
    assert_eq!(check(Abi::Windows, &data).unwrap().facts().len(), 38);
    let min = wrap(&[bit, emit].concat());
    assert_eq!(
        check(Abi::Windows, &min).unwrap().facts()[0].lanes,
        [Type::Bit, Type::Byte, Type::Dead]
    );
    for k in 0..=255u8 {
        let data = wrap(&[0x41, 0x80, 0xe0, k, 0x44, 1, 0xc0]);
        assert_eq!(check(Abi::Windows, &data).is_ok(), k <= 1);
    }
}

#[test]
fn both_cmp_forms_cover_all_unsigned_boundaries() {
    for cc in 0x92..=0x97u8 {
        let reg = wrap(&[0x45, 0x39, 0xd0, 0x41, 0x0f, cc, 0xc0, 0x44, 1, 0xc0]);
        let r = check(Abi::Windows, &reg).unwrap();
        for y in 0..=255u8 {
            let imm = wrap(&[0x41, 0x80, 0xf8, y, 0x41, 0x0f, cc, 0xc0, 0x44, 1, 0xc0]);
            let k = check(Abi::Windows, &imm).unwrap();
            for x in 0..=255u8 {
                let truth = [x < y, x >= y, x == y, x != y, x <= y, x > y][usize::from(cc - 0x92)];
                assert_eq!(r.step(y, x), (y, truth));
                assert_eq!(k.step(y, x), (y, truth));
            }
        }
    }
}
