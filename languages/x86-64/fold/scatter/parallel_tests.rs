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
                for n in 1..=5 {
                    let data = [139, 31].repeat(n * 61 + k);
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
