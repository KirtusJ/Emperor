//! SP01 in the same address space. No executable configuration, pipe,
//! ambient command lookup, or permission to install proposed bytes.
#![forbid(unsafe_code)]

use splendida::sp01;
use std::fmt;

/// An immutable copy of the exact SP01 request. Never re-open the original
/// path after verification. The bytes remain data throughout this API.
#[derive(Debug)]
pub struct Verified {
    limit: u32,
    bytes: [u8; 12],
    count: u8,
}

impl Verified {
    pub fn limit(&self) -> u32 {
        self.limit
    }
    pub fn native(&self) -> &[u8] {
        &self.bytes[..usize::from(self.count)]
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidLength(usize),
    Outside,
    Mismatch {
        x: u32,
        actual: bool,
        expected: bool,
    },
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength(n) => write!(f, "SP01 length {n} is unsupported"),
            Self::Outside => write!(f, "unrecognized System V predicate"),
            Self::Mismatch {
                x,
                actual,
                expected,
            } => write!(f, "at input {x} obtained {actual}, expected {expected}"),
        }
    }
}
impl std::error::Error for Error {}

/// The caller fixes the inclusive threshold independently. This binding
/// trusts its linked Splendida library and its calling process.
pub fn verify(limit: u32, native: &[u8]) -> Result<Verified, Error> {
    if !matches!(native.len(), 8 | 9 | 11 | 12) {
        return Err(Error::InvalidLength(native.len()));
    }
    let mut receipt = Verified {
        limit,
        bytes: [0; 12],
        count: native.len() as u8,
    };
    receipt.bytes[..native.len()].copy_from_slice(native);
    let proof = sp01::prove(limit, receipt.native()).map_err(|e| match e {
        sp01::Failure::Outside => Error::Outside,
        sp01::Failure::Mismatch {
            x,
            actual,
            expected,
        } => Error::Mismatch {
            x,
            actual,
            expected,
        },
    })?;
    if proof.limit() != limit || proof.source() != native {
        return Err(Error::Outside);
    }
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &[u8; include_bytes!("../../languages/x86-64/borrow.bin").len()] =
        include_bytes!("../../languages/x86-64/borrow.bin");

    #[test]
    fn copy_survives_changes() {
        let mut editor = *SOURCE;
        let checked = verify(10, &editor).unwrap();
        editor[2] = 12;
        assert_eq!(checked.limit(), 10);
        assert_eq!(checked.native(), SOURCE);
        assert_ne!(checked.native(), editor);
        assert_eq!(
            verify(10, &editor).unwrap_err(),
            Error::Mismatch {
                x: 11,
                actual: true,
                expected: false
            }
        );
        assert_eq!(
            verify(11, SOURCE).unwrap_err(),
            Error::Mismatch {
                x: 11,
                actual: false,
                expected: true
            }
        );
    }
    #[test]
    fn grammar_and_ends() {
        for k in [0, 1, 10, 126, 127, 128, 255, 256, u32::MAX - 1, u32::MAX] {
            let mut covered = 0;
            sp01::alternatives(k, |_, bytes| {
                covered += 1;
                let receipt = verify(k, bytes).unwrap();
                assert_eq!(receipt.limit(), k);
                assert_eq!(receipt.native(), bytes);
                assert!(matches!(verify(k ^ 1, bytes), Err(Error::Mismatch { .. })));
                let mut suffix = bytes.to_vec();
                suffix.push(0);
                assert!(verify(k, &suffix).is_err());
            });
            assert!(covered > 0);
        }
        for n in 0..=13 {
            let err = verify(0, &[0; 13][..n]).unwrap_err();
            assert_eq!(
                err,
                if matches!(n, 8 | 9 | 11 | 12) {
                    Error::Outside
                } else {
                    Error::InvalidLength(n)
                }
            );
        }
    }
}
