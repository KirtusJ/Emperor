//! Native entry points for these two reviewed programs only.
//! No file loader, writable text or callback supplied by a document.
use splendida::fold::{self, stream::Request, Abi, Checked, Profile};
include!("../frames/slots.rs");
const WIN: &[u8] = include_bytes!("windows.bin");
const SYS: &[u8] = include_bytes!("sysv.bin");
leaf!(member_system, MEMBER_SYS, "sysv64", SYS);
leaf!(member_windows, MEMBER_WIN, "win64", WIN);

pub struct Entry(Checked<'static>);
impl Entry {
    pub fn native() -> Option<Self> {
        Self::bind(if cfg!(windows) {
            Abi::Windows
        } else {
            Abi::SystemV
        })
    }
    pub fn bind(abi: Abi) -> Option<Self> {
        // SAFETY: each alias points to the same immutable, readable RX block as
        // its corresponding function. The global assembly emits SLOT bytes.
        let (target, raw, rep, addr, text) = unsafe {
            match abi {
                Abi::SystemV => (
                    emperor_fold::Abi::SystemV,
                    SYS,
                    include_bytes!("sysv.sf01"),
                    member_system as *const (),
                    &MEMBER_SYS,
                ),
                Abi::Windows => (
                    emperor_fold::Abi::Windows,
                    WIN,
                    include_bytes!("windows.sf01"),
                    member_windows as *const (),
                    &MEMBER_WIN,
                ),
            }
        };
        if addr.cast::<u8>() != text.as_ptr()
            || !text.starts_with(raw)
            || text[raw.len()..].iter().any(|&b| b != PAD)
        {
            return None;
        }
        let image = &text[..raw.len()];
        emperor_fold::register::check(target, image).ok()?;
        Some(Self(
            fold::check_profile(
                Profile::Er01,
                abi,
                image,
                include_bytes!("members.ft01"),
                rep,
            )
            .ok()?,
        ))
    }
    pub fn proof(&self) -> &Checked<'static> {
        &self.0
    }
    pub fn report(&self, r: Request<'_>) -> Option<u64> {
        if r.abi != self.0.abi()
            || r.profile != Profile::Er01
            || !core::ptr::eq(r.image, self.0.image())
        {
            return None;
        }
        self.call(r.input, r.seed)
    }
    fn call(&self, data: &[u8], seed: u8) -> Option<u64> {
        let n = u32::try_from(data.len()).ok()?;
        self.0.decode(seed)?;
        // SAFETY: the checked leaf reads only the live slice, touches no
        // caller-owned storage and uses the exact calling convention here.
        let p = data.as_ptr();
        Some(unsafe {
            match self.0.abi() {
                Abi::SystemV => member_system(p, n, seed),
                Abi::Windows => member_windows(p, n, seed),
            }
        })
    }
    #[cfg(any(test, member_blocks))]
    pub fn resume(&self, data: &[u8], state: u8) -> Option<(u8, u32)> {
        let seed = self.0.encode(state)?;
        let x = self.call(data, seed)?;
        if x >> 40 != 0 {
            return None;
        }
        Some((self.0.decode((x >> 32) as u8)?, x as u32))
    }
}
