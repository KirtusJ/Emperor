//! A fixed x86-64 integration for readable, immutable text. Only the four
//! linked bodies can run. A caller may supply a policy and data, never code.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "windows", target_os = "linux", target_os = "none")
)))]
compile_error!("The checked binding is specific to x86-64 on the tested object formats");

mod linked;
mod query;
use emperor_fold::packed as types;
pub use emperor_fold::{packed::Layout, Abi};
pub use query::{Observation, Query};
use splendida::{fold::Abi as ProofAbi, packed as claims};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Failure {
    Link,
    Alignment,
    Type(types::Fault),
    Claim(claims::Error),
    DifferentPolicy,
    Length,
    Report,
    Overflow,
}

/// Alignment is chosen for deployment, not required to read a portable file.
#[repr(align(64))]
pub struct Aligned<const N: usize>(pub [u8; N]);

/// Immutable evidence for exactly one profile, calling convention and table.
#[derive(Debug, Copy, Clone)]
pub struct Binding<'a> {
    m: Layout,
    a: Abi,
    claim: claims::Fenced<'a>,
}

impl<'a> Binding<'a> {
    pub fn check(m: Layout, a: Abi, policy: &'a [u8], data: &'a [u8]) -> Result<Self, Failure> {
        let bytes = linked::linked(m, a)?;
        let shape = types::check_fenced(m, a, bytes, data).map_err(Failure::Type)?;
        if data.as_ptr().align_offset(m.bytes() / 256) != 0 {
            return Err(Failure::Alignment);
        }
        let layout = match m {
            Layout::P32 => claims::Layout::P32,
            Layout::P64 => claims::Layout::P64,
        };
        let abi = match a {
            Abi::SystemV => ProofAbi::SystemV,
            Abi::Windows => ProofAbi::Windows,
        };
        let claim = claims::check_fenced(layout, abi, policy, shape.image(), shape.data())
            .map_err(Failure::Claim)?;
        Ok(Self { m, a, claim })
    }
    pub fn evidence(&self) -> claims::Fenced<'a> {
        self.claim
    }
    /// One stateless transition. The seed is checked against this policy,
    /// independent of any cursor. It cannot be used to inject a prefix.
    pub fn step(self, seed: u8, byte: u8) -> Result<(u8, bool), Failure> {
        let v = self.call(seed, core::slice::from_ref(&byte))?;
        Ok(((v >> 32) as u8, v as u32 != 0))
    }
    pub fn start(self) -> Cursor<'a> {
        Cursor {
            active: self,
            view: Report::default(),
        }
    }
    fn call(self, seed: u8, input: &[u8]) -> Result<u64, Failure> {
        if !self.claim.accepts(seed) {
            return Err(Failure::Report);
        }
        let n = u32::try_from(input.len()).map_err(|_| Failure::Length)?;
        // SAFETY: the constructor checked both the linked bytes and the
        // caller-selected policy against this exact table. Tables contain
        // 256 aligned, immutable rows. The binding admits no alternate
        // entry point. The reviewed loop reads the input in bounds, returns
        // without retaining pointers and preserves the ABI. A zero-length
        // input is guarded before either data access.
        let v = unsafe {
            linked::invoke(
                self.m,
                self.a,
                input.as_ptr(),
                n,
                seed,
                self.claim.data().as_ptr(),
            )
        };
        if v >> 40 != 0 || !self.claim.accepts((v >> 32) as u8) || v as u32 > n {
            return Err(Failure::Report);
        }
        Ok(v)
    }
}

/// A report can be copied out. It cannot initialize a cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub length: u64,
    pub count: u64,
    pub state: u8,
}

/// Only successful calls advance the visible prefix. State numbers are
/// identical for both layouts and both conventions under the same policy.
#[derive(Debug)]
pub struct Cursor<'a> {
    active: Binding<'a>,
    view: Report,
}

impl<'a> Cursor<'a> {
    pub fn report(&self) -> Report {
        self.view
    }
    pub fn binding(&self) -> Binding<'a> {
        self.active
    }
    pub fn switch(&mut self, next: Binding<'a>) -> Result<(), Failure> {
        if self.active.claim.policy() != next.claim.policy() {
            return Err(Failure::DifferentPolicy);
        }
        self.active = next;
        Ok(())
    }
    /// Return the zero-based position of the ordinal-th event in this
    /// slice, with the current stream state. Both the ordinal and the
    /// result are local. The operation never advances the cursor.
    pub fn select(&self, input: &[u8], ordinal: u64) -> Result<Option<usize>, Failure> {
        locate(self.view.state, input, ordinal, |s, part| {
            self.active.call(s, part)
        })
    }

    pub fn push(&mut self, input: &[u8]) -> Result<Report, Failure> {
        let length = self
            .view
            .length
            .checked_add(input.len() as u64)
            .ok_or(Failure::Overflow)?;
        let raw = self.active.call(self.view.state, input)?;
        let count = self
            .view
            .count
            .checked_add(u64::from(raw as u32))
            .ok_or(Failure::Overflow)?;
        self.view = Report {
            length,
            count,
            state: (raw >> 32) as u8,
        };
        Ok(self.view)
    }
}

// Private to the binding. Only the tests inject a measuring probe.
fn locate(
    mut seed: u8,
    mut input: &[u8],
    mut ordinal: u64,
    mut probe: impl FnMut(u8, &[u8]) -> Result<u64, Failure>,
) -> Result<Option<usize>, Failure> {
    u32::try_from(input.len()).map_err(|_| Failure::Length)?;
    let mut base = 0usize;
    while ordinal < input.len() as u64 {
        if input.len() == 1 {
            let hit = probe(seed, input)? as u32;
            return Ok((ordinal < u64::from(hit)).then_some(base));
        }
        let (left, right) = input.split_at(input.len() / 2);
        let word = probe(seed, left)?;
        let events = u64::from(word as u32);
        if ordinal < events {
            input = left;
        } else {
            // base + input.len() never increases, so base cannot wrap.
            base += left.len();
            ordinal -= events;
            seed = (word >> 32) as u8;
            input = right;
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
