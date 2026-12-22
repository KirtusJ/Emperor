use super::*;
use crate::{memory, Profile};
use std::cell::RefCell;
use std::sync::{mpsc, Barrier};
use std::thread;
use std::time::Duration;

type Pause = (mpsc::SyncSender<()>, mpsc::Receiver<()>);

thread_local! {
    static PAUSE: RefCell<Option<Pause>> = const { RefCell::new(None) };
}

pub(super) fn before_refund() {
    if let Some((tx, rx)) = PAUSE.take() {
        tx.send(()).unwrap();
        rx.recv_timeout(Duration::from_secs(20)).unwrap();
    }
}

const PAIR: &[u8] =
    b"FT01\x01\x0c\0\0\x0d\x01\0\xff\0\0\x09\0\0\x0a\0\x01\x0c\0\0\x0d\x01\0\xff\0\0";
#[cfg(target_os = "windows")]
const IMAGE: &[u8] = include_bytes!("../../../examples/mask-windows.bin");
#[cfg(target_os = "linux")]
const IMAGE: &[u8] = include_bytes!("../../../examples/mask-sysv.bin");

fn image(bytes: &[u8]) -> Candidate<'_> {
    Candidate {
        profile: Profile::Ef01,
        image: bytes,
        certificate: match ABI {
            splendida::fold::Abi::Windows => b"SF01\x02\x01\0\xff",
            splendida::fold::Abi::SystemV => b"SF01\x01\x01\0\xff",
        },
    }
}
fn cells() -> Vec<u16> {
    (0..512)
        .map(|i| {
            if i % 256 == 13 {
                256
            } else {
                u16::from(i == 266)
            }
        })
        .collect()
}
fn open(cap: usize) -> Exchange {
    let mut e = Exchange::new(PAIR, &cells(), cap).unwrap();
    // SAFETY: only reviewed local fixtures and public byte strings.
    unsafe { e.allow_native() };
    e
}

#[test]
fn no_hidden_permission_and_no_borrow_of_proposals() {
    let mut policy = PAIR.to_vec();
    let mut dense = cells();
    let mut e = Exchange::new(&policy, &dense, 2).unwrap();
    policy.fill(0);
    dense.fill(0);
    assert_eq!(
        e.begin(PAIR).unwrap().native(image(IMAGE)).unwrap_err(),
        Error::NativeDisabled
    );
    assert_eq!((e.used(), e.images()), (1, 0));
    assert!(matches!(
        e.begin(PAIR).unwrap().data(&dense),
        Err(Error::Report(_))
    ));
    // SAFETY: known fixture, unchanged private executable mappings.
    unsafe { e.allow_native() };
    let mut r = e.subscribe().unwrap();
    r.push(0, b"\r").unwrap();
    let ready = {
        let mut table = PAIR.to_vec();
        let mut bytes = IMAGE.to_vec();
        let ready = e.begin(&table).unwrap().native(image(&bytes)).unwrap();
        table.fill(0);
        bytes.fill(0);
        ready
    };
    let new = ready.publish().unwrap();
    assert_eq!(r.kind(), Kind::Data);
    assert_eq!(r.follow(new).unwrap().state, 1);
    assert_eq!(r.kind(), Kind::Native);
    assert_eq!(r.push(1, b"\n\r").unwrap().count, 1);
    let ready = e.begin(PAIR).unwrap().data(&cells()).unwrap();
    r.follow(ready.publish().unwrap()).unwrap();
    assert_eq!(r.push(3, b"\n").unwrap().count, 2);
    assert_eq!((e.used(), e.images()), (1, 0));
    drop(r);
    e.close().unwrap();
}

#[test]
fn last_release_is_not_reclaimable_at_strong_count_zero() {
    let e = open(2);
    e.begin(PAIR)
        .unwrap()
        .native(image(IMAGE))
        .unwrap()
        .publish()
        .unwrap();
    let weak = Arc::downgrade(&e.snapshot().unwrap());
    let old = e.subscribe().unwrap();
    e.begin(PAIR)
        .unwrap()
        .data(&cells())
        .unwrap()
        .publish()
        .unwrap();
    assert_eq!((e.used(), e.images()), (2, 1));
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (resume_tx, resume_rx) = mpsc::sync_channel(1);
    thread::scope(|s| {
        s.spawn(move || {
            PAUSE.set(Some((entered_tx, resume_rx)));
            drop(old);
        });
        entered_rx.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(weak.upgrade().is_none());
        // Text and policy have already dropped. The version charge is the
        // last field and remains outstanding until it explicitly refunds.
        assert_eq!((e.used(), e.images()), (2, 0));
        assert_eq!(
            e.begin(PAIR).unwrap().data(&cells()).unwrap_err(),
            Error::Capacity
        );
        resume_tx.send(()).unwrap();
    });
    assert_eq!(e.used(), 1);
    drop(e.begin(PAIR).unwrap().data(&cells()).unwrap());
    e.close().unwrap();
}

#[test]
fn an_install_fault_rolls_back_and_a_release_fault_quarantines() {
    let e = open(3);
    for problem in [Error::Allocation, Error::Protection, Error::Changed] {
        memory::fail_once(problem);
        assert_eq!(
            e.begin(PAIR).unwrap().native(image(IMAGE)).unwrap_err(),
            problem
        );
        assert_eq!((e.generation(), e.used(), e.images()), (Ok(0), 1, 0));
    }
    let stale = e.begin(PAIR).unwrap().native(image(IMAGE)).unwrap();
    let ready = e.begin(PAIR).unwrap().data(&cells()).unwrap();
    memory::fail_once(Error::Release);
    drop(stale);
    assert!(e.release_failed());
    assert_eq!(ready.publish(), Err(Error::Release));
    assert_eq!(e.begin(PAIR).unwrap_err(), Error::Release);
    assert_eq!(e.generation(), Ok(0));
    assert_eq!(e.close(), Err(Error::Release));
}

#[test]
fn retirement_error_cannot_undo_a_visible_publication() {
    let e = open(2);
    e.begin(PAIR)
        .unwrap()
        .native(image(IMAGE))
        .unwrap()
        .publish()
        .unwrap();
    let pending = e.begin(PAIR).unwrap().data(&cells()).unwrap();
    memory::fail_once(Error::Release);
    assert_eq!(pending.publish(), Ok(2));
    assert!(e.release_failed());
    assert_eq!(e.generation(), Ok(2));
    assert_eq!(e.close(), Err(Error::Release));
}

#[test]
fn racing_backends_cannot_both_win() {
    let e = open(3);
    let mut r = e.subscribe().unwrap();
    let b = Barrier::new(2);
    for i in 0..128u64 {
        let native = e.begin(PAIR).unwrap().native(image(IMAGE)).unwrap();
        let data = e.begin(PAIR).unwrap().data(&cells()).unwrap();
        assert_eq!(e.used(), 3);
        let (a, c) = thread::scope(|s| {
            let t = s.spawn(|| {
                b.wait();
                native.publish()
            });
            b.wait();
            (t.join().unwrap(), data.publish())
        });
        let stale = Err(Error::Stale {
            expected: i,
            current: i + 1,
        });
        assert!((a == Ok(i + 1) && c == stale) || (a == stale && c == Ok(i + 1)));
        assert_eq!(e.used(), 2);
        let progress = r.progress();
        assert_eq!(r.follow(i), stale.map(|_| progress));
        assert_eq!(r.progress(), progress);
        r.follow(i + 1).unwrap();
        assert_eq!(e.used(), 1);
        let p = r.push(i * 2, b"\n\r").unwrap();
        assert_eq!((p.offset, p.count, p.state), ((i + 1) * 2, i, 1));
    }
    drop(r);
    e.close().unwrap();
}
