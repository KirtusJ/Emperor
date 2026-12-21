//! In-process timing. See MEASUREMENT.md for the prespecified comparisons.
pub mod contract;
pub mod fixed;

use emperor_fold::register;
use splendida::fold::{self, Profile::Er01};
use std::{fs, hint::black_box as b, time::Instant};

const SPEC: &[u8] = include_bytes!("scalars.ft01");
const WIN: &[u8] = include_bytes!("windows.bin");
const SYS: &[u8] = include_bytes!("sysv.bin");
const WC: &[u8] = include_bytes!("windows.sf01");
const SC: &[u8] = include_bytes!("sysv.sf01");
const ONE: usize = 1024 * 1024;
type Matrix = [[u16; 256]; 8];

#[inline(never)]
fn prepare() -> Matrix {
    let mut m = [[0; 256]; 8];
    for (s, row) in m.iter_mut().enumerate() {
        for (x, item) in row.iter_mut().enumerate() {
            let (q, event) = contract::step(s as u8, x as u8);
            *item = (q as u16) << 8 | u16::from(event);
        }
    }
    m
}

#[inline(never)]
fn table(m: &Matrix, x: &[u8]) -> u64 {
    let mut count = 0u32;
    let mut state = 0usize;
    for &c in x {
        let v = m[state][c as usize];
        count += u32::from(v as u8);
        state = usize::from(v >> 8);
    }
    count as u64 | (state as u64) << 32
}

#[inline(never)]
fn bulk(x: &[u8]) -> u64 {
    String::from_utf8_lossy(x).chars().count() as u64
}

fn measured<T>(what: &str, n: usize, mut f: impl FnMut() -> T) {
    b(f());
    for r in 0..12 {
        let start = Instant::now();
        for _ in 0..n {
            b(f());
        }
        println!("setup,{what},{r},0,0,{n},{},0", start.elapsed().as_nanos());
    }
}

fn setup() {
    assert_eq!(contract::table(), SPEC);
    for (a, abi, raw, cert) in [
        (emperor_fold::Abi::Windows, fold::Abi::Windows, WIN, WC),
        (emperor_fold::Abi::SystemV, fold::Abi::SystemV, SYS, SC),
    ] {
        let code = register::check(a, raw).unwrap();
        let checked = fold::check_profile(Er01, abi, raw, SPEC, cert).unwrap();
        assert_eq!(
            fold::prove_profile(Er01, abi, raw, SPEC)
                .unwrap()
                .as_bytes(),
            cert
        );
        for s in 0..8 {
            assert_eq!(checked.encode(s), Some(s));
            for v in 0..=255 {
                assert_eq!(code.step(s, v), contract::step(s, v))
            }
        }
    }
    let (a, abi, raw, cert) = if cfg!(windows) {
        (emperor_fold::Abi::Windows, fold::Abi::Windows, WIN, WC)
    } else {
        (emperor_fold::Abi::SystemV, fold::Abi::SystemV, SYS, SC)
    };
    measured("type", 8000, || register::check(a, b(raw)).unwrap());
    measured("search", 96, || {
        fold::prove_profile(Er01, abi, b(raw), b(SPEC)).unwrap()
    });
    measured("receipt", 96, || {
        fold::check_profile(Er01, abi, b(raw), b(SPEC), b(cert)).unwrap()
    });
    measured("prepare", 512, || b(prepare as fn() -> Matrix)());
}

fn trial(name: &str, data: &[u8], m: &Matrix) {
    const ORDER: [[usize; 4]; 4] = [[0, 1, 3, 2], [1, 2, 0, 3], [2, 3, 1, 0], [3, 0, 2, 1]];
    let k = data.len();
    assert!((1..=64 * ONE).contains(&k));
    let reps = (2 * ONE).div_ceil(k);
    let names = ["er01", "plain", "matrix", "bulk"];
    let want = contract::scan(data, 0);
    assert_eq!(fixed::windows(data, 0), want);
    assert_eq!(fixed::sysv(data, 0), want);
    assert_eq!(table(m, data), want);
    assert_eq!(bulk(data), want & 0xffffffff);
    let call = |which: usize| -> u64 {
        let x = b(data);
        match which {
            0 if cfg!(windows) => fixed::windows(x, 0),
            0 => fixed::sysv(x, 0),
            1 => contract::scan(x, 0),
            2 => table(b(m), x),
            3 => bulk(x),
            _ => unreachable!(),
        }
    };
    for j in 0..4 {
        b(call(j));
    }
    for r in 0..12 {
        for (position, &j) in ORDER[r % 4].iter().enumerate() {
            let expected = if j == 3 { want & 0xffffffff } else { want };
            let start = Instant::now();
            for _ in 0..reps {
                assert_eq!(b(call(j)), expected)
            }
            let duration = start.elapsed().as_nanos();
            println!(
                "{name},{},{r},{position},{k},{reps},{duration},{expected}",
                names[j]
            );
        }
    }
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut cases = Vec::new();
    for name in ["emoji", "layout"] {
        let p = args.next().expect("two local raw data files");
        assert!(fs::metadata(&p).unwrap().len() <= 64 * ONE as u64);
        cases.push((name, fs::read(p).unwrap()));
    }
    assert!(args.next().is_none());
    cases.push(("ascii", vec![b'k'; ONE]));
    let mut x = 0x3cad5261u32;
    cases.push((
        "random",
        (0..ONE)
            .map(|_| {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                (x >> 24) as u8
            })
            .collect(),
    ));
    cases.push((
        "late",
        [0xf0, 0x90, 0x80, 0x80, 0xf4, 0x8f, 0x80, 0x2e].repeat(ONE / 8),
    ));
    println!("case,path,round,position,bytes,iterations,elapsed_ns,word");
    setup();
    let m = prepare();
    for (name, bytes) in cases {
        trial(name, &bytes, &m);
    }
}
