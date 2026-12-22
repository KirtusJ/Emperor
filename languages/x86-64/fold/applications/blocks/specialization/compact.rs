//! Statically linked fixtures from the two reviewed binary images.
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
)))]
compile_error!("use x86-64 Windows or Linux");

include!("../../../static_leaf.rs");
static_leaf!(
    win,
    compact_win,
    COMPACT_WIN_TEXT,
    "win64",
    "windows.bin",
    121,
    STATES
);
static_leaf!(
    system,
    compact_sysv,
    COMPACT_SYSV_TEXT,
    "sysv64",
    "sysv.bin",
    126,
    STATES
);

pub const STATES: [u8; 4] = [0, 1, 2, 3];

fn unpack(value: u64) -> u64 {
    assert!(value >> 32 < 4, "invalid final state");
    value
}

#[inline(never)]
pub fn windows(input: &[u8], seed: u8) -> u64 {
    unpack(win::call(input, STATES[usize::from(seed)]).expect("invalid fixed call"))
}

#[inline(never)]
pub fn sysv(input: &[u8], seed: u8) -> u64 {
    unpack(system::call(input, STATES[usize::from(seed)]).expect("invalid fixed call"))
}
