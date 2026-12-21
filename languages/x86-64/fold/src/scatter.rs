//! EW01. One typed EF01 body, one checked store site, at most two visits per byte.
//!
//! Code and input stay as data in this crate. There is no allocator, native
//! call, or request to grant execution permission here.
//!
//! ```compile_fail,E0308
//! use emperor_fold::{packed,scatter};
//! fn unrelated(t:&packed::Typed<'_>) { let _ = scatter::encode(t); }
//! ```
use crate::{Abi, Outcome, TooLong, Typed};

pub const MAX_IMAGE: usize = 131 + crate::MAX_BODY;
const BODY_END: usize = 16;

/// A proposal. A consumer must still check the bytes it receives.
#[derive(Clone, Debug)]
pub struct Program {
    image: [u8; MAX_IMAGE],
    size: usize,
}

impl Program {
    fn push(&mut self, x: &[u8]) {
        let end = self.size + x.len();
        self.image[self.size..end].copy_from_slice(x);
        self.size = end;
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.image[..self.size]
    }
}

/// Insert at a checked instruction boundary. A matching byte in an immediate
/// has no effect. The only changing flag consumers in the original body are
/// CMP/SETcc pairs that cannot be separated by a store or label.
pub fn encode(source: &Typed<'_>) -> Program {
    let facts = source.facts();
    let image = source.image();
    let start = usize::from(facts[0].offset);
    let end = image.len() - BODY_END;
    let n = (end - start) as i32;
    let mut p = Program {
        image: [0; MAX_IMAGE],
        size: 0,
    };
    p.push(&[0xf3, 0x0f, 0x1e, 0xfa]); // ENDBR64
    if source.abi() == Abi::SystemV {
        p.push(&[0x48, 0x89, 0xf9]);
    }
    // At most one event per input byte. Capacity >= input length is
    // already a certificate of fit. Otherwise count without a destination.
    p.push(&[
        0x31, 0xd2, 0x8b, 0x41, 20, 0x3b, 0x41, 16, 0x77, 4, 0x48, 0x8b, 0x51, 8,
    ]);
    // Count, index, scratch, seed. Both passes restart here.
    p.push(&[
        0x31, 0xc0, 0x45, 0x31, 0xc9, 0x45, 0x31, 0xdb, 0x44, 0x0f, 0xb6, 0x51, 24,
    ]);
    p.push(&[0x44, 0x3b, 0x49, 20, 0x0f, 0x83]);
    p.push(&(46 + n).to_le_bytes());
    p.push(&[
        0x0f, 0xae, 0xe8, 0x4c, 0x8b, 0x01, 0x47, 0x0f, 0xb6, 0x04, 0x08,
    ]);
    for f in facts {
        let a = usize::from(f.offset);
        let raw = &image[a..a + usize::from(f.size)];
        if let [0x44, 0x01, modrm] = raw {
            // MOV never changes the register being counted. The only store
            // occurs on pass two, for a one bit and an in-bounds output index.
            let same = modrm | ((modrm >> 3) & 7);
            p.push(&[
                0x48, 0x85, 0xd2, 0x74, 17, 0x45, 0x85, same, 0x74, 12, 0x3b, 0x41, 16, 0x73, 7,
            ]);
            p.push(&[0x0f, 0xae, 0xe8, 0x44, 0x89, 0x0c, 0x82]); // [rdx+4*rax] = r9d
        }
        p.push(raw);
    }
    p.push(&[0x41, 0xff, 0xc1, 0x44, 0x3b, 0x49, 20, 0x0f, 0x82]);
    p.push(&(-46 - n).to_le_bytes());
    // Finish directly on pass two or zero events. Reject a short output
    // before the pass restart. A null output on a nonempty request also
    // takes the refusal exit, so it cannot restart in counting mode.
    p.push(&[
        0x48, 0x85, 0xd2, 0x75, 28, 0x85, 0xc0, 0x74, 24, 0x3b, 0x41, 16, 0x77, 13,
    ]);
    p.push(&[0x48, 0x8b, 0x51, 8, 0x48, 0x85, 0xd2, 0x0f, 0x85]);
    p.push(&(-96 - n).to_le_bytes());
    p.push(&[0x48, 0x0f, 0xba, 0xe8, 63, 0xc3]); // tag required count with bit 63
    p.push(&[0x49, 0xc1, 0xe2, 32, 0x4c, 0x09, 0xd0, 0xc3]);
    p
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Length,
    Byte(usize),
}

/// Roles of the data are fixed by the frame ABI. Both the receipt and
/// the underlying checked body remain borrowed for the whole use.
#[derive(Debug)]
pub struct Checked<'a> {
    source: &'a Typed<'a>,
    image: &'a [u8],
}

/// Check the selected source, including its ABI, against the complete
/// installed candidate. Splendida follows decoded targets independently.
pub fn check<'a>(source: &'a Typed<'a>, image: &'a [u8]) -> Result<Checked<'a>, Fault> {
    let expected = encode(source);
    if image.len() != expected.size {
        return Err(Fault::Length);
    }
    if let Some(k) = image
        .iter()
        .zip(expected.as_bytes())
        .position(|(x, y)| x != y)
    {
        return Err(Fault::Byte(k));
    }
    Ok(Checked { source, image })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Written(Outcome),
    Short { needed: u32 },
}
impl Decision {
    pub const fn packed(self) -> u64 {
        match self {
            Self::Written(v) => v.packed(),
            Self::Short { needed } => (1u64 << 63) | needed as u64,
        }
    }
}

impl<'a> Checked<'a> {
    pub fn image(&self) -> &'a [u8] {
        self.image
    }
    pub fn source(&self) -> &'a Typed<'a> {
        self.source
    }
    /// Model the indices written by a single submission. No output is
    /// committed for an unrepresentable input or a short destination.
    pub fn model(&self, input: &[u8], seed: u8, out: &mut [u32]) -> Result<Decision, TooLong> {
        let result = self.source.model(input, seed)?;
        if result.count as usize > out.len() {
            return Ok(Decision::Short {
                needed: result.count,
            });
        }
        if result.count != 0 {
            let mut state = seed;
            let mut dest = out.iter_mut();
            for (i, &byte) in input.iter().enumerate() {
                let (next, event) = self.source.step(state, byte);
                if event {
                    // Same pure steps, seed, and immutable input as the count.
                    *dest.next().expect("first pass established capacity") = i as u32;
                }
                state = next;
            }
        }
        Ok(Decision::Written(result))
    }
}
