//! Two payloads, two orderings. Same counts and a common warm-up.
//! Every intermediate state alternates, so cache hits are predictable.
#![forbid(unsafe_code)]
mod route;
use emperor_linked::{Abi, Aligned};
use route::{Bound, Proposal};
use splendida::fold::circuit::{Graph, Node, CELLS};
use std::{hint::black_box, time::Instant};

const N: usize = 128;
const NKEYS: usize = 4096;
fn trial<const CACHE: bool>(plan: &Bound<'_>, alternating: bool) -> (usize, u128) {
    let mut s = plan.session::<false, CACHE>();
    let mut output = [0; 2];
    for byte in [0, 255] {
        assert_eq!(s.evaluate(byte, &[], &mut output), Ok(N));
    }
    let mut n = 0;
    let start = Instant::now();
    for j in 0..NKEYS {
        let high = if alternating {
            j % 2 != 0
        } else {
            j >= NKEYS / 2
        };
        let x = if high { 255 } else { 0 };
        n += s.evaluate(black_box(x), &[], &mut output).unwrap();
        assert_eq!(output, if high { [7, 1] } else { [0, 0] });
    }
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(
        n,
        if CACHE && !alternating {
            2 * N
        } else {
            N * NKEYS
        }
    );
    (n, elapsed)
}
fn main() {
    let measure = match std::env::args_os().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [flag] if flag == "--measure" => true,
        _ => panic!("expected [--measure]"),
    };
    // Every byte maps to (byte & 7, byte != 0).
    let mut ft = b"FT01\x07".to_vec();
    for _ in 0..8 {
        for x in 0..=255 {
            ft.extend([x, x & 7, u8::from(x != 0)]);
        }
    }
    let calls: Vec<_> = (0..N)
        .map(|i| Node {
            gate: 0,
            seed: 1,
            input: if i == 0 { 0 } else { (9 + 2 * (i - 1)) as u16 },
        })
        .collect();
    let k = (9 + 2 * (N - 1)) as u16;
    let g = Graph {
        registers: 0,
        calls: &calls,
        outputs: &[k, k + 1],
    };
    let p = Proposal::make(&[&ft], g, true).unwrap();
    let mut rows = [Aligned([0; CELLS])];
    let b = p.bind(&[&ft], g, Abi::SystemV, &mut rows).unwrap();
    assert_eq!(b.calls(), N);
    println!("round,slot,alternating,cached,events,calls,ns");
    for round in 0..if measure { 12 } else { 1 } {
        for (slot, shift) in [0, 1, 3, 2].into_iter().enumerate() {
            let i = (round + shift) % 4;
            let alt = i >= 2;
            let cache = i % 2 == 1;
            let (n, ns) = if cache {
                trial::<true>(&b, alt)
            } else {
                trial::<false>(&b, alt)
            };
            let duration = if measure { ns } else { 0 };
            println!("{round},{slot},{alt},{cache},{NKEYS},{n},{duration}");
        }
    }
}
