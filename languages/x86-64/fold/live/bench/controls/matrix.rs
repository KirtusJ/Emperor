//! Persistent four-row first-fault control. See Matrix.md for the wire format.
use std::io::{self, Read, Write};

const LIMIT: usize = 1 << 20;
const FAULT: u8 = 4;
const FIXED: &[u8] = &[/*MATRIX*/ 255];
const _: () = assert!(FIXED.len() == 1 || FIXED.len() == 16);
type Dense = [u16; 4 * 256];

// One nibble per transition. Only the fixed build uses this constant.
const PACKED: u64 = {
    let mut word = 0;
    let mut i = 0;
    while i < FIXED.len() {
        word |= (FIXED[i] as u64) << (4 * i);
        i += 1;
    }
    word
};

fn scan(table: &Dense, initial: u8, data: &[u8]) -> (u8, u8) {
    if initial == FAULT {
        return (0, FAULT);
    }
    if FIXED.len() == 16 {
        let mut state = initial;
        for &x in data {
            if x >= 4 {
                return (1, FAULT);
            }
            state = ((PACKED >> (16 * state + 4 * x)) & 15) as u8;
            if state == FAULT {
                return (1, FAULT);
            }
        }
        (0, state)
    } else {
        // Each entry already contains the next row offset.
        let mut row = usize::from(initial) << 8;
        for &x in data {
            row = usize::from(table[row | usize::from(x)]);
            if row == 4 * 256 {
                return (1, FAULT);
            }
        }
        (0, (row >> 8) as u8)
    }
}

fn admit(required: &[u8; 16], proposal: &[u8; 16]) -> Option<Dense> {
    if required.iter().chain(proposal).any(|&s| s > FAULT)
        || (FIXED.len() == 16 && FIXED != proposal)
    {
        return None;
    }
    let mut candidate = [4 * 256; 4 * 256];
    if FIXED.len() != 16 {
        for (i, &s) in proposal.iter().enumerate() {
            candidate[(i / 4) * 256 + i % 4] = u16::from(s) << 8;
        }
    }
    let mut valid = true;
    for s in 0..=FAULT {
        for x in 0..=u8::MAX {
            let next = if s < FAULT && x < 4 {
                required[usize::from(s * 4 + x)]
            } else {
                FAULT
            };
            let event = u8::from(s != FAULT && next == FAULT);
            valid &= scan(&candidate, s, &[x]) == (event, next);
        }
    }
    valid.then_some(candidate)
}

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut buffer = vec![0u8; LIMIT];
    let mut active = None;
    let mut cmd = [0];
    while input.read(&mut cmd)? != 0 {
        match cmd[0] {
            1 => {
                let mut required = [0; 16];
                let mut proposal = [0; 16];
                input.read_exact(&mut required)?;
                input.read_exact(&mut proposal)?;
                if let Some(candidate) = admit(&required, &proposal) {
                    active = Some(candidate);
                    output.write_all(&[0])?;
                } else {
                    output.write_all(&[1])?;
                }
            }
            2 => {
                let table = active.as_ref().ok_or(io::ErrorKind::InvalidData)?;
                let mut header = [0; 5];
                input.read_exact(&mut header)?;
                let [initial, a, b, c, d] = header;
                let n = u32::from_le_bytes([a, b, c, d]) as usize;
                if initial > FAULT || n > LIMIT {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let data = &mut buffer[..n];
                input.read_exact(data)?;
                let (event, state) = scan(table, initial, data);
                output.write_all(&[event, 0, 0, 0, state])?;
            }
            _ => return Err(io::ErrorKind::InvalidData.into()),
        }
        output.flush()?;
    }
    Ok(())
}
