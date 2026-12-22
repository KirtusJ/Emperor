//! In-process replacement of checked x86-64 EF01 and ER01 counters.
//!
//! Keep this optional host separate from the two non-executing checkers.
//! One slot has one immutable, receiver-chosen FT01 policy. A new policy
//! requires a fresh slot. No public entry point returns a code pointer.
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(missing_debug_implementations)]
#[cfg(not(all(
    target_arch = "x86_64",
    target_pointer_width = "64",
    any(target_os = "windows", target_os = "linux")
)))]
compile_error!("emperor-live requires 64-bit x86 Windows or Linux");

mod catalog;
pub mod exchange;
mod memory;
pub use catalog::{Catalog, Revision, Subscriber};
#[cfg(test)]
mod tests;
use memory::{Budget, Text};
pub use splendida::fold::Profile;
use splendida::fold::{
    self,
    stream::{self, Reports, Stream},
    Retained,
};
use std::sync::{Arc, RwLock};

#[cfg(target_os = "windows")]
pub const HOST: emperor_fold::Abi = emperor_fold::Abi::Windows;
#[cfg(target_os = "linux")]
pub const HOST: emperor_fold::Abi = emperor_fold::Abi::SystemV;

const ABI: fold::Abi = match HOST {
    emperor_fold::Abi::Windows => fold::Abi::Windows,
    emperor_fold::Abi::SystemV => fold::Abi::SystemV,
};

/// The caller selects the grammar. A failed check never tries another.
#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    pub profile: Profile,
    pub image: &'a [u8],
    pub certificate: &'a [u8],
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Error {
    Type(emperor_fold::Error),
    Claim(fold::Error),
    Report(stream::Failure),
    History(stream::ChangeError),
    Stale { expected: u64, current: u64 },
    Exhausted,
    Poisoned,
    Capacity,
    InvalidCapacity,
    NativeDisabled,
    Protection,
    Allocation,
    Release,
    Changed,
}

#[derive(Debug)]
struct Version<'p> {
    generation: u64,
    claim: Retained<'p>,
    text: Text,
}

/// Recheck the instruction envelope independently from the policy judgment.
fn typed(profile: Profile, image: &[u8]) -> Result<(), Error> {
    match profile {
        Profile::Ef01 => emperor_fold::check(HOST, image).map(|_| ()),
        Profile::Er01 => emperor_fold::register::check(HOST, image).map(|_| ()),
    }
    .map_err(Error::Type)
}

// The two hosts share the final seal, binding and invocation rules.
fn seal(claim: &Retained<'_>, budget: &Arc<Budget>) -> Result<Text, Error> {
    let text = Text::install(claim, budget)?;
    typed(claim.profile(), text.image())?;
    claim
        .bind(claim.profile(), ABI, text.image())
        .map_err(|_| Error::Changed)?;
    Ok(text)
}

fn invoke(claim: &Retained<'_>, text: &Text, req: stream::Request<'_>) -> Option<u64> {
    if req.abi != ABI || req.profile != claim.profile() || !std::ptr::eq(req.image, text.image()) {
        return None;
    }
    text.invoke(req.seed, req.input)
}

impl<'p> Version<'p> {
    fn build(
        generation: u64,
        table: &'p [u8],
        source: Candidate<'_>,
        budget: &Arc<Budget>,
    ) -> Result<Self, Error> {
        typed(source.profile, source.image)?;
        // No mapping is requested until BOTH checks have succeeded.
        let claim = Retained::check(source.profile, ABI, source.image, table, source.certificate)
            .map_err(Error::Claim)?;
        let text = seal(&claim, budget)?;
        Ok(Self {
            generation,
            claim,
            text,
        })
    }
    fn view(&self) -> Result<fold::Checked<'_>, Error> {
        self.claim
            .bind(self.claim.profile(), ABI, self.text.image())
            .map_err(|_| Error::Changed)
    }
    fn call(&self, req: stream::Request<'_>) -> Option<u64> {
        invoke(&self.claim, &self.text, req)
    }
}

/// The lock protects only selection and publication. Calls retain their
/// own strong reference and do not hold a read guard while executing.
#[derive(Debug)]
pub struct Slot<'p> {
    policy: &'p [u8],
    store: Store<'p>,
}

#[derive(Debug)]
struct Store<'p> {
    budget: Arc<Budget>,
    current: RwLock<Arc<Version<'p>>>,
}

impl<'p> Store<'p> {
    fn close(self) -> Result<(), Error> {
        let budget = Arc::clone(&self.budget);
        drop(self);
        if budget.failed() || budget.live() != 0 {
            Err(Error::Release)
        } else {
            Ok(())
        }
    }
    fn snapshot(&self) -> Result<Arc<Version<'p>>, Error> {
        let g = self.current.read().map_err(|_| Error::Poisoned)?;
        Ok(Arc::clone(&g))
    }
    fn generation(&self) -> Result<u64, Error> {
        Ok(self.current.read().map_err(|_| Error::Poisoned)?.generation)
    }
    fn stage(
        &self,
        base: u64,
        policy: &'p [u8],
        source: Candidate<'_>,
    ) -> Result<Prepared<'_, 'p>, Error> {
        let n = next(base, self.generation()?)?;
        let ready = Version::build(n, policy, source, &self.budget)?;
        Ok(Prepared {
            store: self,
            base,
            ready: Arc::new(ready),
        })
    }
}

impl<'p> Slot<'p> {
    /// Consume the slot and check release of the final version. A leaked
    /// handle, including a forgotten prepared version, also fails this check.
    pub fn close(self) -> Result<(), Error> {
        self.store.close()
    }

    /// Opt into the platform-specific, trusted-process experiment.
    ///
    /// # Safety
    /// The host must allow ordinary, private dynamically generated leaf
    /// functions with the native ABI. No thread or external agent may
    /// alter this host's mappings, protections or input during use. Trust
    /// the two recognizers' restricted machine model and the OS. Use
    /// only reviewed local workloads with public inputs. This is not a
    /// sandbox. Do not relax process mitigations to run this experiment.
    pub unsafe fn open(
        policy: &'p [u8],
        initial: Candidate<'_>,
        capacity: usize,
    ) -> Result<Self, Error> {
        let budget = Arc::new(Budget::new(capacity)?);
        let version = Version::build(0, policy, initial, &budget)?;
        Ok(Self {
            policy,
            store: Store {
                budget,
                current: RwLock::new(Arc::new(version)),
            },
        })
    }
    fn snapshot(&self) -> Result<Arc<Version<'p>>, Error> {
        self.store.snapshot()
    }
    pub fn generation(&self) -> Result<u64, Error> {
        self.store.generation()
    }
    /// Includes prepared and retired-but-still-pinned mappings.
    pub fn live_images(&self) -> usize {
        self.store.budget.live()
    }
    pub fn release_failed(&self) -> bool {
        self.store.budget.failed()
    }
    /// Capture this slot and generation *before* authoring the revision.
    pub fn begin(&self) -> Result<Ticket<'_, 'p>, Error> {
        Ok(Ticket {
            slot: self,
            base: self.generation()?,
        })
    }
    /// New, empty prefix. Each successful chunk is independently replayed.
    pub fn stream(&self) -> Result<Cursor<'_, 'p>, Error> {
        let initial = self.snapshot()?;
        Ok(Cursor {
            slot: self,
            state: Stream::from_retained(&initial.claim).map_err(Error::Report)?,
        })
    }
    /// An isolated, replay-checked observation. Starting from a supplied
    /// logical state cannot be used to initialize a streaming cursor.
    pub fn evaluate(&self, state: u8, input: &[u8]) -> Result<Observation, Error> {
        let pin = self.snapshot()?;
        let (count, state) = stream::replay_call(&pin.view()?, state, input, |req| pin.call(req))
            .map_err(Error::Report)?;
        Ok(Observation {
            generation: pin.generation,
            count,
            state,
        })
    }
    /// Distinct result type for measurements without bytewise replay.
    /// This path trusts the checked model and the native binding. It
    /// cannot be upgraded to a replayed cursor.
    pub fn reports(&self) -> Result<Reported<'_, 'p>, Error> {
        Ok(Reported {
            slot: self,
            state: Reports::from_retained(&self.snapshot()?.claim),
        })
    }
}

#[derive(Debug)]
#[must_use]
pub struct Ticket<'s, 'p> {
    slot: &'s Slot<'p>,
    base: u64,
}

fn next(expected: u64, current: u64) -> Result<u64, Error> {
    if expected != current {
        return Err(Error::Stale { expected, current });
    }
    current.checked_add(1).ok_or(Error::Exhausted)
}
impl<'s, 'p> Ticket<'s, 'p> {
    pub fn base(&self) -> u64 {
        self.base
    }
    /// All potentially expensive verification and mapping is outside the lock.
    pub fn prepare(self, source: Candidate<'_>) -> Result<Prepared<'s, 'p>, Error> {
        self.slot.store.stage(self.base, self.slot.policy, source)
    }
}

/// Dropping a candidate aborts it. A failed publication consumes the
/// ticket. No public API can change its base or move it to another slot.
#[derive(Debug)]
#[must_use]
pub struct Prepared<'s, 'p> {
    store: &'s Store<'p>,
    base: u64,
    ready: Arc<Version<'p>>,
}

impl Prepared<'_, '_> {
    pub fn publish(self) -> Result<u64, Error> {
        let Self { store, base, ready } = self;
        let (retired, n) = {
            let mut g = store.current.write().map_err(|_| Error::Poisoned)?;
            let n = next(base, g.generation)?;
            if store.budget.failed() {
                return Err(Error::Release);
            }
            (std::mem::replace(&mut *g, ready), n)
        };
        // A last reference may trigger an OS call. Never retire under lock.
        drop(retired);
        Ok(n)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Progress {
    pub generation: u64,
    pub offset: u64,
    pub count: u64,
    pub state: u8,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct NativeReport(pub Progress);

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Observation {
    pub generation: u64,
    pub count: u64,
    pub state: u8,
}

/// The mutable borrow serializes progress per stream. A successful call
/// reports the generation actually used, which may already have retired.
pub struct Cursor<'s, 'p> {
    slot: &'s Slot<'p>,
    state: Stream<'p>,
}
/// Counts and carry checked structurally only. No conversion into Cursor.
pub struct Reported<'s, 'p> {
    slot: &'s Slot<'p>,
    state: Reports<'p>,
}

macro_rules! state_view {
    ($ty:ident) => {
        impl std::fmt::Debug for $ty<'_, '_> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($ty))
                    .field("offset", &self.state.offset())
                    .field("count", &self.state.events())
                    .field("state", &self.state.state())
                    .finish()
            }
        }
        impl $ty<'_, '_> {
            pub fn offset(&self) -> u64 {
                self.state.offset()
            }
            pub fn count(&self) -> u64 {
                self.state.events()
            }
            pub fn state(&self) -> u8 {
                self.state.state()
            }
            fn progress(&self, generation: u64) -> Progress {
                Progress {
                    generation,
                    offset: self.offset(),
                    count: self.count(),
                    state: self.state(),
                }
            }
        }
    };
}
state_view!(Cursor);
state_view!(Reported);

impl Cursor<'_, '_> {
    pub fn push(&mut self, offset: u64, input: &[u8]) -> Result<Progress, Error> {
        let pin = self.slot.snapshot()?;
        self.pinned(&pin, offset, input)
    }
    fn pinned(&mut self, pin: &Version<'_>, offset: u64, input: &[u8]) -> Result<Progress, Error> {
        self.state
            .check(&pin.view()?, offset, input, |req| pin.call(req))
            .map_err(Error::Report)?;
        Ok(self.progress(pin.generation))
    }
}
impl Reported<'_, '_> {
    pub fn push(&mut self, offset: u64, input: &[u8]) -> Result<NativeReport, Error> {
        let pin = self.slot.snapshot()?;
        self.state
            .record(&pin.view()?, offset, input, |req| pin.call(req))
            .map_err(Error::Report)?;
        Ok(NativeReport(self.progress(pin.generation)))
    }
}
