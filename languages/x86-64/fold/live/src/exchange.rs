//! Owned runtime updates. A receiver can discard its source material once
//! a revision has been prepared. Subscribers keep their own verified prefix.
//! The default accepts only data, even when an image would pass both checks.
use super::{invoke, next, seal, typed, Budget, Candidate, Error, Progress, Text, ABI};
use splendida::fold::{
    stream::{Failure, Journal, SharedData},
    SharedCode, MAX_TABLE,
};
use std::sync::{Arc, RwLock};

// Two different quantities. A data revision holds a slot and no page.
// A native revision holds one of each. A reservation precedes all copies.
#[derive(Debug)]
struct Pool {
    slots: Budget,
    pages: Arc<Budget>,
}
impl Pool {
    fn healthy(&self) -> Result<(), Error> {
        if self.pages.failed() {
            return Err(Error::Release);
        }
        Ok(())
    }
    fn acquire(self: &Arc<Self>) -> Result<Charge, Error> {
        self.healthy()?;
        self.slots.reserve()?;
        let charge = Charge(Arc::clone(self));
        self.healthy()?;
        Ok(charge)
    }
}

#[derive(Debug)]
struct Charge(Arc<Pool>);

impl Drop for Charge {
    fn drop(&mut self) {
        #[cfg(test)]
        tests::before_refund();
        // A release fault quarantines the pool. Conservatively leave the
        // remaining charges outstanding. No new admissions or publications.
        if !self.0.pages.failed() {
            self.0.slots.refund();
        }
    }
}

#[derive(Debug)]
enum Backing {
    Data(SharedData),
    // Declaration order is part of reclamation. Release the executable
    // mapping before dropping the evidence and finally refunding the slot.
    Native { text: Text, code: Box<SharedCode> },
}

#[derive(Debug)]
struct Edition {
    number: u64,
    backing: Backing,
    _charge: Charge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Data,
    Native,
}

impl Backing {
    fn start(&self) -> Journal {
        match self {
            Self::Data(d) => Journal::from_data(d),
            Self::Native { code, .. } => Journal::from_code(code),
        }
    }

    fn project(&self, j: &Journal) -> Result<Journal, Error> {
        match self {
            Self::Data(d) => j.retarget_data(d),
            Self::Native { code, .. } => j.retarget_code(code),
        }
        .map_err(Error::History)
    }

    fn check(&self, j: &mut Journal, at: u64, input: &[u8]) -> Result<(), Error> {
        match self {
            Self::Data(d) => j.check_data(d, at, input),
            Self::Native { code, text } => {
                let r = code.view();
                let bound = r
                    .bind(r.profile(), ABI, text.image())
                    .map_err(|_| Error::Changed)?;
                j.check(&bound, at, input, |req| invoke(&r, text, req))
            }
        }
        .map_err(Error::Report)
    }
}

#[derive(Debug)]
pub struct Exchange {
    native: bool,
    pool: Arc<Pool>,
    current: RwLock<Arc<Edition>>,
}

enum Input<'a> {
    Data(&'a [u16]),
    Native(Candidate<'a>),
}

fn build(
    pool: &Arc<Pool>,
    number: u64,
    policy: &[u8],
    input: Input<'_>,
) -> Result<Arc<Edition>, Error> {
    if policy.len() > MAX_TABLE {
        return Err(Error::Report(Failure::Length));
    }
    let charge = pool.acquire()?;
    let backing = match input {
        Input::Data(cells) => {
            if cells.len() > 256 * 256 {
                return Err(Error::Report(Failure::Length));
            }
            Backing::Data(SharedData::check(policy.into(), cells.into()).map_err(Error::Report)?)
        }
        Input::Native(c) => {
            typed(c.profile, c.image)?;
            let code = Box::new(
                SharedCode::check(c.profile, ABI, c.image, policy.into(), c.certificate)
                    .map_err(Error::Claim)?,
            );
            let text = seal(&code.view(), &pool.pages)?;
            Backing::Native { text, code }
        }
    };
    Ok(Arc::new(Edition {
        number,
        backing,
        _charge: charge,
    }))
}

impl Exchange {
    /// The dense program is checked against an independently selected
    /// requirement. Both are copied into immutable storage. Capacity counts
    /// all resident, retired, and in-preparation versions, from 2 to 256.
    pub fn new(policy: &[u8], cells: &[u16], capacity: usize) -> Result<Self, Error> {
        let pool = Arc::new(Pool {
            slots: Budget::new(capacity)?,
            pages: Arc::new(Budget::new(capacity)?),
        });
        let first = build(&pool, 0, policy, Input::Data(cells))?;
        Ok(Self {
            native: false,
            pool,
            current: RwLock::new(first),
        })
    }

    /// Permit explicit native proposals. A data-only host can omit this.
    ///
    /// # Safety
    /// Satisfy the entire contract of [crate::Slot::open] for the remaining
    /// lifetime of this exchange, including all proposed implementations,
    /// public inputs, immutable private pages and the trusted platform.
    pub unsafe fn allow_native(&mut self) {
        self.native = true;
    }

    pub fn generation(&self) -> Result<u64, Error> {
        Ok(self.current.read().map_err(|_| Error::Poisoned)?.number)
    }
    fn snapshot(&self) -> Result<Arc<Edition>, Error> {
        let guard = self.current.read().map_err(|_| Error::Poisoned)?;
        Ok(Arc::clone(&guard))
    }

    /// Only the ticket borrows the receiver's policy. An outstanding ticket
    /// holds no pin or copied bytes. Preparation checks for lost races.
    pub fn begin<'s, 'p>(&'s self, policy: &'p [u8]) -> Result<Edit<'s, 'p>, Error> {
        self.pool.healthy()?;
        Ok(Edit {
            owner: self,
            base: self.generation()?,
            policy,
        })
    }

    pub fn subscribe(&self) -> Result<Reader<'_>, Error> {
        let pin = self.snapshot()?;
        let journal = pin.backing.start();
        Ok(Reader {
            owner: self,
            journal,
            pin,
        })
    }

    /// Diagnostic counts are individual observations, never admission permits.
    pub fn used(&self) -> usize {
        self.pool.slots.live()
    }
    pub fn images(&self) -> usize {
        self.pool.pages.live()
    }
    pub fn release_failed(&self) -> bool {
        self.pool.pages.failed()
    }
    /// Borrowing tickets, candidates or subscribers prevent ordinary close.
    /// An abandoned charge or a failure to release is reported as an error.
    pub fn close(self) -> Result<(), Error> {
        let pool = Arc::clone(&self.pool);
        drop(self);
        pool.healthy()?;
        if pool.slots.live() != 0 || pool.pages.live() != 0 {
            return Err(Error::Release);
        }
        Ok(())
    }
}

#[derive(Debug)]
#[must_use]
pub struct Edit<'s, 'p> {
    owner: &'s Exchange,
    base: u64,
    policy: &'p [u8],
}

impl<'s> Edit<'s, '_> {
    pub fn base(&self) -> u64 {
        self.base
    }
    pub fn data(self, cells: &[u16]) -> Result<Staged<'s>, Error> {
        self.stage(Input::Data(cells))
    }
    pub fn native(self, proposal: Candidate<'_>) -> Result<Staged<'s>, Error> {
        if !self.owner.native {
            return Err(Error::NativeDisabled);
        }
        self.stage(Input::Native(proposal))
    }
    fn stage(self, input: Input<'_>) -> Result<Staged<'s>, Error> {
        let n = next(self.base, self.owner.generation()?)?;
        let ready = build(&self.owner.pool, n, self.policy, input)?;
        Ok(Staged {
            owner: self.owner,
            base: self.base,
            ready,
        })
    }
}

#[must_use]
pub struct Staged<'s> {
    owner: &'s Exchange,
    base: u64,
    ready: Arc<Edition>,
}

impl std::fmt::Debug for Staged<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Staged")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl Staged<'_> {
    /// Publish exactly once against the generation captured before preparation.
    /// Releasing old storage happens after unlocking. A release fault is sticky
    /// and reported separately. A visible publication cannot be rolled back.
    pub fn publish(self) -> Result<u64, Error> {
        let Self { owner, base, ready } = self;
        let (old, generation) = {
            let mut guard = owner.current.write().map_err(|_| Error::Poisoned)?;
            let n = next(base, guard.number)?;
            owner.pool.healthy()?;
            (std::mem::replace(&mut *guard, ready), n)
        };
        drop(old);
        Ok(generation)
    }
}

/// The journal's policy reference is dropped before its version pin.
/// A reader can stay behind the published generation indefinitely.
pub struct Reader<'s> {
    owner: &'s Exchange,
    journal: Journal,
    pin: Arc<Edition>,
}

impl std::fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader")
            .field("progress", &self.progress())
            .field("kind", &self.kind())
            .finish_non_exhaustive()
    }
}

impl Reader<'_> {
    pub fn kind(&self) -> Kind {
        match &self.pin.backing {
            Backing::Data(_) => Kind::Data,
            Backing::Native { .. } => Kind::Native,
        }
    }

    pub fn progress(&self) -> Progress {
        Progress {
            generation: self.pin.number,
            offset: self.journal.offset(),
            state: self.journal.state(),
            count: self.journal.events(),
        }
    }

    pub fn push(&mut self, at: u64, input: &[u8]) -> Result<Progress, Error> {
        self.pin.backing.check(&mut self.journal, at, input)?;
        Ok(self.progress())
    }

    /// Adopt precisely the requested version, if current at the snapshot.
    /// A failure leaves both the old implementation and its prefix intact.
    pub fn follow(&mut self, expected: u64) -> Result<Progress, Error> {
        let target = self.owner.snapshot()?;
        if target.number != expected {
            return Err(Error::Stale {
                expected,
                current: target.number,
            });
        }
        if !Arc::ptr_eq(&target, &self.pin) {
            let next = target.backing.project(&self.journal)?;
            self.journal = next;
            self.pin = target;
        }
        Ok(self.progress())
    }
}

#[cfg(test)]
mod tests;
