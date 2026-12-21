//! Opt-in x86-64 host extension. Execution always uses the statically
//! linked four-step schedule. Other widths are linked only for tests.
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "windows", target_os = "linux")
)))]
compile_error!("only x86-64 Windows and Linux have bindings");

use emperor_fold::grouped::{self, Block};
pub use emperor_linked::{Abi, Binding, Failure, Report};
use splendida::grouped as semantics;
use std::marker::PhantomData;
mod images;
use images::Entry;

/// Observe the platform feature through the standard detector. Clients
/// cannot supply a boolean switch. This value cannot cross threads. It
/// does not prevent OS migration or a change to a VM's feature baseline.
#[derive(Clone, Copy, Debug)]
pub struct Bmi2(PhantomData<*const ()>);

impl Bmi2 {
    pub fn detect() -> Option<Self> {
        std::is_x86_feature_detected!("bmi2").then_some(Self(PhantomData))
    }
}

/// Evidence and fixed entry are installed together, after CPU detection.
/// Old evidence pins the table, policy, ABI, and natural alignment.
#[derive(Clone, Copy, Debug)]
pub struct Accelerated<'a> {
    _feature: Bmi2,
    entry: Entry,
    evidence: semantics::Fenced<'a>,
}

impl<'a> Accelerated<'a> {
    pub fn four(feature: Bmi2, original: Binding<'a>) -> Result<Self, Failure> {
        Self::prepare(feature, original, 4)
    }
    fn prepare(feature: Bmi2, original: Binding<'a>, steps: u8) -> Result<Self, Failure> {
        let old = original.evidence();
        let abi = match old.abi() {
            splendida::fold::Abi::SystemV => Abi::SystemV,
            splendida::fold::Abi::Windows => Abi::Windows,
        };
        let block = Block::new(steps).ok_or(Failure::Link)?;
        let (entry, code) = images::linked(abi, steps)?;
        let t = grouped::check_fenced(abi, block, code, old.data()).map_err(Failure::Type)?;
        let evidence = semantics::transfer_fenced(old, steps, t.image()).map_err(Failure::Claim)?;
        Ok(Self {
            _feature: feature,
            entry,
            evidence,
        })
    }
    pub fn evidence(&self) -> semantics::Fenced<'a> {
        self.evidence
    }
    pub fn start(self) -> Cursor<'a> {
        Cursor {
            active: self,
            view: Report::default(),
        }
    }
    fn call(&self, seed: u8, x: &[u8]) -> Result<u64, Failure> {
        if !self.evidence.accepts(seed) {
            return Err(Failure::Report);
        }
        let n = u32::try_from(x.len()).map_err(|_| Failure::Length)?;
        let t = self.evidence.data().as_ptr();
        // SAFETY: only a checked static entry with these argument types.
        // The platform must preserve BMI2 process-wide. The two immutable
        // slices contain n bytes and 256 aligned rows. No retained pointer.
        let word = unsafe {
            match self.entry {
                Entry::Windows(f) => f(x.as_ptr(), n, seed, t),
                Entry::SystemV(f) => f(x.as_ptr(), n, seed, t),
            }
        };
        if word >> 40 != 0 || !self.evidence.accepts((word >> 32) as u8) || word as u32 > n {
            return Err(Failure::Report);
        }
        Ok(word)
    }
}

#[derive(Debug)]
pub struct Cursor<'a> {
    active: Accelerated<'a>,
    view: Report,
}
impl Cursor<'_> {
    pub fn report(&self) -> Report {
        self.view
    }
    pub fn push(&mut self, x: &[u8]) -> Result<Report, Failure> {
        let length = self
            .view
            .length
            .checked_add(x.len() as u64)
            .ok_or(Failure::Overflow)?;
        let word = self.active.call(self.view.state, x)?;
        let count = self
            .view
            .count
            .checked_add(u64::from(word as u32))
            .ok_or(Failure::Overflow)?;
        self.view = Report {
            length,
            count,
            state: (word >> 32) as u8,
        };
        Ok(self.view)
    }
}

#[cfg(test)]
mod tests;
