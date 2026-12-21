//! Static receiver for EF01 and the opt-in [register], [packed] and [grouped] profiles.
//! Input bytes are always data.
//!
//! A typed program borrows the exact image. The chosen ABI is a receiver
//! input. No method installs code, opens files or dereferences native pointers.
#![no_std]
#![forbid(unsafe_code)]

mod body;
mod envelope;
pub mod grouped;
pub mod packed;
pub mod register;
pub mod scatter;

use body::{decode, execute, transfer, Op};
use envelope::envelope;

/// The Windows layout is shorter. Both layouts use a single short jump forward.
pub const MAX_IMAGE: usize = 154;
pub const MAX_BODY: usize = 114;
const MAX_RULES: usize = MAX_BODY / 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abi {
    SystemV,
    Windows,
}

/// R8D contains the input, R10D the state. R11D starts uninitialized on each step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Input,
    State,
    Scratch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Dead,
    Byte,
    Bit,
}

/// A comparison and its SETcc or a whole register operation count as
/// one rule. The offset is the
/// start of the rule in the entire file, not an instruction number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fact {
    pub offset: u8,
    pub size: u8,
    /// R8D, R10D, R11D, in order.
    pub lanes: [Type; 3],
    pub emitted: bool,
}

impl Fact {
    const START: Self = Self {
        offset: 0,
        size: 0,
        lanes: [Type::Byte, Type::Byte, Type::Dead],
        emitted: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Length,
    Entry,
    Control,
    Displacement,
    Exit,
    Instruction,
    Condition,
    Uninitialized(Lane),
    ExpectedBit(Lane),
    SecondEmission,
    MissingEmission,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error {
    pub offset: usize,
    pub reason: Reason,
}

/// No public constructor. Only the full image check can produce this value.
#[derive(Debug)]
pub struct Typed<'a> {
    image: &'a [u8],
    abi: Abi,
    rules: [Op; MAX_RULES],
    facts: [Fact; MAX_RULES],
    used: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub count: u32,
    pub state: u8,
}

impl Outcome {
    pub const fn packed(self) -> u64 {
        (self.count as u64) | ((self.state as u64) << 32)
    }
}

/// An input slice larger than the count argument cannot be represented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLong;

impl<'a> Typed<'a> {
    pub fn image(&self) -> &'a [u8] {
        self.image
    }
    pub fn abi(&self) -> Abi {
        self.abi
    }
    pub fn facts(&self) -> &[Fact] {
        &self.facts[..self.used]
    }

    /// Modeled successor and event. No native code is run.
    pub fn step(&self, state: u8, byte: u8) -> (u8, bool) {
        execute(&self.rules[..self.used], state, byte)
    }

    /// Run the mathematical model on an immutable slice.
    pub fn model(&self, input: &[u8], seed: u8) -> Result<Outcome, TooLong> {
        u32::try_from(input.len()).map_err(|_| TooLong)?;
        let mut state = seed;
        let mut count = 0;
        for &x in input {
            let (s, bit) = self.step(state, x);
            state = s;
            count += u32::from(bit);
        }
        Ok(Outcome { count, state })
    }
}

/// Reject on the first unmet structural or typing obligation. ABI, envelope
/// and both jump targets are checked before inspecting a body instruction.
pub fn check(abi: Abi, image: &[u8]) -> Result<Typed<'_>, Error> {
    let (mut rest, mut offset) = envelope(abi, image)?;
    let mut result = Typed {
        image,
        abi,
        rules: [Op::Neg(Lane::Input); MAX_RULES],
        facts: [Fact::START; MAX_RULES],
        used: 0,
    };
    let mut fact = Fact::START;
    while !rest.is_empty() {
        let fail = |reason| Error { offset, reason };
        let (op, size) = decode(rest).map_err(fail)?;
        transfer(&mut fact, op).map_err(fail)?;
        // All rules consume 3..=8 bytes. Length is checked before decoding.
        fact.offset = offset as u8;
        fact.size = size as u8;
        result.rules[result.used] = op;
        result.facts[result.used] = fact;
        result.used += 1;
        rest = &rest[size..];
        offset += size;
    }
    if !fact.emitted {
        return Err(Error {
            offset,
            reason: Reason::MissingEmission,
        });
    }
    Ok(result)
}
