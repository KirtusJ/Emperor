//! Cost of collecting offsets in preallocated storage, excluding setup and printing.
//! This executable is a measurement aid. It accepts no data or machine code.
//! See Threads.md for the optional same-process comparison with an earlier adapter.
use emperor_index::{Abi, Decision, Index, Outcome, Task};
use emperor_parallel::{Audit, Parallel};
use std::{hint::black_box as keep, time::Instant};

#[inline(always)]
fn wait_for_branch<const ORDER: bool>() {
    if ORDER {
        // SAFETY: SSE2 is required on the two x86-64 targets of this experiment.
        // This is a timing control, with no claim of identical generated code.
        unsafe { std::arch::x86_64::_mm_lfence() }
    }
}

#[inline(never)]
fn specialized<const K: u8, const ORDER: bool>(data: &[u8], out: &mut [u32]) -> Decision {
    assert!(out.len() >= data.len() && u32::try_from(data.len()).is_ok());
    let mut state = 0;
    let mut hits = 0;
    for i in 0..data.len() {
        wait_for_branch::<ORDER>();
        let x = data[i];
        let (step, emit) = match K {
            0 => (0, x == 10),
            1 => (u8::from(x == 31), x == 139 && state == 1),
            _ => (u8::from(x & 9 != 0), x & 9 != 0 && state == 0),
        };
        if emit {
            wait_for_branch::<ORDER>();
            out[hits] = i as u32;
            hits += 1;
        }
        state = step;
    }
    Decision::Written(Outcome {
        state,
        count: hits as u32,
    })
}

#[cfg(not(paired))]
const PATHS: [(&str, usize, Audit); 9] = [
    ("rust", 0, Audit::Structural),
    ("ordered", 0, Audit::Structural),
    ("direct", 0, Audit::Structural),
    ("launch1", 1, Audit::Structural),
    ("launch2", 2, Audit::Structural),
    ("launch4", 4, Audit::Structural),
    ("launch8", 8, Audit::Structural),
    ("replay1", 1, Audit::Replay),
    ("replay4", 4, Audit::Replay),
];

fn case<const K: u8>(label: &str, task: Task) {
    let abi = if cfg!(windows) {
        Abi::Windows
    } else {
        Abi::SystemV
    };
    let code = Index::bind(task, abi).unwrap();
    let pool = Parallel::bind(&code, 0).unwrap();
    #[cfg(paired)]
    let original = emperor_before::Parallel::bind(&code, 0).unwrap();
    #[cfg(paired)]
    let sizes = [
        64usize, 16384, 32767, 32768, 49151, 49152, 65535, 65536, 98304, 262144, 4194304,
    ];
    #[cfg(not(paired))]
    let sizes = [64usize, 16 * 1024, 256 * 1024, 4 * 1024 * 1024];
    for n in sizes {
        let mut g = 93913u32;
        let data: Vec<_> = (0..n)
            .map(|i| {
                g = g.wrapping_mul(1664525).wrapping_add(1013904223);
                if i % 73 < 2 {
                    match K {
                        0 => 10,
                        1 => [31, 139][i % 2],
                        _ => [1, 0][i % 2],
                    }
                } else {
                    (g >> 24) as u8
                }
            })
            .collect();
        let mut expected = vec![u32::MAX; n];
        let reference = specialized::<K, false>(&data, &mut expected);
        let mut scratch = vec![0; n];
        let mut out = vec![0; n];
        #[cfg(paired)]
        for round in 0..=10 {
            for workers in [1, 2, 4, 8, 32] {
                for audit in [Audit::Structural, Audit::Replay] {
                    let prior_audit = match audit {
                        Audit::Structural => emperor_before::Audit::Structural,
                        Audit::Replay => emperor_before::Audit::Replay,
                    };
                    let mut measure = |before: bool| {
                        scratch.fill(0);
                        out.fill(u32::MAX);
                        let start = Instant::now();
                        let answer = if before {
                            keep(&original)
                                .positions(
                                    keep(&data),
                                    workers,
                                    prior_audit,
                                    keep(&mut scratch),
                                    keep(&mut out),
                                )
                                .unwrap()
                        } else {
                            keep(&pool)
                                .positions(
                                    keep(&data),
                                    workers,
                                    audit,
                                    keep(&mut scratch),
                                    keep(&mut out),
                                )
                                .unwrap()
                        };
                        let elapsed = start.elapsed().as_nanos();
                        assert_eq!(answer, reference);
                        assert_eq!(out, expected);
                        elapsed
                    };
                    let before_first = round % 2 == 0;
                    let first = measure(before_first);
                    let second = measure(!before_first);
                    if round != 0 {
                        let (before, after) = if before_first {
                            (first, second)
                        } else {
                            (second, first)
                        };
                        println!(
                            "{label},{n},{workers},{audit:?},{round},{before_first},{before},{after},{}",
                            reference.packed()
                        );
                    }
                }
            }
        }
        #[cfg(not(paired))]
        for round in 0..=PATHS.len() {
            for order in 0..PATHS.len() {
                let path = (round + order) % PATHS.len();
                let (name, w, mode) = PATHS[path];
                out.fill(u32::MAX);
                let repetitions = if w == 0 { (65536 / n).max(1) } else { 1 };
                let mut answer = reference;
                let begin = Instant::now();
                for _ in 0..repetitions {
                    answer = keep(match path {
                        0 => specialized::<K, false>(keep(&data), keep(&mut out)),
                        1 => specialized::<K, true>(keep(&data), keep(&mut out)),
                        2 => keep(&code)
                            .positions(0, keep(&data), keep(&mut out))
                            .unwrap(),
                        _ => keep(&pool)
                            .positions(keep(&data), w, mode, keep(&mut scratch), keep(&mut out))
                            .unwrap(),
                    });
                    keep(&out);
                }
                let ns = begin.elapsed().as_nanos();
                assert_eq!(answer, reference);
                assert_eq!(out, expected);
                if round > 0 {
                    println!(
                        "{label},{n},{round},{order},{name},{repetitions},{ns},{}",
                        answer.packed()
                    );
                }
            }
        }
    }
}
fn main() {
    #[cfg(paired)]
    println!("case,size,workers,audit,round,before_first,before_ns,after_ns,result");
    #[cfg(not(paired))]
    println!("case,size,round,order,path,calls,ns,result");
    case::<0>("lines", Task::Lines);
    case::<1>("gzip", Task::Gzip);
    case::<2>("pixel", Task::Pixel);
}
