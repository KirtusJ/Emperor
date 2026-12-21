//! Fixed x86-64 grammar with bounded consecutive P64 transitions.
//!
//! Decoding or constructing these bytes requires no CPU extension. A
//! structural type grants neither a policy claim nor permission to call.
//!
//! ```compile_fail,E0308
//! use emperor_fold::grouped::{Block,encode};
//! use emperor_fold::Abi;
//! let _ = encode(Abi::Windows, 4u8);
//! ```
use crate::{packed, Abi};

pub const MAX_IMAGE: usize = 228;
pub const MAX_FENCED: usize = MAX_IMAGE + 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block(u8);

impl Block {
    pub const fn new(steps: u8) -> Option<Self> {
        if 2 <= steps && steps <= 8 {
            Some(Self(steps))
        } else {
            None
        }
    }
    pub const fn width(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Debug)]
pub struct Program {
    bytes: [u8; MAX_FENCED],
    len: usize,
}
impl Program {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
    fn add(&mut self, v: &[u8]) {
        self.bytes[self.len..self.len + v.len()].copy_from_slice(v);
        self.len += v.len();
    }
    fn one(&mut self, j: u8) {
        // MOVZX R8D,byte [R9+j] ; SHRX RCX,[R11+R8*8],RCX
        // BT ECX,6 ; ADC EAX,0
        self.add(&[
            0x45, 0x0f, 0xb6, 0x41, j, 0xc4, 0x82, 0xf3, 0xf7, 0x0c, 0xc3, 0x0f, 0xba, 0xe1, 6,
            0x83, 0xd0, 0,
        ]);
    }
}

/// The data fields preserve bits 0..2 as zero. The next byte sees
/// RCX modulo 64 without a fresh mask. Arithmetic on displacements
/// is bounded here by the largest permitted block, eight steps.
pub fn encode(abi: Abi, block: Block) -> Program {
    schedule(abi, block, false)
}

/// One LFENCE at each of the two loop targets. The k-way unrolled
/// body has one dominating unsigned length guard for the entire block.
pub fn encode_fenced(abi: Abi, block: Block) -> Program {
    schedule(abi, block, true)
}

fn schedule(abi: Abi, block: Block, fence: bool) -> Program {
    let k = block.width();
    let barrier: &[u8] = if fence { &[0x0f, 0xae, 0xe8] } else { &[] };
    let extra = barrier.len() as u8;
    let mut p = Program {
        bytes: [0; MAX_FENCED],
        len: 0,
    };
    let back = i32::from(k) * 18 + 16 + i32::from(extra);
    p.add(match abi {
        Abi::SystemV => packed::SYS,
        Abi::Windows => packed::WIN,
    });
    p.add(&[0x31, 0xc0, 0xc1, 0xe1, 3, 0x83, 0xfa, k, 0x0f, 0x82]);
    p.add(&back.to_le_bytes());
    p.add(barrier);
    for j in 0..k {
        p.one(j);
    }
    p.add(&[
        0x49, 0x83, 0xc1, k, 0x83, 0xea, k, 0x83, 0xfa, k, 0x0f, 0x83,
    ]);
    p.add(&(-back).to_le_bytes());
    p.add(&[0x85, 0xd2, 0x74, 25 + extra]);
    p.add(barrier);
    p.one(0);
    p.add(&[
        0x49,
        0xff,
        0xc1,
        0xff,
        0xca,
        0x75,
        0xe7 - extra,
        0xc1,
        0xe9,
        3,
        0x83,
        0xe1,
        7,
    ]);
    p.add(packed::PACK);
    p
}

#[derive(Clone, Copy, Debug)]
pub struct Typed<'a> {
    block: Block,
    abi: Abi,
    image: &'a [u8],
    data: &'a [u8],
}

impl<'a> Typed<'a> {
    pub fn block(&self) -> Block {
        self.block
    }
    pub fn abi(&self) -> Abi {
        self.abi
    }
    pub fn image(&self) -> &'a [u8] {
        self.image
    }
    pub fn data(&self) -> &'a [u8] {
        self.data
    }
}

/// Both sides of the load are checked. The 2048 data bytes are still
/// unconstrained in meaning until checked against an independent policy.
pub fn check<'a>(
    abi: Abi,
    block: Block,
    image: &'a [u8],
    data: &'a [u8],
) -> Result<Typed<'a>, packed::Fault> {
    validate(abi, block, image, data, encode(abi, block))
}

/// Consume only the fenced schedule for this ABI and width.
pub fn check_fenced<'a>(
    abi: Abi,
    block: Block,
    image: &'a [u8],
    data: &'a [u8],
) -> Result<Typed<'a>, packed::Fault> {
    validate(abi, block, image, data, encode_fenced(abi, block))
}

fn validate<'a>(
    abi: Abi,
    block: Block,
    image: &'a [u8],
    data: &'a [u8],
    p: Program,
) -> Result<Typed<'a>, packed::Fault> {
    let expected = p.as_bytes();
    if image.len() != expected.len() {
        return Err(packed::Fault::CodeLength);
    }
    if let Some(i) = image.iter().zip(expected).position(|(a, b)| a != b) {
        return Err(packed::Fault::CodeByte(i));
    }
    packed::data_shape(packed::Layout::P64, data)?;
    Ok(Typed {
        block,
        abi,
        image,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use packed::Fault;
    #[test]
    fn widths_images_and_types() {
        let data = [0x78; 2048];
        let mut max = 0;
        for i in 0..=u8::MAX {
            assert_eq!(Block::new(i).is_some(), (2..=8).contains(&i));
            let Some(b) = Block::new(i) else { continue };
            for a in [Abi::Windows, Abi::SystemV] {
                let p = encode(a, b);
                let raw = p.as_bytes();
                max = max.max(raw.len());
                let t = check(a, b, raw, &data).unwrap();
                assert_eq!(
                    (t.abi(), t.block(), t.image(), t.data()),
                    (a, b, raw, data.as_slice())
                );
                for j in 0..raw.len() {
                    assert_eq!(
                        check(a, b, &raw[..j], &data).unwrap_err(),
                        Fault::CodeLength
                    );
                    for bit in 0..8 {
                        let mut m = p.clone();
                        m.bytes[j] ^= 1 << bit;
                        assert_eq!(
                            check(a, b, m.as_bytes(), &data).unwrap_err(),
                            Fault::CodeByte(j)
                        );
                    }
                }
                let mut long = [0; MAX_IMAGE + 1];
                long[..raw.len()].copy_from_slice(raw);
                assert!(check(a, b, &long[..raw.len() + 1], &data).is_err());
                for other in 2..=8 {
                    if other != i {
                        assert!(check(a, Block::new(other).unwrap(), raw, &data).is_err());
                    }
                }
                assert!(check(a, b, raw, &data[..2047]).is_err());
                assert!(check(a, b, raw, &[0; 2049]).is_err());
                let mut t = data;
                t[2047] = 1;
                assert_eq!(check(a, b, raw, &t).unwrap_err(), Fault::Reserved(2047));
            }
        }
        assert_eq!(max, MAX_IMAGE);
    }
}
