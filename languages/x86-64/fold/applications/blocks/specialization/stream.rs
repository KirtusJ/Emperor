//! Consume data from stdin. The only code called is linked at build time.
//! No dynamic code or external certificate loader. Input is binary.
pub mod compact;
#[path = "../fixed.rs"]
pub mod original;
use emperor_fold as emperor;
use splendida::fold::{
    check,
    stream::{Request, Stream},
    Abi, Checked,
};
use std::{
    env,
    io::{self, Read, Write},
    process::ExitCode,
};

const POLICY: &[u8] = include_bytes!("../blocks.ft01");
const FIRST_W: &[u8] = include_bytes!("../windows.bin");
const FIRST_S: &[u8] = include_bytes!("../sysv.bin");
const SHORT_W: &[u8] = include_bytes!("windows.bin");
const SHORT_S: &[u8] = include_bytes!("sysv.bin");

fn choose(
    abi: Abi,
    img: &'static [u8],
    map: &'static [u8],
) -> Result<Checked<'static>, &'static str> {
    let convention = match abi {
        Abi::SystemV => emperor::Abi::SystemV,
        Abi::Windows => emperor::Abi::Windows,
    };
    emperor::check(convention, img).map_err(|_| "static profile")?;
    check(abi, img, POLICY, map).map_err(|_| "state representation")
}

fn set() -> Result<[Checked<'static>; 4], &'static str> {
    Ok([
        choose(Abi::Windows, FIRST_W, include_bytes!("../windows.sf01"))?,
        choose(Abi::SystemV, SHORT_S, include_bytes!("sysv.sf01"))?,
        choose(Abi::SystemV, FIRST_S, include_bytes!("../sysv.sf01"))?,
        choose(Abi::Windows, SHORT_W, include_bytes!("windows.sf01"))?,
    ])
}

/// Compare only with this build's fixed inputs. Never jump into the image.
fn local(r: Request<'_>) -> Option<u64> {
    if r.profile != splendida::fold::Profile::Ef01 {
        return None;
    }
    let n = u32::try_from(r.input.len()).ok()?;
    let p = r.input.as_ptr();
    let s = r.seed;
    // SAFETY: only the four reviewed leaf symbols are reachable here.
    // Each receives the matching ABI, in-domain seed, and a live immutable
    // slice covering every load. Empty calls skip all input accesses.
    // No writes, no external calls or reads beyond n. See the byte layouts.
    unsafe {
        match (r.abi, r.image) {
            (Abi::Windows, FIRST_W) if original::STATES.contains(&s) => {
                Some(original::blocks_win(p, n, s))
            }
            (Abi::SystemV, FIRST_S) if original::STATES.contains(&s) => {
                Some(original::blocks_sysv(p, n, s))
            }
            (Abi::Windows, SHORT_W) if compact::STATES.contains(&s) => {
                Some(compact::compact_win(p, n, s))
            }
            (Abi::SystemV, SHORT_S) if compact::STATES.contains(&s) => {
                Some(compact::compact_sysv(p, n, s))
            }
            _ => None,
        }
    }
}

fn scan(r: &mut impl Read, size: usize) -> Result<(u64, u64, u8), &'static str> {
    if !(1..=65536).contains(&size) {
        return Err("chunk size out of range");
    }
    let codes = set()?;
    let mut scan = Stream::new(&codes[0]).map_err(|_| "policy")?;
    let mut buf = vec![0; size];
    let mut index = 0;
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err("input"),
        };
        let bytes = buf.get(..n).ok_or("overlong read")?;
        scan.check(&codes[index], scan.offset(), bytes, local)
            .map_err(|_| "chunk result")?;
        index = (index + 1) % codes.len();
    }
    Ok((scan.offset(), scan.events(), scan.state()))
}

fn run() -> Result<(), &'static str> {
    const USAGE: &str = "usage: stream [1..65536] < input";
    let mut args = env::args_os().skip(1);
    let size = match args.next() {
        Some(s) => {
            let digits = s.to_str().ok_or(USAGE)?;
            if digits.len() > 5
                || digits.starts_with('0')
                || !digits.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(USAGE);
            }
            digits.parse().map_err(|_| USAGE)?
        }
        None => 16384,
    };
    if args.next().is_some() {
        return Err(USAGE);
    }
    let (n, count, state) = scan(&mut io::stdin().lock(), size)?;
    writeln!(
        io::stdout().lock(),
        "replayed bytes={n} completed={count} state={state}"
    )
    .map_err(|_| "output")
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(io::stderr().lock(), "{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_ordered_switches() {
        let codes = set().unwrap();
        let parts = [b"".as_slice(), b"/", b"/*", b"/**"];
        let mut runs = 0;
        for first in &codes {
            for second in &codes {
                for part in parts {
                    for b in 0..=255u8 {
                        let mut s = Stream::new(first).unwrap();
                        s.check(first, 0, part, local).unwrap();
                        s.check(second, s.offset(), &[], local).unwrap();
                        s.check(second, s.offset(), &[b], local).unwrap();
                        assert_eq!(s.events(), u64::from(part == b"/**" && b == b'/'));
                        runs += 1;
                    }
                }
            }
        }
        assert_eq!(runs, 16384);
    }

    #[test]
    fn first_split_and_short_reads() {
        struct Short<'a> {
            input: &'a [u8],
            interrupt: bool,
        }
        impl Read for Short<'_> {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                self.interrupt = !self.interrupt;
                if self.interrupt {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                self.input.read(&mut out[..1])
            }
        }
        for (data, total, end) in [
            (b"/*/".as_slice(), 0, 2),
            (b"/**/", 1, 0),
            (b"/**//**//", 2, 1),
        ] {
            let mut src = Short {
                input: data,
                interrupt: false,
            };
            assert_eq!(scan(&mut src, 64), Ok((data.len() as u64, total, end)));
        }
    }

    #[test]
    fn failure_after_progress_returns_no_summary() {
        struct Fail(bool);
        impl Read for Fail {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                if self.0 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                self.0 = true;
                out[..4].copy_from_slice(b"/**/");
                Ok(4)
            }
        }
        assert_eq!(scan(&mut Fail(false), 4), Err("input"));
    }
}
