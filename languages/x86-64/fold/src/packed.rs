//! P32 and P64. A constant fourth argument with a byte-indexed read.
//!
//! The layout, entry convention, code and exact data are inseparable in
//! the checked view. There is no safe way here to call the program.
//!
//! ```compile_fail,E0308
//! use emperor_fold::packed::Typed;
//! fn use_raw(p: Typed<'_>, b: u8) {
//!     let _ = p.step(b, 42); // b has not been narrowed to a control value
//! }
//! ```

pub mod additive;

use crate::{Abi, Outcome, TooLong};

pub const MAX_IMAGE: usize = 66;
pub const MAX_FENCED: usize = MAX_IMAGE + 3;
pub const MAX_DATA: usize = 2048;

/// Receiver choice. Each row describes the eight possible states for one byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    P32,
    P64,
}

impl Layout {
    pub const fn bytes(self) -> usize {
        match self {
            Self::P32 => 1024,
            Self::P64 => 2048,
        }
    }
}

/// Encoded control, independent of any application's reachable subset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State(u8);

impl State {
    pub const ZERO: Self = Self(0);
    pub const fn new(n: u8) -> Option<Self> {
        if n < 8 {
            Some(Self(n))
        } else {
            None
        }
    }
    pub const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    CodeLength,
    CodeByte(usize),
    DataLength,
    Reserved(usize),
}

/// Only the checker can construct this view. The program always reads
/// four or eight bytes from a single bounded read-only table per round.
#[derive(Debug)]
pub struct Typed<'a> {
    abi: Abi,
    layout: Layout,
    code: &'a [u8],
    data: &'a [u8],
}

impl<'a> Typed<'a> {
    pub fn abi(&self) -> Abi {
        self.abi
    }
    pub fn layout(&self) -> Layout {
        self.layout
    }
    pub fn image(&self) -> &'a [u8] {
        self.code
    }
    pub fn data(&self) -> &'a [u8] {
        self.data
    }
    /// Half-open footprint of one table read, relative to argument four.
    pub fn read(&self, byte: u8) -> core::ops::Range<usize> {
        let width = self.layout.bytes() / 256;
        let i = usize::from(byte) * width;
        i..i + width
    }
    /// Mathematical transition on the accepted bytes. Uses neither pointer
    /// arithmetic nor host byte order. Reserved bits were checked on admission.
    pub fn step(&self, state: State, input: u8) -> (State, bool) {
        let row = &self.data[self.read(input)];
        let lane = match self.layout {
            Layout::P32 => {
                let word = u32::from_le_bytes([row[0], row[1], row[2], row[3]]);
                (word >> (4 * state.0)) as u8
            }
            Layout::P64 => row[usize::from(state.0)] >> 3,
        };
        (State(lane & 7), lane & 8 != 0)
    }
    pub fn model(&self, seed: State, input: &[u8]) -> Result<Outcome, TooLong> {
        u32::try_from(input.len()).map_err(|_| TooLong)?;
        let mut q = seed;
        let mut n = 0;
        for &x in input {
            let (next, emit) = self.step(q, x);
            q = next;
            n += u32::from(emit);
        }
        Ok(Outcome {
            state: q.value(),
            count: n,
        })
    }
}

// Reviewed literals. Keep them independent of the four checked files.
// Save the table pointer first. Only the low seed byte is supplied by the ABI.
// The first branch guards both input and table before either data load.
pub(super) const WIN: &[u8] = &[0x4d, 0x89, 0xcb, 0x49, 0x89, 0xc9, 0x41, 0x0f, 0xb6, 0xc8];
pub(super) const SYS: &[u8] = &[
    0x49, 0x89, 0xcb, 0x49, 0x89, 0xf9, 0x0f, 0xb6, 0xca, 0x89, 0xf2,
];
const NIBBLES: &[u8] = &[
    0x31, 0xc0, 0x85, 0xd2, 0x74, 0x29, 0xc1, 0xe1, 0x02, 0x45, 0x0f, 0xb6, 0x01, 0x47, 0x8b, 0x04,
    0x83, 0x41, 0xd3, 0xe8, 0x44, 0x89, 0xc1, 0xc1, 0xe1, 0x02, 0x41, 0x0f, 0xba, 0xe0, 0x03, 0x83,
    0xd0, 0x00, 0x49, 0xff, 0xc1, 0xff, 0xca, 0x75, 0xe0, 0x44, 0x89, 0xc1, 0x83, 0xe1, 0x07,
];
const OCTETS: &[u8] = &[
    0x31, 0xc0, 0x85, 0xd2, 0x74, 0x26, 0xc1, 0xe1, 0x03, 0x45, 0x0f, 0xb6, 0x01, 0x4f, 0x8b, 0x04,
    0xc3, 0x49, 0xd3, 0xe8, 0x44, 0x89, 0xc1, 0x41, 0x0f, 0xba, 0xe0, 0x06, 0x83, 0xd0, 0x00, 0x49,
    0xff, 0xc1, 0xff, 0xca, 0x75, 0xe3, 0xc1, 0xe9, 0x03, 0x83, 0xe1, 0x07,
];
pub(super) const PACK: &[u8] = &[0x48, 0xc1, 0xe1, 0x20, 0x48, 0x09, 0xc8, 0xc3];

pub(super) fn data_shape(layout: Layout, data: &[u8]) -> Result<(), Fault> {
    if data.len() != layout.bytes() {
        return Err(Fault::DataLength);
    }
    if layout == Layout::P64 {
        if let Some(i) = data.iter().position(|b| b & 0x87 != 0) {
            return Err(Fault::Reserved(i));
        }
    }
    Ok(())
}

/// The first input load and every loop continuation enter through LFENCE.
/// The exact memory scheduling effects still depend on the host processor.
pub fn check_fenced<'a>(
    layout: Layout,
    abi: Abi,
    code: &'a [u8],
    data: &'a [u8],
) -> Result<Typed<'a>, Fault> {
    let (entry, kernel) = match (abi, layout) {
        (Abi::SystemV, Layout::P32) => (SYS, NIBBLES),
        (Abi::SystemV, Layout::P64) => (SYS, OCTETS),
        (Abi::Windows, Layout::P32) => (WIN, NIBBLES),
        (Abi::Windows, Layout::P64) => (WIN, OCTETS),
    };
    if code.len() != entry.len() + kernel.len() + 3 + PACK.len() {
        return Err(Fault::CodeLength);
    }
    let mut buf = [0u8; MAX_FENCED];
    let end = kernel.len() + 3;
    buf[..9].copy_from_slice(&kernel[..9]);
    buf[9..12].copy_from_slice(&[0x0f, 0xae, 0xe8]);
    buf[12..end].copy_from_slice(&kernel[9..]);
    buf[5] += 3; // zero length skips the additional bytes
    buf[end - 7] -= 3; // countdown returns to the fence
    if let Some(i) = code
        .iter()
        .zip(entry.iter().chain(&buf[..end]).chain(PACK))
        .position(|(a, b)| a != b)
    {
        return Err(Fault::CodeByte(i));
    }
    data_shape(layout, data)?;
    Ok(Typed {
        abi,
        layout,
        code,
        data,
    })
}

/// No interpretation of a policy here. A different P32 data bit can
/// change the computation while preserving this type.
pub fn check<'a>(
    layout: Layout,
    abi: Abi,
    code: &'a [u8],
    data: &'a [u8],
) -> Result<Typed<'a>, Fault> {
    let entry = match abi {
        Abi::SystemV => SYS,
        Abi::Windows => WIN,
    };
    let kernel = match layout {
        Layout::P32 => NIBBLES,
        Layout::P64 => OCTETS,
    };
    if code.len() != entry.len() + kernel.len() + PACK.len() {
        return Err(Fault::CodeLength);
    }
    if let Some(i) = code
        .iter()
        .zip(entry.iter().chain(kernel).chain(PACK))
        .position(|(a, b)| a != b)
    {
        return Err(Fault::CodeByte(i));
    }
    data_shape(layout, data)?;
    Ok(Typed {
        abi,
        layout,
        code,
        data,
    })
}
