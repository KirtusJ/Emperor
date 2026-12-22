//! Statically linked fixtures from the two reviewed binary images.
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
)))]
compile_error!("use x86-64 Windows or Linux");

include!("../../static_leaf.rs");
static_leaf!(
    win,
    blocks_win,
    BLOCKS_WIN_TEXT,
    "win64",
    "windows.bin",
    148,
    STATES
);
static_leaf!(
    system,
    blocks_sysv,
    BLOCKS_SYSV_TEXT,
    "sysv64",
    "sysv.bin",
    153,
    STATES
);

pub const STATES: [u8; 4] = [0, 2, 4, 5];

fn unpack(value: u64) -> u64 {
    let state: u64 = match value >> 32 {
        0 => 0,
        2 => 1,
        4 => 2,
        5 => 3,
        _ => panic!("invalid final state"),
    };
    (state << 32) | u64::from(value as u32)
}

#[inline(never)]
pub fn windows(input: &[u8], seed: u8) -> u64 {
    unpack(win::call(input, STATES[usize::from(seed)]).expect("invalid fixed call"))
}

#[inline(never)]
pub fn sysv(input: &[u8], seed: u8) -> u64 {
    unpack(system::call(input, STATES[usize::from(seed)]).expect("invalid fixed call"))
}
