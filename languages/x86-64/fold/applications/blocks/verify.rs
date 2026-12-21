//! Check both models and both fixed native leaves. See README.md.
mod fixed;
mod reference;
use emperor_fold::{check, Abi};
use splendida::fold::{self, Table};

const TABLE: &[u8] = include_bytes!("blocks.ft01");
type Scan = fn(&[u8], u8) -> u64;

fn parts(value: u64) -> (u32, u8) {
    (value as u32, u8::try_from(value >> 32).unwrap())
}

fn split(scan: Scan, seed: u8, bytes: &[u8], i: usize) -> u64 {
    let (left, carry) = parts(scan(&bytes[..i], seed));
    let (right, state) = parts(scan(&bytes[i..], carry));
    u64::from(left.checked_add(right).unwrap()) | (u64::from(state) << 32)
}

fn positive(abi: Abi, a: fold::Abi, image: &[u8], proof: &[u8], leaf: Scan) {
    let code = check(abi, image).unwrap();
    let table = Table::parse(TABLE).unwrap();
    let rep = fold::check(a, image, TABLE, proof).unwrap();
    assert_eq!(fold::prove(a, image, TABLE).unwrap().as_bytes(), proof);
    assert_eq!(table.states(), 4);
    for seed in 0..4 {
        let c = rep.encode(seed).unwrap();
        assert_eq!(c, fixed::STATES[seed as usize]);
        assert_eq!(rep.decode(c), Some(seed));
        let row = table.row(seed).unwrap();
        for b in 0..=u8::MAX {
            let expect = reference::check(&[b], seed);
            let (e, t) = parts(expect);
            assert_eq!(reference::plain(&[b], seed), expect);
            assert_eq!(
                row[b as usize],
                fold::Transition {
                    next: t,
                    event: e == 1
                }
            );
            let (r, v) = code.step(c, b);
            assert_eq!((rep.decode(r), u32::from(v)), (Some(t), e));
            assert_eq!(leaf(&[b], seed), expect);
        }
    }
    // Every prefix and suffix of a semantic test case can be empty.
    let cases: &[&[u8]] = &[
        b"",
        b"/",
        b"/*",
        b"/**",
        b"/*/",
        b"/**/",
        b"//*/",
        b"//*/*/",
        b"////***//*/",
        b"/*a/*b*/c*/",
        b"/**//**/",
        b"/*\0\xff*/",
        b"\"/**/\"",
        b"// /*text*/\n",
        b"//\r\n/**/a/**",
        b"*/**////*/***//**/",
    ];
    for s in 0..4 {
        for &xs in cases {
            let expected = reference::check(xs, s);
            let (e, t) = parts(expected);
            let m = code.model(xs, rep.encode(s).unwrap()).unwrap();
            assert_eq!((m.count, rep.decode(m.state)), (e, Some(t)));
            assert_eq!(leaf(xs, s), expected);
            for cut in 0..=xs.len() {
                assert_eq!(split(leaf, s, xs, cut), expected);
            }
        }
    }
    assert_eq!(leaf(b"\"/**/\"", 0), 1);
    assert_eq!(leaf(b"// /*text*/\n", 0), 1);
    println!(
        "{abi:?} 1024 transitions checked, {} boundary cases per seed",
        cases.len()
    );
}

fn negative(abi: Abi, a: fold::Abi, image: &[u8], proof: &[u8]) {
    let mut wrong = image.to_vec();
    let i = wrong
        .windows(4)
        .position(|w| w == [0x41, 0x80, 0xfa, 12])
        .unwrap()
        + 3;
    wrong[i] = 13;
    let code = check(abi, &wrong).unwrap();
    let lost = code.model(b"/**/", 0).unwrap();
    assert_eq!((lost.count, lost.state), (0, 4));
    let err = fold::check(a, &wrong, TABLE, proof).err().unwrap();
    assert!(matches!(
        err,
        fold::Error::Step {
            state: 2,
            byte: b'*',
            ..
        }
    ));
    assert!(fold::prove(a, &wrong, TABLE).is_err());
    println!("{abi:?} changed byte {i} still typed, rejected by policy {err:?}");
    // A structurally similar low-byte SET may not initialize dead high bits.
    let mut dead = image.to_vec();
    let j = dead
        .windows(3)
        .position(|w| w == [0x45, 0x89, 0xc3])
        .unwrap();
    dead[j + 2] = 0xc0;
    assert!(check(abi, &dead).is_err());
    assert!(matches!(
        fold::check(a, &dead, TABLE, proof),
        Err(fold::Error::Code)
    ));
}

fn strings() {
    let mut count = 0;
    let mut buf = [0; 11];
    for n in 0..=buf.len() {
        for mut v in 0..3usize.pow(n as u32) {
            for x in &mut buf[..n] {
                *x = b"/*x"[v % 3];
                v /= 3;
            }
            let bytes = &buf[..n];
            for s in 0..4 {
                let expected = reference::check(bytes, s);
                let (e, t) = parts(expected);
                assert!(4 * u64::from(e) + u64::from(t) <= n as u64 + u64::from(s));
                assert_eq!(fixed::windows(bytes, s), expected);
                assert_eq!(fixed::sysv(bytes, s), expected);
                count += 1;
            }
        }
    }
    println!("{count} input and seed combinations per leaf");
}

fn main() {
    for (abi, a, img, cert, leaf) in [
        (
            Abi::Windows,
            fold::Abi::Windows,
            &include_bytes!("windows.bin")[..],
            include_bytes!("windows.sf01"),
            fixed::windows as Scan,
        ),
        (
            Abi::SystemV,
            fold::Abi::SystemV,
            &include_bytes!("sysv.bin")[..],
            include_bytes!("sysv.sf01"),
            fixed::sysv as Scan,
        ),
    ] {
        positive(abi, a, img, cert, leaf);
        negative(abi, a, img, cert);
    }
    strings();
}
