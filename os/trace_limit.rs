//! Slot reservation for the write diagnostic, independent of the plugin ABI.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const LIMIT: usize = 200_000;

// A rejected reservation leaves the counter unchanged. The count only
// allocates slots and carries no other data between callbacks.
pub(crate) fn reserve(count: &AtomicUsize) -> bool {
    count
        .try_update(Relaxed, Relaxed, |n| (n < LIMIT).then(|| n + 1))
        .is_ok()
}

#[test]
fn trace_limit_stays_closed() {
    let count = AtomicUsize::new(0);
    for _ in 0..LIMIT {
        assert!(reserve(&count));
    }
    for _ in 0..1024 {
        assert!(!reserve(&count));
    }
    assert_eq!(count.load(Relaxed), LIMIT);
    let max = AtomicUsize::new(usize::MAX);
    assert!(!reserve(&max));
    assert_eq!(max.load(Relaxed), usize::MAX);
}

#[test]
fn only_one_callback_receives_the_last_slot() {
    let count = AtomicUsize::new(LIMIT - 1);
    std::thread::scope(|scope| {
        let other = scope.spawn(|| reserve(&count));
        assert_ne!(reserve(&count), other.join().unwrap());
    });
    assert_eq!(count.load(Relaxed), LIMIT);
}
