//! Compare one checked static P64F loop with an explicitly different host evaluator.
//! Public input only. The two paths have different memory traces.
#![forbid(unsafe_code)]
use emperor_fold::packed::{additive::Plan, check_fenced, State};
use emperor_linked::{Abi, Aligned, Binding, Layout};
use std::{hint::black_box, time::Instant};

fn measure(n: usize, f: impl Fn() -> u64) -> f64 {
    let t = Instant::now();
    for _ in 0..n {
        black_box(f());
    }
    t.elapsed().as_secs_f64() * 1e9 / n as f64
}

fn main() {
    // Weights 0..7 for 0..7, otherwise 0. No special casing in the plan.
    let mut ft = b"FT01\x07".to_vec();
    let mut rows = Aligned([0u8; 2048]);
    for s in 0..8u8 {
        for b in 0..=255u8 {
            let v = s + if b < 8 { b } else { 0 };
            rows.0[8 * b as usize + s as usize] = v << 3;
            if b < 8 || b == 255 {
                ft.extend([b, v & 7, v >> 3]);
            }
        }
    }
    let abi = if cfg!(windows) {
        Abi::Windows
    } else {
        Abi::SystemV
    };
    let binding = Binding::check(Layout::P64, abi, &ft, &rows.0).unwrap();
    let typed = check_fenced(Layout::P64, abi, binding.evidence().image(), &rows.0).unwrap();
    let plan = Plan::derive(&typed).unwrap();
    let mut x = 711u32;
    let public: Vec<u8> = (0..65536)
        .map(|_| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            ((x >> 16) % 6) as u8
        })
        .collect();
    println!("bytes,round,linked_ns,plan_ns,direct_ns,derive_ns");
    for n in [1, 60, 1024, 65536] {
        let input = &public[..n];
        let native = || {
            let r = black_box(binding).start().push(black_box(input)).unwrap();
            8 * r.count + u64::from(r.state)
        };
        let host = || {
            let r = black_box(&plan)
                .model(State::ZERO, black_box(input))
                .unwrap();
            8 * u64::from(r.count) + u64::from(r.state)
        };
        let direct = || {
            black_box(input)
                .iter()
                .map(|&v| if v < 8 { u64::from(v) } else { 0 })
                .sum::<u64>()
        };
        let expected = direct();
        let typed_result = typed.model(State::ZERO, input).unwrap();
        assert_eq!(
            8 * u64::from(typed_result.count) + u64::from(typed_result.state),
            expected
        );
        let reps = (262144 / n).max(16);
        for round in 0..9 {
            assert_eq!(native(), expected);
            assert_eq!(host(), expected);
            let mut a = [0.0; 3];
            for j in 0..3 {
                let k = (round + j) % 3;
                a[k] = match k {
                    0 => measure(reps, native),
                    1 => measure(reps, host),
                    _ => measure(reps, direct),
                };
            }
            let derive = measure(128, || {
                let p = Plan::derive(black_box(&typed)).unwrap();
                u64::from(black_box(p).weights()[5])
            });
            println!(
                "{n},{round},{:.2},{:.2},{:.2},{derive:.2}",
                a[0], a[1], a[2]
            );
        }
    }
}
