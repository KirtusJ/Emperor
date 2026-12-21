//! Two statically linked fixtures. No files, dynamic loading, writable
//! instruction storage, or execution of a candidate passed to a verifier.
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
)))]
compile_error!("use x86-64 Windows or Linux");
#[cfg(target_os = "linux")]
core::arch::global_asm!(".hidden compact_win", ".hidden compact_sysv");

macro_rules! leaf {
    ($name:literal, $entry:literal) => {
        core::arch::global_asm!(
            ".text",
            concat!(".globl ", $name),
            concat!($name, ":"),
            $entry,
            ".byte 0x31,0xc0,0x45,0x31,0xc9,0x41,0x39,0xd1,0x73,0x63,0x46,0x0f",
            ".byte 0xb6,0x04,0x09,0x45,0x89,0xc3,0x41,0x80,0xfb,0x2f,0x41,0x0f",
            ".byte 0x94,0xc3,0x41,0x80,0xf8,0x2a,0x41,0x0f,0x95,0xc0,0x41,0xf6",
            ".byte 0xdb,0x41,0x80,0xe3,0x0d,0x41,0xf6,0xd8,0x45,0x31,0xd8,0x45",
            ".byte 0x31,0xc2,0x41,0x80,0xfa,0xf1,0x41,0x0f,0x94,0xc3,0x44,0x01",
            ".byte 0xd8,0x45,0x89,0xd0,0x41,0x80,0xe0,0x06,0x41,0x80,0xf8,0x02",
            ".byte 0x41,0x0f,0x94,0xc0,0x41,0xf6,0xda,0x41,0x80,0xf2,0x08,0x41",
            ".byte 0x80,0xfa,0x0b,0x41,0x0f,0x93,0xc2,0x41,0xf6,0xda,0x41,0x80",
            ".byte 0xe2,0x02,0x45,0x09,0xc2,0x41,0xff,0xc1,0x41,0x39,0xd1,0x72",
            ".byte 0x9d,0x49,0xc1,0xe2,0x20,0x4c,0x09,0xd0,0xc3",
        );
    };
}

leaf!("compact_win", ".byte 0x45,0x0f,0xb6,0xd0");
leaf!(
    "compact_sysv",
    ".byte 0x48,0x89,0xf9,0x44,0x0f,0xb6,0xd2,0x89,0xf2"
);

unsafe extern "win64" {
    pub(super) fn compact_win(p: *const u8, n: u32, seed: u8) -> u64;
}

unsafe extern "sysv64" {
    pub(super) fn compact_sysv(p: *const u8, n: u32, seed: u8) -> u64;
}

pub const STATES: [u8; 4] = [0, 1, 2, 3];

fn unpack(value: u64) -> u64 {
    assert!(value >> 32 < 4, "invalid final state");
    value
}

macro_rules! binding {
    ($name:ident, $sym:ident) => {
        #[inline(never)]
        pub fn $name(input: &[u8], seed: u8) -> u64 {
            let n = u32::try_from(input.len()).expect("process longer streams in chunks");
            let state = STATES[usize::from(seed)];
            // SAFETY: the fixed leaf for this calling convention only reads
            // input[0..n] and the return address. The shared borrow is live
            // through the call and the index starts at zero. For n = 0 the
            // guard skips every data access. Neither leaf writes memory or
            // clobbers a callee-saved register.
            unpack(unsafe { $sym(input.as_ptr(), n, state) })
        }
    };
}

binding!(windows, compact_win);
binding!(sysv, compact_sysv);
