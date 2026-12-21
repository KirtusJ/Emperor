use super::*;
use std::{println, vec, vec::Vec};

const TASKS: [Task; 3] = [Task::Lines, Task::Gzip, Task::Pixel];
const CPUS: [Abi; 2] = [Abi::SystemV, Abi::Windows];

// Oracle in terms of the data format. No embedded FT01 table or instruction.
fn step(task: Task, s: u8, x: u8) -> (u8, bool) {
    match task {
        Task::Lines => (0, x == 10),
        Task::Gzip => (u8::from(x == 31), s == 1 && x == 139),
        Task::Pixel => (u8::from(x & 9 != 0), s == 0 && x & 9 != 0),
    }
}
fn seeds(task: Task) -> u8 {
    if task == Task::Lines {
        1
    } else {
        2
    }
}

#[test]
fn adjacent_pairs_and_every_short_capacity() {
    let mut calls = 0;
    for task in TASKS {
        for cpu in CPUS {
            let bound = Index::bind(task, cpu).unwrap();
            for seed in 0..seeds(task) {
                for x in 0..=255u8 {
                    let (t, a) = step(task, seed, x);
                    for y in 0..=255u8 {
                        let (state, b) = step(task, t, y);
                        let count = u32::from(a) + u32::from(b);
                        for cap in 0..=3 {
                            let init = [19, 101, 202, 303, 91];
                            let mut slots = init;
                            let out = bound
                                .positions(seed, &[x, y], &mut slots[1..1 + cap])
                                .unwrap();
                            let mut wanted = init;
                            if (cap as u32) < count {
                                assert_eq!(out, Decision::Short { needed: count });
                            } else {
                                assert_eq!(out, Decision::Written(Outcome { count, state }));
                                if a {
                                    wanted[1] = 0
                                }
                                if b {
                                    wanted[1 + usize::from(a)] = 1
                                }
                            }
                            assert_eq!(slots, wanted);
                            calls += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(calls, 2_621_440);
    println!("two-byte window calls {calls}");
}

fn expected(task: Task, seed: u8, b: &[u8]) -> (u8, Vec<u32>) {
    let mut state = seed;
    let mut ids = Vec::new();
    for (i, &x) in b.iter().enumerate() {
        let (s, event) = step(task, state, x);
        if event {
            ids.push(i as u32);
        }
        state = s;
    }
    (state, ids)
}

#[test]
fn chunks_preserve_absolute_offsets() {
    let x = [
        0, 10, 10, 8, 1, 31, 139, 31, 31, 139, 1, 2, 10, 139, 9, 10, 0, 255, 31,
    ];
    for task in TASKS {
        for cpu in CPUS {
            let bound = Index::bind(task, cpu).unwrap();
            for seed in 0..seeds(task) {
                let want = expected(task, seed, &x);
                for k in 0..=x.len() {
                    for m in k..=x.len() {
                        let mut state = seed;
                        let mut all = Vec::new();
                        for (off, data) in [(0, &x[..k]), (k, &x[k..m]), (m, &x[m..])] {
                            let before = [u32::MAX; 22];
                            let mut out = before;
                            let Decision::Written(v) =
                                bound.compare(state, data, &before, &mut out).unwrap()
                            else {
                                panic!()
                            };
                            all.extend(out[..v.count as usize].iter().map(|i| i + off as u32));
                            state = v.state;
                        }
                        assert_eq!((state, all), want);
                    }
                }
            }
            assert_eq!(
                bound.positions(seeds(task), &[], &mut []),
                Err(Problem::State)
            );
            assert_eq!(
                bound.compare(0, &[], &[9], &mut [8]),
                Err(Problem::Snapshot)
            );
        }
    }
}

#[test]
fn long_dense_sparse_and_alignment() {
    let mut prng = 0xe30d_c46au32;
    for task in TASKS {
        for cpu in CPUS {
            let bound = Index::bind(task, cpu).unwrap();
            let source = check(cpu, bound.evidence.source().image()).unwrap();
            let typed = scatter::check(&source, bound.evidence.image()).unwrap();
            for width in [
                0, 1, 7, 8, 15, 16, 31, 32, 63, 64, 4095, 4096, 4097, 65535, 65536, 65537, 131073,
            ] {
                for case in 0..3 {
                    let mut data = vec![0; width + 64];
                    for (i, v) in data.iter_mut().enumerate() {
                        prng = prng.wrapping_mul(1664525).wrapping_add(1013904223);
                        *v = match (case, task) {
                            (0, _) => 0,
                            (1, Task::Lines) => 10,
                            (1, Task::Pixel) => [9, 2][i % 2],
                            (1, Task::Gzip) => [31, 139][i % 2],
                            _ => (prng >> 24) as u8,
                        };
                    }
                    let off = prng as usize % 64;
                    let shift = 1 + off % 16;
                    let input = &data[off..off + width];
                    let (state, events) = expected(task, 0, input);
                    for cap in [
                        0,
                        events.len().saturating_sub(1),
                        events.len(),
                        events.len() + 1,
                    ] {
                        let n = events.len();
                        let mut slots = vec![0xa0fc_930b; cap + shift + 16];
                        let saved = slots.clone();
                        let mut mirror = slots.clone();
                        let r = bound
                            .compare(
                                0,
                                input,
                                &saved[shift..shift + cap],
                                &mut slots[shift..shift + cap],
                            )
                            .unwrap();
                        let model = typed
                            .model(input, 0, &mut mirror[shift..shift + cap])
                            .unwrap();
                        assert_eq!((r, &slots), (model, &mirror));
                        assert_eq!(&slots[..shift], &saved[..shift]);
                        if cap < n {
                            assert_eq!(r, Decision::Short { needed: n as u32 });
                            assert_eq!(slots, saved);
                        } else {
                            assert_eq!(
                                r,
                                Decision::Written(Outcome {
                                    count: n as u32,
                                    state
                                })
                            );
                            assert_eq!(slots[shift..shift + n], events);
                            assert_eq!(&slots[shift + n..], &saved[shift + n..]);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn same_count_is_insufficient() {
    let e = Index::bind(Task::Gzip, Abi::Windows).unwrap();
    let t = e.evidence();
    let before = [44, 88, 171, 9000];
    let mut after = before;
    let input = [31, 139, 31, 139, 31];
    let (word, _) = e.submit(0, &input, &mut after).unwrap();
    assert_eq!(after, [1, 3, 171, 9000]);
    for i in 0..4 {
        let mut damaged = after;
        damaged[i] ^= 2;
        assert_eq!(
            t.observe(0, &input, &before, &damaged, word),
            Err(proof::Error::Slot(i))
        )
    }
    for i in 0..64 {
        assert!(t
            .observe(0, &input, &before, &after, word ^ (1 << i))
            .is_err())
    }
    let mut cut = [98];
    let (need, _) = e.submit(0, &input, &mut cut).unwrap();
    assert_eq!(need, (1 << 63) | 2);
    assert_eq!(cut, [98]);
    assert!(t.observe(0, &input, &[98], &[1], need).is_err());
    assert!(t.observe(0, &input, &[98], &[], need).is_err());
    assert!(t.observe(0, &input, &[98], &[98], need ^ 1).is_err());
    assert!(t
        .observe(0, &input, &[98], &[98], need ^ (1 << 63))
        .is_err());
}

#[test]
fn binding_is_exact() {
    let mut flips = 0;
    for task in TASKS {
        for cpu in CPUS {
            let index = Index::bind(task, cpu).unwrap();
            let src = index.evidence.source();
            let img = index.evidence.image();
            let typed = check(cpu, src.image()).unwrap();
            let cert = fold::prove(src.abi(), src.image(), src.table()).unwrap();
            let challenge = |x: &[u8]| {
                let prior =
                    fold::check(src.abi(), src.image(), src.table(), cert.as_bytes()).unwrap();
                assert!(proof::transfer(prior, x).is_err());
                assert!(scatter::check(&typed, x).is_err());
            };
            for k in 0..img.len() {
                challenge(&img[..k])
            }
            let mut sample = img.to_vec();
            for i in 0..sample.len() {
                for bit in 0..8 {
                    sample[i] ^= 1 << bit;
                    challenge(&sample);
                    flips += 1;
                    sample[i] ^= 1 << bit;
                }
            }
            sample.push(0);
            challenge(&sample);
            for other in TASKS {
                for a in CPUS {
                    if (other, a) != (task, cpu) {
                        let other = Index::bind(other, a).unwrap();
                        challenge(other.evidence.image());
                    }
                }
            }
        }
    }
    println!("fixed-source single-bit refusals per checker {flips}");
    assert_eq!(flips, 7304);
}
