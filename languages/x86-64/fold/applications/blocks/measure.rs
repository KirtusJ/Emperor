//! Paired in-process measurement. See ../../MEASUREMENT.md.
mod fixed;
mod reference;
#[cfg(target_os = "linux")]
use fixed::sysv as native;
#[cfg(target_os = "windows")]
use fixed::windows as native;
use splendida::fold;
use std::{hint::black_box, time::Instant};

fn elapsed<R>(calls: usize, mut f: impl FnMut() -> R) -> u128 {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(f());
    }
    start.elapsed().as_nanos()
}

fn data(n: usize, kind: &str) -> Vec<u8> {
    let mut buf = vec![b'x'; n];
    match kind {
        "sparse" => {
            for c in buf.chunks_mut(1024) {
                c[..4].copy_from_slice(b"/**/");
            }
        }
        "dense" => {
            for c in buf.chunks_exact_mut(4) {
                c.copy_from_slice(b"/**/");
            }
        }
        "mixed" => {
            let mut v = 0x0C0F_FEE1u32;
            for b in &mut buf {
                v = v.wrapping_mul(1664525).wrapping_add(1013904223);
                *b = b"/*xy"[(v >> 30) as usize];
            }
        }
        _ => unreachable!(),
    }
    buf
}

fn paired() {
    println!("kind,bytes,events,state,round,native_first,calls,native_ns,plain_ns");
    for n in [32, 4096, 1048576] {
        let calls = 2097152 / n;
        for kind in ["sparse", "dense", "mixed"] {
            let input = data(n, kind);
            let expect = reference::check(&input, 0);
            assert_eq!(reference::plain(&input, 0), expect);
            assert_eq!(fixed::windows(&input, 0), expect);
            assert_eq!(fixed::sysv(&input, 0), expect);
            let x = || elapsed(calls, || native(black_box(&input), black_box(0)));
            let y = || elapsed(calls, || reference::plain(black_box(&input), black_box(0)));
            black_box((x(), y()));
            for r in 1..=11 {
                let first = r % 2 == 1;
                let (a, b) = if first {
                    (x(), y())
                } else {
                    let other = y();
                    (x(), other)
                };
                println!(
                    "{kind},{n},{},{},{r},{first},{calls},{a},{b}",
                    expect as u32,
                    expect >> 32
                );
            }
        }
    }
}

fn receiver() {
    let table = include_bytes!("blocks.ft01");
    #[cfg(target_os = "windows")]
    let (abi, a, img, proof) = (
        emperor_fold::Abi::Windows,
        fold::Abi::Windows,
        fixed::win::image().unwrap(),
        include_bytes!("windows.sf01"),
    );
    #[cfg(target_os = "linux")]
    let (abi, a, img, proof) = (
        emperor_fold::Abi::SystemV,
        fold::Abi::SystemV,
        fixed::system::image().unwrap(),
        include_bytes!("sysv.sf01"),
    );
    assert_eq!(emperor_fold::check(abi, img).unwrap().image(), img);
    assert_eq!(fold::check(a, img, table, proof).unwrap().image(), img);
    assert_eq!(fold::prove(a, img, table).unwrap().as_bytes(), proof);
    let funcs: [(&str, usize, &dyn Fn()); 3] = [
        ("type", 8192, &|| {
            black_box(emperor_fold::check(black_box(abi), black_box(img)).unwrap());
        }),
        ("check", 512, &|| {
            black_box(
                fold::check(
                    black_box(a),
                    black_box(img),
                    black_box(table),
                    black_box(proof),
                )
                .unwrap(),
            );
        }),
        ("prove", 256, &|| {
            black_box(fold::prove(black_box(a), black_box(img), black_box(table)).unwrap());
        }),
    ];
    println!("operation,round,calls,total_ns");
    for r in 0..=11 {
        for i in 0..3 {
            let (op, n, f) = funcs[if r % 2 == 0 { i } else { 2 - i }];
            let dt = elapsed(n, f);
            if r > 0 {
                println!("{op},{r},{n},{dt}");
            }
        }
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("paired") => paired(),
        Some("receiver") => receiver(),
        _ => panic!("expected paired or receiver"),
    }
}
