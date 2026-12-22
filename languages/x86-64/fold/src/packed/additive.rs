//! An optional equivalent evaluator for additive P32 and P64 tables.
//! The native image and its acceptance criteria are unchanged. This plan
//! recovers the final state and total events, not an ordered event trace.
use super::{State, Typed};
use crate::{Outcome, TooLong};

/// The first disagreement in byte-major order. The row for seed zero
/// determines the required displacement, even when that row emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mismatch {
    pub byte: u8,
    pub seed: State,
    pub required: u8,
    pub actual: u8,
}

#[derive(Debug)]
pub struct Plan<'t, 'a> {
    program: &'t Typed<'a>,
    weights: [u8; 256],
}

fn advance(program: &Typed<'_>, seed: State, byte: u8) -> u8 {
    let (next, event) = program.step(seed, byte);
    next.value() + 8 * u8::from(event)
}

impl<'t, 'a> Plan<'t, 'a> {
    /// Compare all 2,048 cells against the single possible additive rule.
    /// Failure leaves the original typed program available.
    pub fn derive(program: &'t Typed<'a>) -> Result<Self, Mismatch> {
        let mut weights = [0; 256];
        for b in 0..=u8::MAX {
            let w = advance(program, State::ZERO, b);
            for s in 1..8 {
                let seed = State(s);
                let required = s + w;
                let actual = advance(program, seed, b);
                if actual != required {
                    return Err(Mismatch {
                        byte: b,
                        seed,
                        required,
                        actual,
                    });
                }
            }
            weights[usize::from(b)] = w;
        }
        Ok(Self { program, weights })
    }

    pub fn program(&self) -> &'t Typed<'a> {
        self.program
    }

    pub fn weights(&self) -> &[u8; 256] {
        &self.weights
    }

    /// Dependency-free contributions, followed by one quotient and remainder.
    /// All arithmetic fits: seed 7 forces w <= 8, so for n <= u32::MAX
    /// the total is at most 2^35-1. Count is at most n.
    pub fn model(&self, seed: State, input: &[u8]) -> Result<Outcome, TooLong> {
        u32::try_from(input.len()).map_err(|_| TooLong)?;
        let sum = u64::from(seed.value())
            + input
                .iter()
                .map(|&b| u64::from(self.weights[usize::from(b)]))
                .sum::<u64>();
        Ok(Outcome {
            count: (sum >> 3) as u32,
            state: (sum & 7) as u8,
        })
    }
}
