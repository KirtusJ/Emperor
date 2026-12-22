//! Only the private host module manages pages or makes an indirect call.
//! Neither a path nor a generic byte slice is an executable input here.
use super::{Error, Retained};
use std::{
    ptr::NonNull,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
};

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as platform;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;

// Exercise error returns without weakening the process policy, patching
// executable pages or leaking deliberately unfreed mappings.
#[cfg(test)]
thread_local! {
    static FAILURE: std::cell::Cell<Option<Error>> = const { std::cell::Cell::new(None) };
}
#[cfg(test)]
pub(super) fn fail_once(e: Error) {
    FAILURE.with(|f| assert_eq!(f.replace(Some(e)), None));
}
#[cfg(test)]
fn injected(e: Error) -> bool {
    FAILURE.with(|f| f.get() == Some(e) && f.take().is_some())
}

#[derive(Debug)]
pub(super) struct Budget {
    cap: usize,
    used: AtomicUsize,
    release_fault: AtomicBool,
}

impl Budget {
    pub(super) fn new(cap: usize) -> Result<Self, Error> {
        if !(2..=256).contains(&cap) {
            return Err(Error::InvalidCapacity);
        }
        Ok(Self {
            cap,
            used: AtomicUsize::new(0),
            release_fault: AtomicBool::new(false),
        })
    }
    pub(super) fn live(&self) -> usize {
        self.used.load(Ordering::Acquire)
    }
    pub(super) fn failed(&self) -> bool {
        self.release_fault.load(Ordering::Acquire)
    }
    pub(super) fn reserve(&self) -> Result<(), Error> {
        if self.failed() {
            return Err(Error::Release);
        }
        let mut n = self.live();
        loop {
            if n >= self.cap {
                return Err(Error::Capacity);
            }
            match self
                .used
                .compare_exchange_weak(n, n + 1, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => break,
                Err(current) => n = current,
            }
        }
        Ok(())
    }
    pub(super) fn refund(&self) {
        self.used.fetch_sub(1, Ordering::AcqRel);
    }
}

struct Region {
    base: NonNull<u8>,
    len: usize,
    budget: Arc<Budget>,
}
impl Region {
    fn copy(claim: &Retained<'_>, budget: &Arc<Budget>) -> Result<Self, Error> {
        let src = claim.image();
        if src.is_empty() || src.len() > splendida::fold::MAX_REGISTER_IMAGE {
            return Err(Error::Changed);
        }
        budget.reserve()?;
        let allocation = || {
            #[cfg(test)]
            if injected(Error::Allocation) {
                return Err(Error::Allocation);
            }
            platform::allocate(src.len())
        };
        let base = match allocation() {
            Ok(p) => p,
            Err(e) => {
                budget.refund();
                return Err(e);
            }
        };
        let region = Self {
            base,
            len: src.len(),
            budget: Arc::clone(budget),
        };
        // SAFETY: a private fresh, writable, non-executable mapping of at
        // least src.len(), disjoint from the retained value. No writable
        // reference or alias escapes. There is no in-place patch operation.
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), region.base.as_ptr(), src.len()) };
        if region.image() != src {
            return Err(Error::Changed);
        }
        Ok(region)
    }
    fn image(&self) -> &[u8] {
        // SAFETY: the allocation is live, readable throughout the two
        // permission states, and every byte within len was initialized.
        unsafe { std::slice::from_raw_parts(self.base.as_ptr(), self.len) }
    }
}
impl Drop for Region {
    fn drop(&mut self) {
        // SAFETY: exclusive final owner, including failure paths.
        let released = unsafe { platform::free(self.base, self.len) };
        #[cfg(test)]
        let released = released && !injected(Error::Release);
        if released {
            self.budget.refund()
        } else {
            // Fail closed on future allocations. A failed release never
            // frees budget or turns an already-committed swap into a refusal.
            self.budget.release_fault.store(true, Ordering::Release);
        }
    }
}

/// Constructed only after sealing, flushing and exact readback.
pub(super) struct Text(Region);
impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Text")
            .field("length", &self.0.len)
            .finish_non_exhaustive()
    }
}
// SAFETY: only immutable RX mappings enter Text, the entry is a reentrant
// leaf with no writable shared data, and the final owner releases the page.
unsafe impl Send for Text {}
unsafe impl Sync for Text {}

impl Text {
    #[cfg(test)]
    pub(super) fn rx(&self) -> bool {
        platform::is_rx(self.0.base, self.0.len)
    }
    pub(super) fn install(claim: &Retained<'_>, budget: &Arc<Budget>) -> Result<Self, Error> {
        let region = Region::copy(claim, budget)?;
        #[cfg(test)]
        if injected(Error::Protection) {
            return Err(Error::Protection);
        }
        // SAFETY: the private, non-empty allocation is exclusively owned,
        // there are no outstanding aliases or writes to it.
        unsafe { platform::seal(region.base, region.len) }?;
        let matches = region.image() == claim.image();
        #[cfg(test)]
        let matches = matches && !injected(Error::Changed);
        if !matches {
            return Err(Error::Changed);
        }
        Ok(Self(region))
    }
    pub(super) fn image(&self) -> &[u8] {
        self.0.image()
    }
    pub(super) fn invoke(&self, seed: u8, input: &[u8]) -> Option<u64> {
        let len = u32::try_from(input.len()).ok()?;
        // SAFETY: the only construction path checks the complete local
        // EF01/ER01 envelope, ABI and code, then seals and compares the
        // actual mapping. Both grammars give one bounded read per input
        // byte, no data writes, no stack changes except a normal return.
        // No unwinding is allowed. The borrowed input and owning version
        // outlive the call, and no function pointer is returned or stored.
        type Leaf = unsafe extern "C" fn(*const u8, u32, u8) -> u64;
        let entry: Leaf = unsafe { std::mem::transmute(self.0.base.as_ptr()) };
        Some(unsafe { entry(input.as_ptr(), len, seed) })
    }
}
