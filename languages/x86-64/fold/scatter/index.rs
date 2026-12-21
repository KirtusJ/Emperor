//! Link six fixed EW01 programs. No user code, file or proposal is installed.
//! The linker must preserve exact aligned, readable, immutable text and aliases.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "windows", target_os = "linux")
)))]
compile_error!("The tested link targets are Windows x64 and Linux x86-64.");
use emperor_fold::{check, scatter};
pub use emperor_fold::{scatter::Decision, Abi, Outcome};
use splendida::fold::{self, scatter as proof};

#[repr(C)]
struct Frame {
    input: *const u8,
    output: *mut u32,
    capacity: u32,
    size: u32,
    seed: u8,
    reserved: [u8; 7],
}
const _: () = {
    use core::mem::{offset_of, size_of};
    assert!(size_of::<Frame>() == 32);
    assert!(offset_of!(Frame, input) == 0 && offset_of!(Frame, output) == 8);
    assert!(
        offset_of!(Frame, capacity) == 16
            && offset_of!(Frame, size) == 20
            && offset_of!(Frame, seed) == 24
    );
};

enum Entry {
    SystemV(unsafe extern "sysv64" fn(*const Frame) -> u64),
    Windows(unsafe extern "win64" fn(*const Frame) -> u64),
}

pub struct Index {
    entry: Entry,
    evidence: proof::Checked<'static>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Link,
    Shape,
    Proof,
    Length,
    State,
    Snapshot,
    Result,
    Record(proof::Error),
}

macro_rules! entry {
    ($method:ident,$sym:ident,$alias:ident,$conv:literal,$abi:ident,$policy:literal,$id:literal,$size:literal,$($line:literal,)+) => {
        #[cfg(target_os="linux")]
        core::arch::global_asm!(
            concat!(".hidden ",stringify!($sym)),
            concat!(".hidden ",stringify!($alias))
        );
        core::arch::global_asm!(
            ".text",".p2align 5",
            concat!(".global ",stringify!($sym)),
            concat!(".global ",stringify!($alias)),
            concat!(stringify!($sym),":"),
            concat!(stringify!($alias),":"),
            $($line),+
        );
        unsafe extern $conv {
            fn $sym(frame:*const Frame)->u64;
            static $alias:[u8;$size];
        }
        fn $method()->Result<Index,Problem>{
            // SAFETY: the declaration names the immutable exact-length
            // byte literal at the function label. No input supplies a symbol.
            let raw=unsafe{&$alias};
            if raw.as_ptr()!=$sym as *const () as *const u8 ||
                raw!=include_bytes!(concat!($id,".ew01")){
                return Err(Problem::Link)
            }
            let src=include_bytes!(concat!($id,".ef01"));
            let typed=check(Abi::$abi,src).map_err(|_|Problem::Shape)?;
            scatter::check(&typed,raw).map_err(|_|Problem::Shape)?;
            let table=include_bytes!(concat!($policy,".ft01"));
            let proof=include_bytes!(concat!($id,".sf01"));
            let prior=fold::check(fold::Abi::$abi,src,table,proof).map_err(|_|Problem::Proof)?;
            let evidence=proof::transfer(prior,raw).map_err(|_|Problem::Proof)?;
            Ok(Index{entry:Entry::$abi($sym),evidence})
        }
    };
}

include!("examples/linked.rs");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Every LF byte, including LF following CR. No newline normalization.
    Lines,
    /// The second byte of every 1F 8B pair. Includes false header candidates.
    Gzip,
    /// Entrances into a run of low bytes with either flag 0 or 3 set.
    Pixel,
}

impl Index {
    pub fn bind(task: Task, abi: Abi) -> Result<Index, Problem> {
        match (task, abi) {
            (Task::Lines, Abi::SystemV) => lines_sysv(),
            (Task::Lines, Abi::Windows) => lines_windows(),
            (Task::Gzip, Abi::SystemV) => gzip_sysv(),
            (Task::Gzip, Abi::Windows) => gzip_windows(),
            (Task::Pixel, Abi::SystemV) => pixel_sysv(),
            (Task::Pixel, Abi::Windows) => pixel_windows(),
        }
    }
    pub fn evidence(&self) -> &proof::Checked<'static> {
        &self.evidence
    }

    /// Positions are relative to this slice. A short return leaves the
    /// destination and logical input state unchanged. Success gives the
    /// next logical state. No guarantee of rollback on host or hardware failure.
    pub fn positions(&self, seed: u8, input: &[u8], out: &mut [u32]) -> Result<Decision, Problem> {
        self.submit(seed, input, out).map(|(_, d)| d)
    }

    fn submit(&self, seed: u8, input: &[u8], out: &mut [u32]) -> Result<(u64, Decision), Problem> {
        let source = self.evidence.source();
        let frame = Frame {
            input: input.as_ptr(),
            output: out.as_mut_ptr(),
            capacity: u32::try_from(out.len()).unwrap_or(u32::MAX),
            size: u32::try_from(input.len()).map_err(|_| Problem::Length)?,
            seed: source.encode(seed).ok_or(Problem::State)?,
            reserved: [0; 7],
        };
        // SAFETY: only paired static code and evidence can reach this call.
        // Trusted text and ABI as above. The frame stays live and unchanged.
        // A shared byte borrow and an exclusive u32 borrow supply disjoint
        // extents, aligned and non-null even at length zero. The reviewed
        // body loads only a byte below size, writes only a slot below capacity,
        // reads no output and retains no pointer on return.
        let word = unsafe {
            match self.entry {
                Entry::SystemV(f) => f(&frame),
                Entry::Windows(f) => f(&frame),
            }
        };
        let count = word as u32;
        if count > frame.size {
            return Err(Problem::Result);
        }
        let answer = if count > frame.capacity {
            if word != ((1u64 << 63) | u64::from(count)) {
                return Err(Problem::Result);
            }
            Decision::Short { needed: count }
        } else {
            if word >> 40 != 0 {
                return Err(Problem::Result);
            }
            let state = source.decode((word >> 32) as u8).ok_or(Problem::Result)?;
            Decision::Written(Outcome { state, count })
        };
        Ok((word, answer))
    }

    /// Also replay the full observation against the policy. Provide a
    /// snapshot of the initial slots. After rejection discard the result.
    pub fn compare(
        &self,
        seed: u8,
        input: &[u8],
        before: &[u32],
        out: &mut [u32],
    ) -> Result<Decision, Problem> {
        if before != out {
            return Err(Problem::Snapshot);
        }
        let (raw, action) = self.submit(seed, input, out)?;
        let observed = self
            .evidence
            .observe(seed, input, before, out, raw)
            .map_err(Problem::Record)?;
        let wanted = match observed {
            proof::Observed::Written { next, count } => {
                Decision::Written(Outcome { state: next, count })
            }
            proof::Observed::Short { needed } => Decision::Short { needed },
        };
        if wanted == action {
            Ok(action)
        } else {
            Err(Problem::Result)
        }
    }
}

#[cfg(test)]
extern crate std;
#[cfg(test)]
mod tests;
