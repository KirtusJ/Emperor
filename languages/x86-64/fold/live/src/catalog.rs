//! Updates with different future semantics need an explicit decision per
//! stream. Publishing a version and adopting it are separate operations.
use super::{Candidate, Error, Prepared, Progress, Slot, Store, Version};
use splendida::fold::stream::History;
use std::sync::Arc;

/// Convert a fixed-policy slot by value. There cannot be any still-borrowing
/// tickets or cursors. Each subscriber may hold one retired mapping until
/// it adopts a new version or drops. Capacity is shared by the entire catalog.
#[derive(Debug)]
pub struct Catalog<'p> {
    store: Store<'p>,
}

impl<'p> From<Slot<'p>> for Catalog<'p> {
    fn from(slot: Slot<'p>) -> Self {
        Self { store: slot.store }
    }
}

impl<'p> Catalog<'p> {
    /// Consume the catalog and require that all reservations were returned.
    pub fn close(self) -> Result<(), Error> {
        self.store.close()
    }

    pub fn generation(&self) -> Result<u64, Error> {
        self.store.generation()
    }
    pub fn live_images(&self) -> usize {
        self.store.budget.live()
    }
    pub fn release_failed(&self) -> bool {
        self.store.budget.failed()
    }
    /// Select the new receiver requirement and capture the current generation.
    /// The proposal has no authority to replace this requirement.
    pub fn begin(&self, policy: &'p [u8]) -> Result<Revision<'_, 'p>, Error> {
        Ok(Revision {
            store: &self.store,
            base: self.generation()?,
            policy,
        })
    }
    /// Start at reset on one snapshot. No raw state or prior total is imported.
    pub fn subscribe(&self) -> Result<Subscriber<'_, 'p>, Error> {
        let pin = self.store.snapshot()?;
        let history = History::from_retained(&pin.claim).map_err(Error::Report)?;
        Ok(Subscriber {
            catalog: self,
            history,
            pin,
        })
    }
}

#[must_use]
#[derive(Debug)]
pub struct Revision<'s, 'p> {
    store: &'s Store<'p>,
    policy: &'p [u8],
    base: u64,
}

impl<'s, 'p> Revision<'s, 'p> {
    pub fn base(&self) -> u64 {
        self.base
    }
    pub fn prepare(self, source: Candidate<'_>) -> Result<Prepared<'s, 'p>, Error> {
        self.store.stage(self.base, self.policy, source)
    }
}

pub struct Subscriber<'s, 'p> {
    catalog: &'s Catalog<'p>,
    history: History<'p>,
    pin: Arc<Version<'p>>,
}

impl std::fmt::Debug for Subscriber<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Subscriber")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl Subscriber<'_, '_> {
    pub fn progress(&self) -> Progress {
        Progress {
            generation: self.pin.generation,
            offset: self.history.offset(),
            count: self.history.events(),
            state: self.history.state(),
        }
    }

    /// Always use the generation explicitly held by this subscription,
    /// even if a writer publishes during a call or the previous follow failed.
    pub fn push(&mut self, offset: u64, input: &[u8]) -> Result<Progress, Error> {
        let pin = &self.pin;
        self.history
            .check(&pin.view()?, offset, input, |req| pin.call(req))
            .map_err(Error::Report)?;
        Ok(self.progress())
    }

    /// Pin the named generation only if current at the snapshot. On success
    /// the prefix has exactly the same modeled event trace on the new policy.
    /// A concurrent writer may already have published another generation by
    /// return. No catch-up, fallback, or unrequested reset occurs.
    pub fn follow(&mut self, expected: u64) -> Result<Progress, Error> {
        let target = self.catalog.store.snapshot()?;
        if target.generation != expected {
            return Err(Error::Stale {
                expected,
                current: target.generation,
            });
        }
        if !Arc::ptr_eq(&target, &self.pin) {
            let projected = self
                .history
                .retarget(&target.claim)
                .map_err(Error::History)?;
            self.history = projected;
            self.pin = target;
        }
        Ok(self.progress())
    }
}
