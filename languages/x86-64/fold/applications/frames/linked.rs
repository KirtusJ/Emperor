//! Statically linked, reviewed System V and Windows entries. No dynamic code.
//! The same input bytes are available as read-only data and an RX symbol.
//! Assumes x86-64, readable text and a trusted toolchain and linker.
#![deny(unsafe_op_in_unsafe_fn)]
use splendida::fold::{self, stream::Request, Abi, Checked, Profile};
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
)))]
compile_error!("the linked example requires x86-64 Linux or Windows");

const SLOT: usize = 240;
const PAD: u8 = 0xcc;

// The largest supported ER01 image fits in 30 quadwords. Unused bytes are
// trap padding outside of the function. The decoded image must end at RET.
const fn chunk(image: &[u8], i: usize) -> i64 {
    assert!(image.len() <= fold::MAX_REGISTER_IMAGE && fold::MAX_REGISTER_IMAGE <= SLOT);
    let mut a = [PAD; 8];
    let mut j = 0;
    while j < 8 {
        let k = i * 8 + j;
        if k < image.len() {
            a[j] = image[k];
        }
        j += 1;
    }
    i64::from_le_bytes(a)
}
macro_rules! slot {
    ($entry:ident,$alias:ident,$abi:literal,$image:ident, $($n:literal),+) => {
        #[cfg(target_os="linux")]
        core::arch::global_asm!(concat!(".hidden ",stringify!($entry)), concat!(".hidden ",stringify!($alias)));
        core::arch::global_asm!(
            ".text", ".p2align 5",
            concat!(".global ",stringify!($entry)),concat!(".global ",stringify!($alias)),
            concat!(stringify!($entry),":"),concat!(stringify!($alias),":"),
            $(concat!(".quad {",stringify!($n),"}"),)+
            $(const chunk($image,$n)),+
        );
        const _:()=assert!([$($n),+].len()*8==SLOT);
        unsafe extern $abi {
            fn $entry(p:*const u8,n:u32,seed:u8)->u64;
            static $alias:[u8;SLOT];
        }
    };
}
macro_rules! leaf {
    ($f:ident,$label:ident,$abi:literal,$blob:ident) => {
        slot!(
            $f, $label, $abi, $blob, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
            18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29
        );
    };
}
const SYS: &[u8] = include_bytes!("sysv.bin");
const WIN: &[u8] = include_bytes!("windows.bin");
leaf!(emperor_frame_system, FRAME_SYSTEM, "sysv64", SYS);
leaf!(emperor_frame_windows, FRAME_WINDOWS, "win64", WIN);

pub struct Entry(Checked<'static>);
impl Entry {
    pub fn check(abi: Abi) -> Option<Self> {
        // SAFETY: each alias is an immutable static array of exactly SLOT
        // bytes in readable text, at the corresponding static entry.
        let (target, source, proposal, ptr, text): (_, _, &[u8], _, _) = unsafe {
            match abi {
                Abi::SystemV => (
                    emperor_fold::Abi::SystemV,
                    SYS,
                    include_bytes!("sysv.sf01"),
                    emperor_frame_system as *const (),
                    &FRAME_SYSTEM,
                ),
                Abi::Windows => (
                    emperor_fold::Abi::Windows,
                    WIN,
                    include_bytes!("windows.sf01"),
                    emperor_frame_windows as *const (),
                    &FRAME_WINDOWS,
                ),
            }
        };
        if ptr.cast::<u8>() != text.as_ptr()
            || !text.starts_with(source)
            || !text[source.len()..].iter().all(|&x| x == PAD)
        {
            return None;
        }
        let image = &text[..source.len()];
        emperor_fold::register::check(target, image).ok()?;
        let proof = fold::check_profile(
            Profile::Er01,
            abi,
            image,
            include_bytes!("spans.ft01"),
            proposal,
        )
        .ok()?;
        Some(Self(proof))
    }
    pub fn proof(&self) -> &Checked<'static> {
        &self.0
    }
    pub fn report(&self, r: Request<'_>) -> Option<u64> {
        if r.abi != self.0.abi()
            || r.profile != self.0.profile()
            || !core::ptr::eq(r.image, self.0.image())
        {
            return None;
        }
        self.call(r.input, r.seed)
    }
    fn call(&self, data: &[u8], seed: u8) -> Option<u64> {
        let n = u32::try_from(data.len()).ok()?;
        self.0.decode(seed)?;
        // SAFETY: only these reviewed images. Each reads exactly the
        // live slice once, retains no reference and uses the declared ABI.
        let p = data.as_ptr();
        Some(unsafe {
            match self.0.abi() {
                Abi::SystemV => emperor_frame_system(p, n, seed),
                Abi::Windows => emperor_frame_windows(p, n, seed),
            }
        })
    }
    #[cfg(test)]
    pub fn resume(&self, data: &[u8], start: u8) -> Option<(u8, u32)> {
        let seed = self.0.encode(start)?;
        let x = self.call(data, seed)?;
        if x >> 40 != 0 {
            return None;
        }
        Some((self.0.decode((x >> 32) as u8)?, x as u32))
    }
}
