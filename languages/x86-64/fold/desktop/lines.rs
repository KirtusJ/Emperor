//! Count exact CR LF byte pairs from standard input.
#![deny(unsafe_op_in_unsafe_fn)]
mod counter;

use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    if std::env::args_os().nth(1).is_some() {
        return Err(io::Error::other(
            "expected only a byte stream on standard input",
        ));
    }
    if !counter::linked() {
        return Err(io::Error::other("fixed counter was not linked"));
    }
    let mut field = counter::CrlfCounter::default();
    let mut input = io::stdin().lock();
    let mut data = [0u8; 32768];
    loop {
        match input.read(&mut data) {
            Ok(0) => break,
            Ok(n) => field
                .update(&data[..n])
                .ok_or_else(|| io::Error::other("event total exceeds u64"))?,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    let mut out = io::stdout().lock();
    writeln!(out, "{}", field.finish().0)?;
    out.flush()
}
