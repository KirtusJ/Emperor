//! Unchanged source uses a resident table. For a fixed build replace the
//! FIXED marker and its false literal with true, and NEXT and EMIT with
//! trusted Boolean expressions on the old state s and the input byte b.
//! The worker itself receives only binary data, never source or code.
//! Command 1 carries p, then 512 required and 512 proposed bytes. Index
//! s * 256 + b stores next + 2 * event. Reply 0 accepts and 1 refuses.
//! Command 2 carries a little-endian u32 length and the suffix. Reply with
//! the suffix count as a little-endian u32 and one byte of final state.
//! Scanning without admission is a protocol error. EOF ends a complete job.
use std::io::{self, Read, Write};

const FIXED: bool = /*FIXED*/ false;
const LIMIT: usize = 1 << 20;
type Table = [u8; 512];

#[allow(unused_variables, unused_parens, unused_comparisons)]
fn literal(s: bool, b: u8) -> (bool, bool) {
    let next: bool = /*NEXT*/ false;
    let emit: bool = /*EMIT*/ false;
    (next, emit)
}

fn scan(table: &Table, mut s: bool, input: &[u8]) -> (u32, bool) {
    let mut count = 0u32;
    for &b in input {
        let (next, emit) = if FIXED {
            literal(s, b)
        } else {
            let cell = table[usize::from(s) * 256 + usize::from(b)];
            (cell & 1 != 0, cell & 2 != 0)
        };
        // No more than one event per byte and at most LIMIT bytes.
        count = count.wrapping_add(u32::from(emit));
        s = next;
    }
    (count, s)
}

fn accept(prefix: u8, required: &Table, proposed: &Table) -> bool {
    // The incumbent consumes the prefix from reset with no event and reaches 1.
    let mut valid = required[usize::from(prefix)] == 1;
    for i in 0..512 {
        let (events, next) = scan(proposed, i >= 256, &[i as u8]);
        let expected = required[i];
        valid &= expected <= 3 && proposed[i] <= 3 && expected == proposed[i];
        valid &= events == u32::from(expected >> 1) && u8::from(next) == (expected & 1);
    }
    valid
}

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut data = vec![0; LIMIT];
    let mut proposed = [0; 512];
    let mut ready = false;
    let mut cmd = [0];
    while input.read(&mut cmd)? != 0 {
        match cmd[0] {
            1 => {
                let mut prefix = [0];
                let mut required = [0; 512];
                input.read_exact(&mut prefix)?;
                input.read_exact(&mut required)?;
                input.read_exact(&mut proposed)?;
                // A refusal revokes the preceding round's permission to scan.
                ready = accept(prefix[0], &required, &proposed);
                output.write_all(&[u8::from(!ready)])?;
            }
            2 if ready => {
                let mut length = [0; 4];
                input.read_exact(&mut length)?;
                let n = u32::from_le_bytes(length) as usize;
                if n > LIMIT {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let suffix = &mut data[..n];
                input.read_exact(suffix)?;
                // Every query branches from the same one-byte prefix.
                let (count, state) = scan(&proposed, true, suffix);
                let [a, b, c, d] = count.to_le_bytes();
                output.write_all(&[a, b, c, d, u8::from(state)])?;
            }
            _ => return Err(io::ErrorKind::InvalidData.into()),
        }
        output.flush()?;
    }
    Ok(())
}
