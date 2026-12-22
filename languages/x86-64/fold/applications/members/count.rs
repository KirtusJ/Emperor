//! Stream mode for the rechecked member counter. See race/README.md.
pub mod linked;
pub mod masks;
pub mod rechecked;
use std::io::{self, Read};

fn scan(mut input: impl Read) -> io::Result<(u8, u64)> {
    let reader = rechecked::Reader::new().ok_or_else(|| io::Error::other("binding failed"))?;
    let mut source = [0u8; rechecked::CAP];
    let mut tmp = [0u8; rechecked::CAP];
    let mut result = (0u8, 0u64);
    loop {
        let n = match input.read(&mut source) {
            Ok(0) => return Ok(result),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let (s, hits) = reader
            .count(result.0, &source[..n], &mut tmp)
            .ok_or_else(|| io::Error::other("reduction or result rejected"))?;
        result = (
            s,
            result
                .1
                .checked_add(u64::from(hits))
                .ok_or_else(|| io::Error::other("count overflow"))?,
        );
    }
}

fn main() -> io::Result<()> {
    use std::io::Write;
    let (state, n) = scan(io::stdin().lock())?;
    let mut out = io::stdout().lock();
    writeln!(out, "{state} {n}")?;
    out.flush()
}
