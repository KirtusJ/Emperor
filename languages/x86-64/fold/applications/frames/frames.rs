//! Count candidate spans on raw standard input. No checksum or payload processing.
mod linked;
use linked::Entry;
use splendida::fold::{stream::Stream, Abi};
use std::io::{self, Read, Write};

fn count(mut source: impl Read, mut dest: impl Write) -> io::Result<()> {
    let entry = Entry::check(if cfg!(windows) {
        Abi::Windows
    } else {
        Abi::SystemV
    })
    .ok_or_else(|| io::Error::other("static binding refused"))?;
    let mut reader = Stream::new(entry.proof()).map_err(|_| io::Error::other("invalid policy"))?;
    let mut buf = [0; 8191];
    loop {
        match source.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => reader
                .check(entry.proof(), reader.offset(), &buf[..n], |r| {
                    entry.report(r)
                })
                .map_err(|_| io::Error::other("inconsistent result"))?,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    writeln!(dest, "{}", reader.events())?;
    dest.flush()
}

#[cfg(not(test))]
fn main() -> io::Result<()> {
    if std::env::args_os().len() != 1 {
        return Err(io::Error::other("expected binary standard input"));
    }
    count(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests;
