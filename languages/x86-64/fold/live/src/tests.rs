use super::*;
use std::sync::Barrier;
use std::thread;
const POLICY: &[u8] =
    b"FT01\x01\x0c\0\0\x0d\x01\0\xff\0\0\x09\0\0\x0a\0\x01\x0c\0\0\x0d\x01\0\xff\0\0";

#[cfg(target_os = "windows")]
const IMAGES: [&[u8]; 3] = [
    include_bytes!("../../examples/pair-windows.bin"),
    include_bytes!("../../examples/mask-windows.bin"),
    include_bytes!("../../examples/lost-carry-windows.bin"),
];
#[cfg(target_os = "linux")]
const IMAGES: [&[u8]; 3] = [
    include_bytes!("../../examples/pair-sysv.bin"),
    include_bytes!("../../examples/mask-sysv.bin"),
    include_bytes!("../../examples/lost-carry-sysv.bin"),
];
fn maps(idx: usize) -> &'static [u8] {
    match (ABI, idx == 1) {
        (fold::Abi::SystemV, false) => b"SF01\x01\x01\x00\x01",
        (fold::Abi::SystemV, true) => b"SF01\x01\x01\x00\xff",
        (fold::Abi::Windows, false) => b"SF01\x02\x01\x00\x01",
        (fold::Abi::Windows, true) => b"SF01\x02\x01\x00\xff",
    }
}
fn candidate(i: usize) -> Candidate<'static> {
    Candidate {
        profile: Profile::Ef01,
        image: IMAGES[i],
        certificate: maps(i),
    }
}
fn open(cap: usize) -> Slot<'static> {
    // SAFETY: local tests use only the reviewed fixtures and unshared input.
    unsafe { Slot::open(POLICY, candidate(0), cap) }.unwrap()
}

#[test]
fn explicit_shutdown_observes_the_last_mapping() {
    assert_eq!(open(2).close(), Ok(()));
    assert_eq!(Catalog::from(open(2)).close(), Ok(()));
    let slot = open(2);
    memory::fail_once(Error::Release);
    assert_eq!(slot.close(), Err(Error::Release));
    let catalog = Catalog::from(open(2));
    memory::fail_once(Error::Release);
    assert_eq!(catalog.close(), Err(Error::Release));
}

#[test]
fn failed_preparation_refunds_capacity_and_preserves_a_pending_pair() {
    for failure in [Error::Allocation, Error::Protection, Error::Changed] {
        let slot = open(2);
        let mut cursor = slot.stream().unwrap();
        cursor.push(0, b"\r").unwrap();
        memory::fail_once(failure);
        assert_eq!(
            slot.begin().unwrap().prepare(candidate(1)).unwrap_err(),
            failure
        );
        assert_eq!((slot.live_images(), slot.generation()), (1, Ok(0)));
        let p = cursor.push(1, b"\n\r").unwrap();
        assert_eq!((p.generation, p.count, p.state), (0, 1, 1));
        assert_eq!(
            slot.begin()
                .unwrap()
                .prepare(candidate(1))
                .unwrap()
                .publish(),
            Ok(1)
        );
        let p = cursor.push(3, b"\n").unwrap();
        assert_eq!((p.generation, p.count, p.state), (1, 2, 0));
        assert_eq!(slot.live_images(), 1);
    }
}

#[test]
fn release_failure_quarantines_the_budget_instead_of_claiming_rollback() {
    let slot = open(3);
    let mut stream = slot.stream().unwrap();
    stream.push(0, b"\r").unwrap();
    let ready = slot.begin().unwrap().prepare(candidate(1)).unwrap();
    memory::fail_once(Error::Release);
    assert_eq!(ready.publish(), Ok(1));
    assert!(slot.release_failed());
    assert_eq!(slot.live_images(), 2);
    assert_eq!(
        slot.begin().unwrap().prepare(candidate(0)).unwrap_err(),
        Error::Release
    );
    let p = stream.push(1, b"\n").unwrap();
    assert_eq!((p.generation, p.count, p.state), (1, 1, 0));

    let other = open(3);
    let pending = other.begin().unwrap().prepare(candidate(1)).unwrap();
    let canceled = other.begin().unwrap().prepare(candidate(1)).unwrap();
    memory::fail_once(Error::Release);
    drop(canceled);
    assert_eq!(pending.publish(), Err(Error::Release));
    assert_eq!(other.generation(), Ok(0));
}

#[test]
fn mapped_copy_and_abort() {
    let slot = open(2);
    let current = slot.snapshot().unwrap();
    assert!(current.text.rx());
    assert_ne!(current.text.image().as_ptr(), IMAGES[0].as_ptr());
    let mut staging = IMAGES[1].to_vec();
    let mut proof = maps(1).to_vec();
    let prepared = slot
        .begin()
        .unwrap()
        .prepare(Candidate {
            image: &staging,
            certificate: &proof,
            ..candidate(1)
        })
        .unwrap();
    staging.fill(0);
    proof.fill(0);
    assert_eq!(prepared.ready.text.image(), IMAGES[1]);
    assert!(prepared.ready.text.rx());
    assert_ne!(
        prepared.ready.text.image().as_ptr(),
        current.text.image().as_ptr()
    );
    assert_eq!(slot.live_images(), 2);
    assert_eq!(
        slot.begin().unwrap().prepare(candidate(1)).unwrap_err(),
        Error::Capacity
    );
    drop(prepared);
    assert_eq!(slot.generation(), Ok(0));
    assert_eq!(slot.live_images(), 1);
    let budget = Arc::clone(&slot.store.budget);
    drop(slot);
    assert_eq!(budget.live(), 1);
    drop(current);
    assert_eq!(budget.live(), 0);
    assert!(!budget.failed());
}
#[test]
fn refusal_does_not_destroy_the_running_program() {
    let slot = open(2);
    let mut cursor = slot.stream().unwrap();
    assert_eq!(cursor.push(0, b"a\r").unwrap().state, 1);
    let refusal = slot.begin().unwrap().prepare(candidate(2)).unwrap_err();
    assert!(matches!(
        refusal,
        Error::Claim(fold::Error::Step {
            state: 1,
            byte: 13,
            ..
        })
    ));
    let image = &IMAGES[0][..IMAGES[0].len() - 1];
    assert!(matches!(
        slot.begin().unwrap().prepare(Candidate {
            image,
            ..candidate(0)
        }),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        slot.begin().unwrap().prepare(Candidate {
            certificate: maps(1),
            ..candidate(0)
        }),
        Err(Error::Claim(_))
    ));
    assert_eq!(slot.generation(), Ok(0));
    assert_eq!(slot.live_images(), 1);
    assert_eq!(
        cursor.push(0, b"\n"),
        Err(Error::Report(stream::Failure::Position))
    );
    assert_eq!((cursor.offset(), cursor.state(), cursor.count()), (2, 1, 0));
    assert_eq!(
        cursor.push(2, b"\n").unwrap(),
        Progress {
            generation: 0,
            offset: 3,
            count: 1,
            state: 0
        }
    );
}

#[test]
fn a_parked_reader_finishes_on_retired_text() {
    let slot = open(4);
    let parked = Barrier::new(2);
    let resume = Barrier::new(2);
    let mut reader = slot.stream().unwrap();
    thread::scope(|s| {
        let r = s.spawn(|| {
            let hold = slot.snapshot().unwrap();
            parked.wait();
            resume.wait();
            reader.pinned(&hold, 0, b"\r").unwrap()
        });
        parked.wait();
        let winner = slot.begin().unwrap().prepare(candidate(1)).unwrap();
        let loser = slot.begin().unwrap().prepare(candidate(0)).unwrap();
        let observed = slot.store.current.try_write().is_ok();
        let commit = winner.publish();
        let stale = loser.publish();
        let held = slot.live_images();
        resume.wait();
        let outcome = r.join().unwrap();
        assert!(observed);
        assert_eq!(commit, Ok(1));
        assert_eq!(
            stale,
            Err(Error::Stale {
                expected: 0,
                current: 1
            })
        );
        assert_eq!(held, 2);
        assert_eq!(
            outcome,
            Progress {
                generation: 0,
                offset: 1,
                state: 1,
                count: 0
            }
        );
    });
    assert_eq!(slot.live_images(), 1);
    let empty = reader.push(1, b"").unwrap();
    assert_eq!(
        empty,
        Progress {
            generation: 1,
            offset: 1,
            state: 1,
            count: 0
        }
    );
    assert_eq!(reader.push(1, b"\n").unwrap().count, 1);
}

#[test]
fn two_writers_one_winner_and_no_wrap() {
    let slot = open(4);
    let step = Barrier::new(2);
    let publish = |i| {
        let p = slot.begin().unwrap().prepare(candidate(i)).unwrap();
        step.wait();
        p.publish()
    };
    let late = slot.begin().unwrap();
    let mut results = thread::scope(|s| {
        let worker = s.spawn(|| publish(0));
        [publish(1), worker.join().unwrap()]
    });
    results.sort_by_key(Result::is_err);
    assert_eq!(
        results,
        [
            Ok(1),
            Err(Error::Stale {
                expected: 0,
                current: 1
            })
        ]
    );
    assert!(matches!(
        late.prepare(candidate(0)),
        Err(Error::Stale { .. })
    ));
    assert_eq!(slot.live_images(), 1);
    let mut guard = slot.store.current.write().unwrap();
    Arc::get_mut(&mut guard).unwrap().generation = u64::MAX;
    drop(guard);
    assert_eq!(
        slot.begin().unwrap().prepare(candidate(0)).unwrap_err(),
        Error::Exhausted
    );
    assert_eq!(slot.generation(), Ok(u64::MAX));
    assert_eq!(slot.stream().unwrap().push(0, b"\r\n").unwrap().count, 1);
}
#[test]
fn readers_and_writers() {
    let slot = open(8);
    let ready = Barrier::new(5);
    thread::scope(|s| {
        for i in 0..4 {
            let reader = &slot;
            let barrier = &ready;
            s.spawn(move || {
                let mut c = reader.stream().unwrap();
                barrier.wait();
                let mut last = 0;
                for k in 0..4096u64 {
                    let n = (k + i) % 3;
                    let chunk: &[u8] = match n {
                        0 => b"\r",
                        1 => b"\n",
                        _ => b"\r\r\nX",
                    };
                    let v = c.push(c.offset(), chunk).unwrap();
                    assert!(v.generation >= last);
                    last = v.generation;
                }
            });
        }
        ready.wait();
        for i in 0..256 {
            let g = slot
                .begin()
                .unwrap()
                .prepare(candidate(1 - i % 2))
                .unwrap()
                .publish()
                .unwrap();
            assert_eq!(g, i as u64 + 1);
        }
    });
    assert_eq!(slot.live_images(), 1);
    assert!(!slot.release_failed());
}
