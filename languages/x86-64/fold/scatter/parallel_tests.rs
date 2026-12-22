use super::*;
use emperor_index::{Abi, Task};

fn programs() -> impl Iterator<Item = (Task, Index, u8)> {
    [Abi::SystemV, Abi::Windows].into_iter().flat_map(|a| {
        [Task::Lines, Task::Gzip, Task::Pixel]
            .into_iter()
            .flat_map(move |task| {
                (0..if task == Task::Lines { 1 } else { 2 })
                    .map(move |start| (task, Index::bind(task, a).unwrap(), start))
            })
    })
}

#[test]
fn uneven_seams_capacity_and_guard_slots() {
    let mut trials = 0;
    for (task, index, seed) in programs() {
        let plan = Parallel::bind(&index, seed).unwrap();
        for n in [0, 1, 2, 7, 19, 1025, 65539] {
            let data: Vec<u8> = (0..n)
                .map(|i| [139, 31, 139, 31, 31, 139, 10, 8, 9, 0, 10][i % 11])
                .collect();
            let mut want = vec![0x1234; n + 2];
            let r = index.positions(seed, &data, &mut want[1..=n]).unwrap();
            let Decision::Written(Outcome { count, .. }) = r else {
                panic!()
            };
            let mut scratch = vec![41; n + 2];
            for workers in [1, 2, 5, 8] {
                for audit in [Audit::Replay, Audit::Structural] {
                    let mut out = vec![0x1234; n + 2];
                    assert_eq!(
                        plan.positions(
                            &data,
                            workers,
                            audit,
                            &mut scratch[1..=n],
                            &mut out[1..1 + count as usize]
                        ),
                        Ok(r)
                    );
                    assert_eq!(out, want, "{task:?} {seed} {n} {workers}");
                    assert_eq!((scratch[0], scratch[n + 1]), (41, 41));
                    trials += 1;
                    if count > 0 {
                        out.fill(13);
                        assert_eq!(
                            plan.positions(
                                &data,
                                workers,
                                audit,
                                &mut scratch[1..=n],
                                &mut out[..count as usize - 1]
                            ),
                            Ok(Decision::Short { needed: count })
                        );
                        assert!(out.iter().all(|x| *x == 13));
                        assert_eq!((scratch[0], scratch[n + 1]), (41, 41));
                        trials += 1;
                    }
                }
            }
        }
    }
    println!("serial vs parallel {trials} comparisons");
}

#[test]
fn prepending_zeros_translates_exact_positions_from_zero() {
    for (_, index, seed) in programs().filter(|(_, _, s)| *s == 0) {
        let plan = Parallel::bind(&index, seed).unwrap();
        let data = [9, 9, 31, 139, 10, 0, 8, 1, 0, 0, 1, 31, 139, 31, 139, 10].repeat(11);
        let mut reference = vec![0; data.len()];
        let a = plan
            .collect(&data, 3, Audit::Replay, &mut reference)
            .unwrap();
        for prefix in [1, 2, 24, 25, 26, 87, 88, 89] {
            let mut shifted = vec![0; prefix];
            shifted.extend(&data);
            let mut result = vec![0; shifted.len()];
            let b = plan
                .collect(&shifted, 7, Audit::Structural, &mut result)
                .unwrap();
            assert_eq!(a, b);
            for i in 0..a.count as usize {
                assert_eq!(result[i], reference[i] + prefix as u32)
            }
        }
    }
}

#[test]
fn publication_requires_every_worker_and_exact_count() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let index = Index::bind(Task::Lines, Abi::SystemV).unwrap();
    let plan = Parallel::bind(&index, 0).unwrap();
    let input = b"\nX\nY\nZ\nA\nB\nC";
    let mut scratch = [0; 12];
    for kind in 0..10 {
        if kind == 9 && !cfg!(panic = "unwind") {
            continue;
        }
        let mut out = [0x1234; 12];
        let done = AtomicUsize::new(0);
        let r = plan.gather(
            input,
            3,
            Audit::Replay,
            &mut scratch,
            |k, seed, part, slots| {
                let mut r = index.positions(seed, part, slots).unwrap();
                if k != 1 {
                    done.fetch_add(1, Ordering::Relaxed);
                    return Ok(r);
                }
                match kind {
                    0 => r = Decision::Short { needed: 5 },
                    1 => r = Decision::Written(Outcome { state: 0, count: 5 }),
                    2 => slots[0] = 1, // in range and ordered but wrong
                    3 => slots[2] = 9, // unused suffix
                    4 => r = Decision::Written(Outcome { state: 1, count: 2 }),
                    5 => r = Decision::Written(Outcome { state: 0, count: 1 }),
                    6 => slots[0] = u32::MAX,
                    7 => return Err(Error::Position),
                    8 => slots.swap(0, 1),
                    _ => panic!("worker failure"),
                }
                Ok(r)
            },
        );
        assert!(publish(r, &scratch, &mut out).is_err());
        assert_eq!(out, [0x1234; 12]);
        assert_eq!(done.load(Ordering::Relaxed), 2);
    }
    // The structural path must not be advertised as independent correctness.
    let mut slot = [9; 4];
    let r = plan
        .gather(b"\nX\nY", 1, Audit::Structural, &mut slot, |_, _, _, s| {
            s[..2].copy_from_slice(&[1, 2]);
            Ok(Decision::Written(Outcome { state: 0, count: 2 }))
        })
        .unwrap();
    assert_eq!((r.count, slot[0]), (2, 1));
    for wrong in [[0, 4], [1, 1], [3, 2], [0, u32::MAX]] {
        let r = plan.gather(b"\nX\nY", 1, Audit::Structural, &mut slot, |_, _, _, s| {
            s[..2].copy_from_slice(&wrong);
            Ok(Decision::Written(Outcome { state: 0, count: 2 }))
        });
        assert_eq!(r, Err(Error::Position));
    }
}

#[test]
fn early_refusal_keeps_destination() {
    let index = Index::bind(Task::Lines, Abi::Windows).unwrap();
    let plan = Parallel::bind(&index, 0).unwrap();
    assert!(matches!(
        Parallel::bind(&index, 1),
        Err(Error::Cut(CutError::State))
    ));
    let mut out = [13; 8];
    for (w, expected) in [
        (0, Error::Workers),
        (1, Error::Scratch),
        (33, Error::Workers),
    ] {
        assert_eq!(
            plan.positions(b"a\n", w, Audit::Structural, &mut [0], &mut out),
            Err(expected)
        );
        assert_eq!(out, [13; 8])
    }
}

#[test]
fn all_small_compactions_and_a_reverse_order_counterexample() {
    for n in 0..=12 {
        for w in 1..=5 {
            let q = n / w;
            let r = n % w;
            let cases = (q + 2usize).pow(r as u32) * (q + 1).pow((w - r) as u32);
            for mut id in 0..cases {
                let mut table = vec![];
                let mut want = vec![];
                let mut memory = vec![u32::MAX; n];
                for i in 0..w {
                    let base = i * q + i.min(r);
                    let len = q + usize::from(i < r);
                    let used = id % (len + 1);
                    id /= len + 1;
                    table.push(Piece { base, len, used });
                    for (j, x) in memory[base..base + used].iter_mut().enumerate() {
                        *x = (base + j) as u32;
                        want.push(*x);
                    }
                }
                let m = compact(&table, &mut memory).unwrap();
                assert_eq!(m as usize, want.len());
                assert_eq!(&memory[..want.len()], &want);
            }
        }
    }
    let mut bad = [0, 0, 2, 0, 4, 5];
    bad.copy_within(4..6, 1);
    bad.copy_within(2..3, 0);
    assert_ne!(bad[..3], [2, 4, 5]);
}

#[test]
fn independent_callers_share_only_immutable_facts() {
    let index = Index::bind(Task::Gzip, Abi::SystemV).unwrap();
    let plan = Parallel::bind(&index, 1).unwrap();
    thread::scope(|s| {
        for k in 0..6 {
            let p = &plan;
            s.spawn(move || {
                for pairs in [61, 122, 183, 244, 305, 2 * REPLAY_BYTES] {
                    let data = [139, 31].repeat(pairs + k);
                    let mut scratch = vec![0; data.len()];
                    let r = p.collect(&data, 4, Audit::Replay, &mut scratch).unwrap();
                    assert_eq!(r.state, 1);
                    assert_eq!(r.count as usize, data.len() / 2);
                    for i in 0..r.count as usize {
                        assert_eq!(scratch[i], (2 * i) as u32)
                    }
                }
            });
        }
    });
}

#[test]
fn scheduling_preserves_each_logical_piece_and_uses_the_caller() {
    use std::{collections::HashSet, sync::Mutex};
    let index = Index::bind(Task::Gzip, Abi::Windows).unwrap();
    let plan = Parallel::bind(&index, 1).unwrap();
    let b = REPLAY_BYTES;
    for (n, workers, audit, threads) in [
        (1, 32, Audit::Replay, 1),
        (2 * b - 1, 7, Audit::Replay, 1),
        (2 * b, 7, Audit::Replay, 2),
        (2 * b + 1, 7, Audit::Replay, 2),
        (2 * STRUCTURAL_BYTES - 1, 7, Audit::Structural, 1),
        (2 * STRUCTURAL_BYTES, 7, Audit::Structural, 2),
        (2 * STRUCTURAL_BYTES + 1, 7, Audit::Structural, 2),
        (3 * b + 1, 4, Audit::Replay, 2),
        (3 * b + 1, 7, Audit::Replay, 3),
        (8 * b, 1, Audit::Replay, 1),
        (32 * b + 1, 32, Audit::Replay, 32),
    ] {
        let data = (0..n).map(|i| [139, 31][i % 2]).collect::<Vec<_>>();
        let w = n.min(workers);
        let mut scratch = vec![42; n + 2];
        let seen = Mutex::new(vec![None; w]);
        let answer = plan
            .gather(
                &data,
                workers,
                audit,
                &mut scratch[1..],
                |k, seed, chunk, slots| {
                    let base = k * (n / w) + k.min(n % w);
                    let len = n / w + usize::from(k < n % w);
                    assert_eq!(seed, u8::from(base % 2 == 0));
                    assert_eq!(chunk.as_ptr(), data[base..].as_ptr());
                    assert_eq!((chunk.len(), slots.len()), (len, len));
                    assert!(slots.iter().all(|x| *x == u32::MAX));
                    assert!(seen.lock().unwrap()[k]
                        .replace(thread::current().id())
                        .is_none());
                    index.positions(seed, chunk, slots).map_err(Error::Native)
                },
            )
            .unwrap();
        let ids: Vec<_> = seen
            .into_inner()
            .unwrap()
            .into_iter()
            .map(Option::unwrap)
            .collect();
        assert_eq!(ids[w - 1], thread::current().id());
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), threads);
        assert_eq!(answer.state, u8::from(n % 2 == 0));
        assert_eq!(answer.count as usize, n.div_ceil(2));
        assert_eq!((scratch[0], scratch[n + 1]), (42, 42));
        for (i, &x) in scratch[1..=answer.count as usize].iter().enumerate() {
            assert_eq!(x as usize, 2 * i);
        }
    }
}

#[test]
fn grouped_failures_keep_source_order_and_do_not_publish() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let index = Index::bind(Task::Lines, Abi::SystemV).unwrap();
    let plan = Parallel::bind(&index, 0).unwrap();
    // Two spawned groups (0..3, 3..6) and the caller (6..8).
    let n = 3 * REPLAY_BYTES + 1;
    let input = vec![b'x'; n];
    let mut scratch = vec![0; n];
    for (bad, expected) in [
        (1, Error::Position),
        (4, Error::Suffix),
        (6, Error::Replay),
        (1, Error::Panicked),
        (6, Error::Panicked),
    ] {
        if expected == Error::Panicked && !cfg!(panic = "unwind") {
            continue;
        }
        let visits = [const { AtomicUsize::new(0) }; 8];
        let ready = plan.gather(
            &input,
            8,
            Audit::Replay,
            &mut scratch,
            |k, seed, data, slots| {
                visits[k].fetch_add(1, Ordering::Relaxed);
                let answer = index.positions(seed, data, slots).unwrap();
                if k == bad {
                    match expected {
                        Error::Panicked => panic!("piece failed"),
                        Error::Suffix => slots[0] = 0,
                        Error::Replay => {
                            slots[0] = 0;
                            return Ok(Decision::Written(Outcome { state: 0, count: 1 }));
                        }
                        _ => return Err(Error::Position),
                    }
                } else if k > bad {
                    return Err(Error::Count);
                }
                Ok(answer)
            },
        );
        let mut out = [17; 3];
        assert_eq!(publish(ready, &scratch, &mut out), Err(expected));
        assert_eq!(out, [17; 3]);
        assert!(visits.iter().all(|n| n.load(Ordering::Relaxed) == 1));
    }
}
