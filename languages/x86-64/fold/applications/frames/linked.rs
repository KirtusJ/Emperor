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

include!("slots.rs");

const SYS: &[u8] = include_bytes!("sysv.bin");
const WIN: &[u8] = include_bytes!("windows.bin");
leaf!(emperor_frame_system, FRAME_SYSTEM, "sysv64", SYS);
leaf!(emperor_frame_windows, FRAME_WINDOWS, "win64", WIN);

const DETAIL_SYS: &[u8] = include_bytes!("detail/sysv.bin");
const DETAIL_WIN: &[u8] = include_bytes!("detail/windows.bin");
leaf!(emperor_detail_system, DETAIL_SYSTEM, "sysv64", DETAIL_SYS);
leaf!(emperor_detail_windows, DETAIL_WINDOWS, "win64", DETAIL_WIN);

#[derive(Clone, Copy)]
pub enum Layout {
    Compact,
    Detailed,
}
pub struct Entry(Checked<'static>, Layout);
impl Entry {
    pub fn check(abi: Abi) -> Option<Self> {
        Self::bind(abi, Layout::Compact)
    }
    pub fn detail(abi: Abi) -> Option<Self> {
        Self::bind(abi, Layout::Detailed)
    }
    fn bind(abi: Abi, kind: Layout) -> Option<Self> {
        // SAFETY: each alias is an immutable static array of exactly SLOT
        // bytes in readable text, at the corresponding static entry.
        let (target, source, proposal, ptr, text): (_, _, &[u8], _, _) = unsafe {
            match (abi, kind) {
                (Abi::SystemV, Layout::Compact) => (
                    emperor_fold::Abi::SystemV,
                    SYS,
                    include_bytes!("sysv.sf01"),
                    emperor_frame_system as *const (),
                    &FRAME_SYSTEM,
                ),
                (Abi::Windows, Layout::Compact) => (
                    emperor_fold::Abi::Windows,
                    WIN,
                    include_bytes!("windows.sf01"),
                    emperor_frame_windows as *const (),
                    &FRAME_WINDOWS,
                ),
                (Abi::Windows, Layout::Detailed) => (
                    emperor_fold::Abi::Windows,
                    DETAIL_WIN,
                    include_bytes!("detail/windows.sf01"),
                    emperor_detail_windows as *const (),
                    &DETAIL_WINDOWS,
                ),
                (Abi::SystemV, Layout::Detailed) => (
                    emperor_fold::Abi::SystemV,
                    DETAIL_SYS,
                    include_bytes!("detail/sysv.sf01"),
                    emperor_detail_system as *const (),
                    &DETAIL_SYSTEM,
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
            match kind {
                Layout::Compact => include_bytes!("spans.ft01"),
                Layout::Detailed => include_bytes!("detail/spans.ft01"),
            },
            proposal,
        )
        .ok()?;
        Some(Self(proof, kind))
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
            match (self.0.abi(), self.1) {
                (Abi::SystemV, Layout::Compact) => emperor_frame_system(p, n, seed),
                (Abi::Windows, Layout::Compact) => emperor_frame_windows(p, n, seed),
                (Abi::SystemV, Layout::Detailed) => emperor_detail_system(p, n, seed),
                (Abi::Windows, Layout::Detailed) => emperor_detail_windows(p, n, seed),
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
