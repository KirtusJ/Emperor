//! Statically linked fixtures from the two reviewed binary images.
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
)))]
compile_error!("use x86-64 Windows or Linux");

include!("../../static_leaf.rs");
static_leaf!(
    win,
    archive_win64,
    ARCHIVE_WIN64_TEXT,
    "win64",
    "windows.bin",
    228,
    SEEDS
);
static_leaf!(
    system,
    archive_sysv64,
    ARCHIVE_SYSV64_TEXT,
    "sysv64",
    "sysv.bin",
    230,
    SEEDS
);

pub const SEEDS: [u8; 6] = [0, 3, 2, 5, 4, 7];

pub fn call(windows: bool, input: &[u8], seed: u8) -> Option<u64> {
    if windows {
        win::call(input, seed)
    } else {
        system::call(input, seed)
    }
}
