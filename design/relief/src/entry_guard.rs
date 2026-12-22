use core::sync::atomic::{AtomicBool, Ordering};

// The private field keeps construction here. The token cannot be copied.
pub(crate) struct Claim(());

/// One claim per loaded guest image. Dropping the token never resets the flag.
pub(crate) fn claim() -> Option<Claim> {
    static CLAIMED: AtomicBool = AtomicBool::new(false);
    if CLAIMED.swap(true, Ordering::Acquire) {
        None
    } else {
        Some(Claim(()))
    }
}

#[test]
fn one_winner_and_no_reset() {
    let other = std::thread::spawn(|| claim().is_some());
    let here = claim().is_some();
    assert_ne!(here, other.join().unwrap());
    assert!(claim().is_none());
}
