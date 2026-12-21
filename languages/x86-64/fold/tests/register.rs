//! Only the modeled semantics are run in these tests.
use emperor_fold::{check, register, Abi, Reason, Type};
#[path = "../applications/utf8/contract.rs"]
mod policy;
const W: &[u8] = include_bytes!("../applications/utf8/windows.bin");
const S: &[u8] = include_bytes!("../applications/utf8/sysv.bin");

fn body(code: &[u8]) -> Vec<u8> {
    let mut v = W[..21].to_vec();
    v.extend_from_slice(code);
    v.extend_from_slice(&W[W.len() - 19..]);
    let disp = (code.len() + 15) as i32;
    v[13..17].copy_from_slice(&disp.to_le_bytes());
    let f = v.len() - 12;
    v[f..f + 4].copy_from_slice(&(-disp).to_le_bytes());
    v
}

#[test]
fn register_classifier_and_all_continuations() {
    assert_eq!(
        policy::table(),
        include_bytes!("../applications/utf8/scalars.ft01")
    );
    for (abi, other, image, offset) in [
        (Abi::Windows, Abi::SystemV, W, 21),
        (Abi::SystemV, Abi::Windows, S, 23),
    ] {
        assert!(check(abi, image).is_err());
        assert!(register::check(other, image).is_err());
        let t = register::check(abi, image).unwrap();
        assert_eq!(t.abi(), abi);
        assert_eq!(t.image(), image);
        let facts = t.facts();
        assert_eq!(facts.len(), 8);
        assert_eq!(facts[0].offset, offset);
        assert_eq!(facts[0].lanes, [Type::Byte; 3]);
        assert_eq!(facts[1].lanes[0], Type::Bit);
        assert!(facts.iter().take(2).all(|f| !f.emitted));
        assert!(facts.iter().skip(2).all(|f| f.emitted));
        for s in 0..=255 {
            assert_eq!(t.model(b"", s).unwrap().packed(), u64::from(s) << 32);
            for b in 0..=255 {
                assert_eq!(t.step(s, b), policy::step(s & 7, b));
            }
        }
        for word in 0..=u16::MAX {
            let xs = word.to_be_bytes();
            let out = t.model(&xs, 0).unwrap();
            assert_eq!(
                out.count as usize,
                String::from_utf8_lossy(&xs).chars().count()
            );
            assert_eq!(out.packed(), policy::scan(&xs, 0));
        }
    }
}

#[test]
fn length_edges_and_different_meaning() {
    let mut changed = W.to_vec();
    // A legal packed immediate. Change the E0 restart without touching code shape.
    changed[51] ^= 1;
    let t = register::check(Abi::Windows, &changed).unwrap();
    assert_eq!(t.step(0, 0xe0), (5, true));
    assert_eq!(t.model(&[0xe0, 0x80], 0).unwrap().count, 1);
    assert_eq!(policy::scan(&[0xe0, 0x80], 0) as u32, 2);
    for cut in 0..W.len() {
        assert!(register::check(Abi::Windows, &W[..cut]).is_err());
    }
    for at in (0..21).chain(W.len() - 19..W.len()) {
        for b in 0..=255 {
            changed.copy_from_slice(W);
            changed[at] = b;
            assert_eq!(register::check(Abi::Windows, &changed).is_ok(), W[at] == b);
        }
    }
    let mut trail = W.to_vec();
    trail.push(0);
    assert!(register::check(Abi::Windows, &trail).is_err());
    // Every 3-byte slot, with one final emission.
    let mut full = [0x45, 0x31, 0xc0].repeat(63);
    full.extend([0x44, 0x01, 0xc0]);
    let img = body(&full);
    let largest = register::check(Abi::Windows, &img).unwrap();
    assert_eq!(largest.facts().len(), 64);
    full.extend([0x45, 0x31, 0xc0]);
    assert_eq!(
        register::check(Abi::Windows, &body(&full))
            .unwrap_err()
            .reason,
        Reason::Length
    );
}

#[test]
fn no_hidden_flags_and_no_branches_in_a_rule() {
    let reject = |c: &[u8]| assert!(register::check(Abi::Windows, &body(c)).is_err());
    let core = &W[21..180];
    for (i, byte) in [
        (27, 0xc2),
        (6, 0x90),
        (3, 1),
        (68, 0),
        (73 + 5, 0xF0),
        (73 + 11, 63),
        (73 + 27, 7),
        (73 + 46, 0x94),
        (73 + 52 + 3 + 11, 0x55),
    ] {
        let mut bad = core.to_vec();
        bad[i] = byte;
        if i == 73 + 52 + 3 + 11 {
            // high byte of an immediate remains data
            assert!(register::check(Abi::Windows, &body(&bad)).is_ok());
        } else {
            reject(&bad);
        }
    }
    reject(&core[73..]); // scratch read without definition
    reject(&core[..125]); // no emission
    let mut twice = core.to_vec();
    twice.extend([0x44, 0x01, 0xc0]);
    reject(&twice);
    reject(&[0x44, 0x01, 0xc0, 0x45, 0x31, 0xc0]); // arbitrary byte added
}
