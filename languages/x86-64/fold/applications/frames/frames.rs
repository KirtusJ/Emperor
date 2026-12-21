//! Count candidate spans on raw standard input. No checksum or payload processing.
mod linked;
mod migration;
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
    let mut args = std::env::args_os().skip(1);
    let Some(mode) = args.next() else {
        return count(io::stdin().lock(), io::stdout().lock());
    };
    let pos = args.next().and_then(|x| {
        x.to_str()
            .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|n| n.parse::<u64>().ok())
    });
    if let Some(at) = pos.filter(|_| mode == "--detail-at" && args.next().is_none()) {
        let abi = if cfg!(windows) {
            Abi::Windows
        } else {
            Abi::SystemV
        };
        return migration::describe(io::stdin().lock(), io::stdout().lock(), at, abi);
    }
    Err(io::Error::other(
        "usage: frames [--detail-at BYTE_OFFSET] < INPUT",
    ))
}

#[cfg(test)]
mod switch_tests;
#[cfg(test)]
mod tests;
