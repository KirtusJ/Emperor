//! Diagnostic record with a separate, optional contract review.
//! No received bytes are ever loaded as instructions.
#![forbid(unsafe_code)]

use splendida::sp01::{self, Failure, Proof};

pub const SIZE: usize = 4096;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    header: usize,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Reject {
    Destination,
    Incomplete,
    Width,
    Length,
    Capacity,
    LayoutChanged,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ReviewError {
    Missing,
    Outside,
    Mismatch {
        x: u32,
        actual: bool,
        expected: bool,
    },
}

/// Facts supplied by the trusted framing layer. A slice alone cannot establish
/// that the producer completed the record. An empty, completed record is valid.
#[derive(Copy, Clone)]
pub struct Input<'a> {
    pub data: &'a [u8],
    pub declared: u64,
    pub complete: bool,
}

/// Ties evidence to one layout and the reviewed byte slice for its lifetime.
/// It is evidence of a numeric predicate, not provenance or an execution right.
#[derive(Debug)]
pub struct Reviewed<'a> {
    layout: Layout,
    proof: Proof<'a>,
}

impl Layout {
    pub fn new(header: usize) -> Option<Self> {
        (header <= SIZE).then_some(Self { header })
    }

    pub fn limit(self) -> u32 {
        // Private construction ensures 0 <= capacity <= 4096.
        (SIZE - self.header) as u32
    }

    pub fn inspect(self, source: Option<&[u8]>) -> Result<Reviewed<'_>, ReviewError> {
        let proof = sp01::prove(self.limit(), source.ok_or(ReviewError::Missing)?).map_err(
            |e| match e {
                Failure::Outside => ReviewError::Outside,
                Failure::Mismatch {
                    x,
                    actual,
                    expected,
                } => ReviewError::Mismatch {
                    x,
                    actual,
                    expected,
                },
            },
        )?;
        Ok(Reviewed {
            layout: self,
            proof,
        })
    }

    /// Ordinary application path. No separate predicate is needed.
    pub fn store(self, dest: &mut [u8], input: Input<'_>) -> Result<(), Reject> {
        if dest.len() != SIZE {
            return Err(Reject::Destination);
        }
        if !input.complete {
            return Err(Reject::Incomplete);
        }
        let count = u32::try_from(input.declared).map_err(|_| Reject::Width)?;
        if usize::try_from(count) != Ok(input.data.len()) {
            return Err(Reject::Length);
        }
        let slots = dest.get_mut(self.header..).ok_or(Reject::Destination)?;
        let payload = slots.get_mut(..input.data.len()).ok_or(Reject::Capacity)?;
        // No fallible operation follows the first mutation.
        payload.copy_from_slice(input.data);
        Ok(())
    }
}

impl<'a> Reviewed<'a> {
    pub fn proof(&self) -> &Proof<'a> {
        &self.proof
    }

    /// Optional route for a receiver requiring a separate artifact review.
    /// Reading current layout again prevents a proof for an obsolete header
    /// from being used on a new layout, even when this input fits both.
    pub fn store(&self, current: Layout, dest: &mut [u8], input: Input<'_>) -> Result<(), Reject> {
        if self.layout != current {
            return Err(Reject::LayoutChanged);
        }
        current.store(dest, input)
    }
}
