//! Windows GNU test caller only. The other linked register convention
//! gets a correctness check, never a timing on this system.
#[cfg(not(target_os = "windows"))]
compile_error!("timing design fixes the Windows x64 host");
mod compact;
#[path = "../fixed.rs"]
mod old;
#[path = "../reference.rs"]
mod reference;
mod timing;
use std::{
    hint::black_box,
    io::{self, Read},
};
use timing::{data, elapsed};

/// Rust 2021, no dependencies, no unsafe.
#[inline(never)]
pub fn scan(bytes: &[u8], seed: u8) -> u64 {
    assert!(bytes.len() as u64 <= u32::MAX as u64);
    assert!(seed < 4);
    let (s, count) = bytes.iter().fold((seed, 0u64), |(s, count), &b| {
        let k: u8 = s ^ (u8::from(b == 47) * 13) ^ (u8::from(b != 42) * 255);
        (
            u8::from((k & 6) == 2) | (2 * u8::from((k.wrapping_neg() ^ 8) >= 11)),
            count + u64::from(k == 241),
        )
    });
    (u64::from(s) << 32) | count
}

const SQLITE: usize = 9282866;
const OPS: [fn(&[u8], u8) -> u64; 6] = [
    scan,
    reference::plain,
    old::windows,
    old::sysv,
    compact::windows,
    compact::sysv,
];

fn inspect(input: &[u8], seed: u8) -> u64 {
    let expected = reference::check(input, seed);
    for op in OPS {
        assert_eq!(op(input, seed), expected);
    }
    expected
}

fn main() {
    // Exhaust the transfer function, including the return representation.
    for seed in 0..4 {
        inspect(&[], seed);
        for b in 0..=255 {
            inspect(&[b], seed);
        }
    }
    let mut file = Vec::new();
    io::stdin()
        .lock()
        .take(SQLITE as u64 + 1)
        .read_to_end(&mut file)
        .unwrap();
    assert_eq!(file.len(), SQLITE);
    println!("kind,bytes,events,state,round,order,calls,formula_ns,compact_ns,plain_ns");
    let orders = ["fcp", "pcf", "cfp", "pfc", "fpc", "cpf"];
    for kind in ["sparse", "dense", "mixed", "sqlite"] {
        let generated;
        let input: &[u8] = if kind == "sqlite" {
            &file
        } else {
            generated = data(1048576, kind);
            &generated
        };
        let n = input.len();
        let calls = if kind == "sqlite" { 1 } else { 8 };
        let expect = inspect(input, 0);
        let run = |index: u8| match index {
            b'f' => elapsed(calls, expect, || scan(black_box(input), black_box(0))),
            b'c' => elapsed(calls, expect, || {
                compact::windows(black_box(input), black_box(0))
            }),
            b'p' => elapsed(calls, expect, || {
                reference::plain(black_box(input), black_box(0))
            }),
            _ => unreachable!(),
        };
        for m in b"fcp" {
            black_box(run(*m));
        }
        for (r, order) in orders.iter().chain(orders.iter().rev()).enumerate() {
            let mut ns = [0; 3];
            for m in order.bytes() {
                ns[match m {
                    b'f' => 0,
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
