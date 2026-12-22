//! Type, refinement, representation change and final results. No submitted
//! file is executed. Only the four named, statically linked bodies run.
mod compact;
#[path = "../fixed.rs"]
mod old;
#[path = "../reference.rs"]
mod reference;
use emperor_fold::{check, Abi};
use splendida::fold;

const POLICY: &[u8] = include_bytes!("../blocks.ft01");
type Run = fn(&[u8], u8) -> u64;

fn inspect(abi: Abi, a: fold::Abi, img: &[u8], cert: &[u8], prior: &[u8], old_cert: &[u8]) {
    let code = check(abi, img).unwrap();
    let p = fold::check(a, img, POLICY, cert).unwrap();
    let q = fold::check(a, prior, POLICY, old_cert).unwrap();
    assert_eq!(fold::prove(a, img, POLICY).unwrap().as_bytes(), cert);
    assert!(fold::check(a, img, POLICY, old_cert).is_err());
    assert!(fold::check(a, prior, POLICY, cert).is_err());
    for seed in 0..4 {
        assert_eq!(p.encode(seed), Some(seed));
        assert_eq!(q.encode(seed), Some(old::STATES[seed as usize]));
        for x in 0..=255 {
            let (next, event) = code.step(seed, x);
            let expect = reference::check(&[x], seed);
            assert_eq!(expect, reference::plain(&[x], seed));
            assert_eq!(expect, (u64::from(next) << 32) | u64::from(event));
        }
    }
    // Preserve the event function and types, lose a boundary state.
    let mut bad = img.to_vec();
    let at = bad
        .windows(4)
        .position(|w| w == [0x41, 0x80, 0xfa, 11])
        .unwrap()
        + 3;
    bad[at] = 12;
    let changed = check(abi, &bad).unwrap();
    let mut wrong = 0;
    for s in 0..4 {
        for b in 0..=255 {
            let (n, e) = code.step(s, b);
            let (m, f) = changed.step(s, b);
            assert_eq!(e, f);
            wrong += usize::from(n != m);
        }
    }
    assert!(wrong > 0);
    assert!(fold::check(a, &bad, POLICY, cert).is_err());
    assert!(fold::prove(a, &bad, POLICY).is_err());
    assert_eq!(code.model(b"/*x*/", 0).unwrap().count, 1);
    assert_eq!(changed.model(b"/*x*/", 0).unwrap().count, 0);
    println!(
        "{abi:?} 1024 steps, changed successor on {wrong}, event differences on the same entries 0"
    );
}

fn join(l: Run, r: Run, x: &[u8], s: u8, i: usize) -> u64 {
    let p = l(&x[..i], s);
    let q = r(&x[i..], (p >> 32) as u8);
    u64::from((p as u32).checked_add(q as u32).unwrap()) | ((q >> 32) << 32)
}

fn main() {
    inspect(
        Abi::Windows,
        fold::Abi::Windows,
        compact::win::image().unwrap(),
        include_bytes!("windows.sf01"),
        old::win::image().unwrap(),
        include_bytes!("../windows.sf01"),
    );
    inspect(
        Abi::SystemV,
        fold::Abi::SystemV,
        compact::system::image().unwrap(),
        include_bytes!("sysv.sf01"),
        old::system::image().unwrap(),
        include_bytes!("../sysv.sf01"),
    );
    // An unconverted stored 2 means pending slash before and inside after.
    // Both numerical state bytes are in range.
    assert_eq!(old::windows(b"/", 0) >> 32, 1);
    assert_eq!(old::STATES[1], 2);
    assert_eq!(compact::windows(b"*/", 2) as u32, 1);
    assert_eq!(compact::windows(b"*/", 1) as u32, 0);
    let mut buf = [0; 11];
    let (mut cases, mut swaps) = (0usize, 0usize);
    for n in 0..=buf.len() {
        for mut y in 0..3usize.pow(n as u32) {
            for x in &mut buf[..n] {
                *x = b"/*x"[y % 3];
                y /= 3;
            }
            let bytes = &buf[..n];
            for s in 0..4 {
                let expect = reference::check(bytes, s);
                assert_eq!(compact::windows(bytes, s), expect);
                assert_eq!(compact::sysv(bytes, s), expect);
                cases += 1;
                if n <= 8 {
                    for i in 0..=n {
                        for (l, r) in [
                            (compact::windows as Run, old::sysv as Run),
                            (old::windows, compact::sysv),
                            (compact::sysv, old::windows),
                            (old::sysv, compact::windows),
                        ] {
                            assert_eq!(join(l, r, bytes, s, i), expect);
                            swaps += 1;
                        }
                    }
                }
            }
        }
    }
    println!("{cases} short inputs and seeds per compact leaf, {swaps} split comparisons");
}
