//! Count members of a known well-formed UTF-8 JSON text.
//! Counts duplicate names. This is not a JSON validator.
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
)))]
compile_error!("the binding requires x86-64 Linux or Windows");
mod linked;
use linked::Entry;
use splendida::fold::stream::Stream;
use std::io::{self, Read, Write};

fn count(
    entry: &Entry,
    mut from: impl Read,
    mut output: impl Write,
    indexed: bool,
) -> io::Result<()> {
    let mut buf = [0u8; 4096];
    let code = entry.proof();
    let mut stream = Stream::new(code).map_err(|_| io::Error::other("invalid table"))?;
    // The reader holds only one mutable view of the accepted prefix.
    macro_rules! feed {
        ($reader:ident) => {
            loop {
                let n = match from.read(&mut buf) {
                    Ok(0) => break,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    v => v?,
                };
                $reader
                    .check(code, $reader.offset(), &buf[..n], |r| entry.report(r))
                    .map_err(|_| io::Error::other("count or state disagrees"))?;
            }
        };
    }
    if indexed {
        let mut fast = stream
            .indexed()
            .map_err(|_| io::Error::other("cannot prepare table index"))?;
        feed!(fast);
    } else {
        feed!(stream);
    }
    if stream.state() != 0 {
        return Err(io::Error::other("unfinished string"));
    }
    writeln!(output, "{}", stream.events())?;
    output.flush()
}

#[cfg(not(test))]
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let indexed = match args.next() {
        None => false,
        Some(x) if x == "--indexed" && args.next().is_none() => true,
        _ => return Err(io::Error::other("usage: members [--indexed] < VALID.json")),
    };
    let e = Entry::native().ok_or_else(|| io::Error::other("program refused"))?;
    count(&e, io::stdin().lock(), io::stdout().lock(), indexed)
}
#[cfg(test)]
mod tests;
