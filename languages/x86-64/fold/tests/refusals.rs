//! Refusals that no other test needs. Each one was found by taking a rule
//! out of the checker: everything else still passed.
use emperor_fold::{
    check,
    packed::{self, Fault, Layout},
    register, Abi, Lane, Reason,
};

/// A whole Windows image around the body, for EF01 and for ER01.
fn images(body: &[u8]) -> [Vec<u8>; 2] {
    const STOP: [u8; 8] = [0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09, 0xd0, 0xc3];
    let near = 13 + body.len() as u8;
    let far = 15 + body.len() as i32;
    let ef = [
        &[
            0x45, 0x0f, 0xb6, 0xd0, 0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73, near,
            0x46, 0x0f, 0xb6, 0x04, 0x09,
        ][..],
        body,
        &[
            0x41,
            0xff,
            0xc1,
            0x41,
            0x39,
            0xd1,
            0x72,
            near.wrapping_neg(),
        ],
        &STOP,
    ]
    .concat();
    let er = [
        &[
            0x49, 0x89, 0xc9, 0x45, 0x0f, 0xb6, 0xd0, 0x31, 0xc0, 0x85, 0xd2, 0x0f, 0x84,
        ][..],
        &far.to_le_bytes(),
        &[0x45, 0x0f, 0xb6, 0x01],
        body,
        &[0x49, 0xff, 0xc1, 0xff, 0xca, 0x0f, 0x85],
        &(-far).to_le_bytes(),
        &STOP,
    ]
    .concat();
    [ef, er]
}

/// What both profiles say about a body. They share these rules.
fn verdict(body: &[u8]) -> Option<Reason> {
    let [ef, er] = images(body);
    let one = check(Abi::Windows, &ef).err().map(|e| e.reason);
    let two = register::check(Abi::Windows, &er).err().map(|e| e.reason);
    assert_eq!(one, two, "{body:02x?}");
    one
}

const IS_TEN: [u8; 8] = [0x41, 0x80, 0xf8, 10, 0x41, 0x0f, 0x94, 0xc0]; // r8 = (r8 == 10)
const EMIT: [u8; 3] = [0x44, 0x01, 0xc0]; // eax += r8

/// With any other second byte SETcc writes to memory, or to a register
/// without a lane.
#[test]
fn a_comparison_writes_to_a_lane() {
    for m in 0..=255u8 {
        let mut body = [&IS_TEN[..], &EMIT].concat();
        body[7] = m;
        let expected = match m {
            0xc0 => None,
            0xc2 => Some(Reason::ExpectedBit(Lane::Input)),
            0xc3 => Some(Reason::Uninitialized(Lane::Scratch)),
            0xc1 | 0xc4..=0xc7 => Some(Reason::Instruction),
            _ => Some(Reason::Condition),
        };
        assert_eq!(verdict(&body), expected, "{m:02x}");
    }
}

/// A bit stays a bit under AND with anything, and under OR and XOR only
/// with a bit. An event could otherwise count more than one.
#[test]
fn a_byte_makes_a_bit_a_byte() {
    for (op, any) in [(0xe0, true), (0xc8, false), (0xf0, false)] {
        for k in 0..=255u8 {
            let body = [&IS_TEN[..], &[0x41, 0x80, op, k], &EMIT].concat();
            let expected = (!any && k > 1).then_some(Reason::ExpectedBit(Lane::Input));
            assert_eq!(verdict(&body), expected, "{op:02x} {k:02x}");
        }
    }
    for (op, any) in [(0x21, true), (0x09, false), (0x31, false)] {
        // r8 op= r10, then r10 op= r8. R10 is the state, a byte.
        for (m, emit, lane) in [
            (0xd0, EMIT, Lane::Input),
            (0xc2, [0x44, 0x01, 0xd0], Lane::State),
        ] {
            let body = [&IS_TEN[..], &[0x45, op, m], &emit].concat();
            let expected = (!any).then_some(Reason::ExpectedBit(lane));
            assert_eq!(verdict(&body), expected, "{op:02x} {m:02x}");
        }
    }
}

/// P32F and P64F are whole files, like P32 and P64.
#[test]
fn a_fenced_image_has_one_length() {
    for (layout, abi, plain, load) in [
        (
            Layout::P32,
            Abi::Windows,
            &include_bytes!("../packed/p32-windows.bin")[..],
            19,
        ),
        (
            Layout::P64,
            Abi::Windows,
            include_bytes!("../packed/p64-windows.bin"),
            19,
        ),
        (
            Layout::P32,
            Abi::SystemV,
            include_bytes!("../packed/p32-sysv.bin"),
            20,
        ),
        (
            Layout::P64,
            Abi::SystemV,
            include_bytes!("../packed/p64-sysv.bin"),
            20,
        ),
    ] {
        let data = &[0; packed::MAX_DATA][..layout.bytes()];
        let mut code = plain.to_vec();
        code[load - 4] += 3;
        let back = code.len() - 15;
        code[back] -= 3;
        code.splice(load..load, [0x0f, 0xae, 0xe8]);
        packed::check_fenced(layout, abi, &code, data).unwrap();
        for n in 0..code.len() {
            let cut = packed::check_fenced(layout, abi, &code[..n], data);
            assert_eq!(cut.unwrap_err(), Fault::CodeLength);
        }
        for more in 0..=255 {
            let long = [&code[..], &[more]].concat();
            let long = packed::check_fenced(layout, abi, &long, data);
            assert_eq!(long.unwrap_err(), Fault::CodeLength);
        }
    }
}

/// The limits of ER01: eight cuts in a bank, and 6 to 192 bytes in a body.
#[test]
fn the_limits_of_a_bank_and_a_body() {
    let bank = |cuts: u8| {
        let mut v = vec![0x41, 0xbb, 0, 0, 0, 0];
        for cut in 1..=cuts {
            v.extend([0x41, 0x80, 0xf8, cut, 0x48, 0xb9, 1, 2, 3, 4, 5, 6, 7, 8]);
            v.extend([0x4c, 0x0f, 0x43, 0xd9]);
        }
        v.extend([0x44, 0x89, 0xc1, 0xc1, 0xe1, 2, 0x49, 0xd3, 0xeb]);
        v.extend([0x41, 0x83, 0xe3, 15]);
        v
    };
    let say = |body: &[u8]| {
        let image = images(body)[1].clone();
        register::check(Abi::Windows, &image)
            .err()
            .map(|e| e.reason)
    };
    let end = [&IS_TEN[..], &EMIT].concat();
    assert_eq!(say(&[bank(8), end.clone()].concat()), None);
    // Nine cuts still fit into the body.
    let nine = [bank(9), end.clone()].concat();
    assert_eq!(nine.len(), 192);
    assert_eq!(say(&nine), Some(Reason::Instruction));

    // The smallest body: r8 = r8 ^ r8, eax += r8.
    let none = [0x45, 0x31, 0xc0, 0x44, 0x01, 0xc0];
    assert_eq!(verdict(&none), None);
    assert_eq!(verdict(&none[1..]), Some(Reason::Length));

    let copy = [0x45, 0x89, 0xc0]; // r8 = r8
    let or = [0x41, 0x80, 0xc8, 0]; // r8 |= 0
    let filled =
        |threes: usize, fours: usize| [copy.repeat(threes), or.repeat(fours), end.clone()].concat();
    assert_eq!((filled(59, 1).len(), say(&filled(59, 1))), (192, None));
    let long = filled(58, 2);
    assert_eq!((long.len(), say(&long)), (193, Some(Reason::Length)));
}

/// Where ER01 says a frame is wrong, for a change of any of its bytes.
#[test]
fn a_frame_error_has_its_place() {
    let body = [&IS_TEN[..], &EMIT].concat();
    let good = images(&body)[1].clone();
    let (start, end) = (21, 21 + body.len());
    for at in (0..start).chain(end..good.len()) {
        let mut bad = good.clone();
        bad[at] ^= 1;
        let e = register::check(Abi::Windows, &bad).unwrap_err();
        let expected = match at {
            0..=6 => (0, Reason::Entry),
            13..=16 => (13, Reason::Displacement),
            7..=20 => (7, Reason::Control),
            _ if at < end + 7 => (end, Reason::Control),
            _ if at < end + 11 => (end + 7, Reason::Displacement),
            _ => (good.len() - 8, Reason::Exit),
        };
        assert_eq!((e.offset, e.reason), expected, "byte {at}");
    }
    for short in [&good[..0], &good[..good.len() - body.len() + 5]] {
        let e = register::check(Abi::Windows, short).unwrap_err();
        assert_eq!((e.offset, e.reason), (0, Reason::Length));
        let e = check(Abi::Windows, &short[..short.len().min(40)]).unwrap_err();
        assert_eq!((e.offset, e.reason), (0, Reason::Length));
    }
}
