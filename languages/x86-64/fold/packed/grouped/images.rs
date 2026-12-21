//! Static fixtures. The host linker must preserve read-only aliases.
//! No bytes from a file, a client or the recognizer enter executable memory.
use super::{Abi, Failure};

type Win = unsafe extern "win64" fn(*const u8, u32, u8, *const u8) -> u64;
type Sys = unsafe extern "sysv64" fn(*const u8, u32, u8, *const u8) -> u64;

#[derive(Clone, Copy, Debug)]
pub(super) enum Entry {
    Windows(Win),
    SystemV(Sys),
}

macro_rules! direct {
    ($sym:ident, $raw:ident, $abi:literal, $entry:literal, $base:literal, $k:literal) => {
        #[cfg(target_os="linux")]
        core::arch::global_asm!(
            concat!(".hidden ",stringify!($sym)),
            concat!(".hidden ",stringify!($raw)),
        );
        core::arch::global_asm!(
            ".text", ".p2align 5",
            concat!(".global ",stringify!($sym)),
            concat!(".global ",stringify!($raw)),
            concat!(stringify!($sym),":"),
            concat!(stringify!($raw),":"),
            $entry,
            ".byte 0x31,0xc0,0xc1,0xe1,3,0x83,0xfa,{k},0x0f,0x82",
            ".long 18 * {k} + 19",
            ".byte 15,174,232",
            ".set .Lgbindex, 0",
            ".rept {k}",
            ".byte 0x45,15,182,65,.Lgbindex,196,130,243,247,12,195,15,186,225,6,131,208,0",
            ".set .Lgbindex, .Lgbindex + 1",
            ".endr",
            ".byte 73,131,193,{k},131,234,{k},131,250,{k},15,131",
            ".long -(18 * {k} + 19)",
            ".byte 133,210,116,28",
            ".byte 15,174,232",
            ".byte 0x45,15,182,65,0,196,130,243,247,12,195,15,186,225,6,131,208,0",
            ".byte 73,255,193,255,202,117,228,193,233,3,131,225,7,72,193,225,32,72,9,200,195",
            k=const $k
        );
        unsafe extern $abi{
            fn $sym(p:*const u8,n:u32,s:u8,t:*const u8)->u64;
            static $raw:[u8;$base+6+18*$k];
        }
    }
}

macro_rules! pages {
    ($( $(#[$meta:meta])* $k:literal => $w:ident $wr:ident $s:ident $sr:ident; )*) => {
        $(
            $(#[$meta])*
            direct!($w,$wr,"win64",".byte 77,137,203,73,137,201,65,15,182,200",83,$k);
            $(#[$meta])*
            direct!($s,$sr,"sysv64",".byte 73,137,203,73,137,249,15,182,202,137,242",84,$k);
        )*
        pub(super) fn linked(abi:Abi,k:u8)->Result<(Entry,&'static [u8]),Failure>{
            let (target, ptr, data):(Entry,*const (),&'static [u8])=
            // SAFETY: the constants above give fixed extents of the byte
            // declarations in readable text. Neither name is weak.
            unsafe{match (abi,k) {
                $(
                    $(#[$meta])*
                    (Abi::Windows,$k)=>(Entry::Windows($w),$w as *const (),&$wr),
                    $(#[$meta])*
                    (Abi::SystemV,$k)=>(Entry::SystemV($s),$s as *const (),&$sr),
                )*
                _=>return Err(Failure::Link),
            }};
            if ptr.cast::<u8>()!=data.as_ptr(){return Err(Failure::Link)}
            Ok((target,data))
        }
    }
}

pages! {
    #[cfg(test)] 2 => emperor_win_gb2 WIN_GB2 emperor_sys_gb2 SYS_GB2;
    #[cfg(test)] 3 => emperor_win_gb3 WIN_GB3 emperor_sys_gb3 SYS_GB3;
    4 => emperor_win_gb4 WIN_GB4 emperor_sys_gb4 SYS_GB4;
    #[cfg(test)] 5 => emperor_win_gb5 WIN_GB5 emperor_sys_gb5 SYS_GB5;
    #[cfg(test)] 6 => emperor_win_gb6 WIN_GB6 emperor_sys_gb6 SYS_GB6;
    #[cfg(test)] 7 => emperor_win_gb7 WIN_GB7 emperor_sys_gb7 SYS_GB7;
    #[cfg(test)] 8 => emperor_win_gb8 WIN_GB8 emperor_sys_gb8 SYS_GB8;
}
