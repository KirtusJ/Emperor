//! Windows GNU test caller only. The other linked register convention
//! gets a correctness check, never a timing on this system.
#[cfg(not(target_os = "windows"))]
compile_error!("timing design fixes the Windows x64 host");
mod compact;
#[path = "../fixed.rs"]
mod old;
#[path = "../reference.rs"]
mod reference;
use std::{hint::black_box, time::Instant};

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

fn elapsed(calls: usize, expect: u64, mut scan: impl FnMut() -> u64) -> u128 {
    let mut result = 0;
    let start = Instant::now();
    for _ in 0..calls {
        result = black_box(scan());
    }
    let ns = start.elapsed().as_nanos();
    assert_eq!(result, expect);
    ns
}

fn main() {
    // All permutations twice. Reverse the second sequence of orders.
    let orders = ["ocp", "pco", "cop", "poc", "opc", "cpo"];
    println!("kind,bytes,events,state,round,order,calls,old_ns,compact_ns,rust_ns");
    for n in [32, 4096, 1048576] {
        let calls = 2097152 / n;
        for kind in ["sparse", "dense", "mixed"] {
            let input = data(n, kind);
            let expect = reference::check(&input, 0);
            for f in [
                old::windows as fn(&[u8], u8) -> u64,
                old::sysv,
                compact::windows,
                compact::sysv,
                reference::plain,
            ] {
                assert_eq!(f(&input, 0), expect);
            }
            let run = |index: u8| match index {
                b'o' => elapsed(calls, expect, || {
                    old::windows(black_box(&input), black_box(0))
                }),
                b'c' => elapsed(calls, expect, || {
                    compact::windows(black_box(&input), black_box(0))
                }),
                b'p' => elapsed(calls, expect, || {
                    reference::plain(black_box(&input), black_box(0))
                }),
                _ => unreachable!(),
            };
            for m in b"ocp" {
                black_box(run(*m));
            }
            for (r, order) in orders.iter().chain(orders.iter().rev()).enumerate() {
                let mut ns = [0; 3];
                for m in order.bytes() {
                    ns[match m {
                        b'o' => 0,
                        b'c' => 1,
                        b'p' => 2,
                        _ => unreachable!(),
                    }] = run(m);
                }
                println!(
                    "{kind},{n},{},{},{},{order},{calls},{},{},{}",
                    expect as u32,
                    expect >> 32,
                    r + 1,
                    ns[0],
                    ns[1],
                    ns[2]
                );
            }
        }
    }
}
