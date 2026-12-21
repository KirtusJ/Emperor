//! Compare atomic chunk semantics, ignoring setup, allocation and printing.
#![forbid(unsafe_code)]
use emperor_index::{Abi, Decision, Index, Outcome, Task};
use std::{hint::black_box as keep, time::Instant};

// Specialized native Rust loop, same return word and untouched suffix.
// Cheap shortcut if even an event per byte fits the supplied destination.
#[inline(never)]
fn rust<const TASK: u8>(input: &[u8], out: &mut [u32]) -> Decision {
    let mut n = 0;
    let mut carry = 0u8;
    for preflight in [true, false] {
        if preflight && out.len() >= input.len() {
            continue;
        }
        n = 0;
        carry = 0;
        for (i, x) in input.iter().copied().enumerate() {
            let (state, event) = match TASK {
                0 => (0, x == 10),
                1 => (u8::from(x == 31), x == 139 && carry == 1),
                _ => (u8::from(x & 9 != 0), x & 9 != 0 && carry == 0),
            };
            carry = state;
            if event {
                if !preflight {
                    out[n] = i as u32
                }
                n += 1;
            }
        }
        if n > out.len() {
            return Decision::Short { needed: n as u32 };
        }
        if n == 0 {
            break;
        }
    }
    Decision::Written(Outcome {
        count: n as u32,
        state: carry,
    })
}

fn bench<const K: u8>(name: &str, task: Task, abi: Abi) {
    let index = Index::bind(task, abi).unwrap();
    for len in [64usize, 16384] {
        for fill in ["quiet", "mixed", "dense"] {
            let mut g = 93913u32;
            let b: Vec<_> = (0..len)
                .map(|i| {
                    g = g.wrapping_mul(1664525).wrapping_add(1013904223);
                    let active = if K == 0 {
                        10
                    } else if K == 1 {
                        [31, 139][i % 2]
                    } else {
                        [1, 0][i % 2]
                    };
                    if fill == "quiet" {
                        0
                    } else if fill == "dense" || i % 73 < 2 {
                        active
                    } else {
                        (g >> 24) as u8
                    }
                })
                .collect();
            for (label, cap) in [("room", len), ("tight", len / 8)] {
                let mut slots = vec![u32::MAX; cap];
                let mut direct = slots.clone();
                let reference = rust::<K>(&b, &mut direct);
                assert_eq!(index.positions(0, &b, &mut slots).unwrap(), reference);
                assert_eq!(slots, direct);
                let reps = 131072 / len;
                for round in 0..10 {
                    for order in 0..2 {
                        let native = (order + round) % 2 == 0;
                        let start = Instant::now();
                        let mut result = reference;
                        for _ in 0..reps {
                            result = keep(if native {
                                keep(&index)
                                    .positions(0, keep(&b), keep(&mut slots))
                                    .unwrap()
                            } else {
                                rust::<K>(keep(&b), keep(&mut slots))
                            });
                            keep(&slots);
                        }
                        let ns = start.elapsed().as_nanos();
                        assert_eq!(result, reference);
                        assert_eq!(slots, direct);
                        let path = if native { "EW01" } else { "rust" };
                        println!(
                            "{name},{len},{fill},{label},{round},{order},{path},{reps},{ns},{}",
                            result.packed()
                        );
                    }
                }
            }
        }
    }
}

fn main() {
    let abi = if cfg!(windows) {
        Abi::Windows
    } else {
        Abi::SystemV
    };
    println!("case,size,input,room,round,order,path,calls,ns,result");
    bench::<0>("lines", Task::Lines, abi);
    bench::<1>("gzip", Task::Gzip, abi);
    bench::<2>("pixel", Task::Pixel, abi);
}
