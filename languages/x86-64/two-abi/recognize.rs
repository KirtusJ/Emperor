//! Standalone recognizer for two unsigned predicate conventions.
//! This module uses only core. No submitted bytes are executed.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abi {
    SystemV,
    Win64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Outside,
    WrongConvention {
        found: Abi,
    },
    Mismatch {
        x: u32,
        actual: bool,
        expected: bool,
    },
    Accepted,
}

/// Read one complete encoded function. A cutoff in 0..=2^32 separates the
/// last true case from the first false one even for the two constant bodies.
fn decode(bytes: &[u8]) -> Option<(Abi, u64)> {
    // Consume the whole shape. The ModR/M octet must encode r/m32 for
    // EDI or ECX, register-direct addressing and the CMP extension.
    let (reg, field, inclusive) = match bytes {
        [0x31, 0xc0, 0x83, reg, b, 0x0f, cond @ (0x92 | 0x96), 0xc0, 0xc3] => {
            (*reg, core::slice::from_ref(b), *cond == 0x96)
        }
        [0x31, 0xc0, 0x81, reg, _, _, _, _, 0x0f, cond @ (0x92 | 0x96), 0xc0, 0xc3] => {
            (*reg, &bytes[4..8], *cond == 0x96)
        }
        [0x83, reg, b, 0x19, 0xc0, 0xf7, 0xd8, 0xc3] => (*reg, core::slice::from_ref(b), false),
        [0x81, reg, _, _, _, _, 0x19, 0xc0, 0xf7, 0xd8, 0xc3] => (*reg, &bytes[2..6], false),
        _ => return None,
    };
    let found = match reg {
        0xff => Abi::SystemV,
        0xf9 => Abi::Win64,
        _ => return None,
    };
    let constant = match *field {
        [b] if b < 128 => u32::from(b),
        [b] => 0xffff_ff00 | u32::from(b),
        [a, b, c, d] => u32::from_le_bytes([a, b, c, d]),
        _ => return None,
    };
    Some((found, u64::from(constant) + u64::from(inclusive)))
}

/// The caller selects both the register convention and an inclusive limit.
/// A constant boolean can be arithmetically valid under either convention
/// while still violating the requested structural contract.
pub fn check(abi: Abi, limit: u32, bytes: &[u8]) -> Verdict {
    let Some((found, cutoff)) = decode(bytes) else {
        return Verdict::Outside;
    };
    if abi != found {
        return Verdict::WrongConvention { found };
    }
    let want = u64::from(limit) + 1;
    match cutoff.cmp(&want) {
        core::cmp::Ordering::Equal => Verdict::Accepted,
        // Only the smaller value is converted back. It is strictly below 2^32.
        core::cmp::Ordering::Less => Verdict::Mismatch {
            x: cutoff as u32,
            actual: false,
            expected: true,
        },
        core::cmp::Ordering::Greater => Verdict::Mismatch {
            x: want as u32,
            actual: true,
            expected: false,
        },
    }
}
