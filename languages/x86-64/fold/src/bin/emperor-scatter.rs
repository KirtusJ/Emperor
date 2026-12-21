//! Build or check an inert EW01 image. No submitted code ever runs.
#![forbid(unsafe_code)]
use emperor_fold::{check, scatter, Abi, MAX_IMAGE};
use std::{
    env,
    fs::File,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};

fn get(r: impl Read, max: usize) -> io::Result<Vec<u8>> {
    let mut v = Vec::new();
    r.take((max + 1) as u64).read_to_end(&mut v)?;
    Ok(v)
}
fn run() -> io::Result<u8> {
    let mut args = env::args_os().skip(1);
    let emit = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("derive") => true,
        Some("check") => false,
        _ => return Ok(3),
    };
    let abi = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("sysv") => Abi::SystemV,
        Some("windows") => Abi::Windows,
        _ => return Ok(3),
    };
    let Some(name) = args.next() else {
        return Ok(3);
    };
    if args.next().is_some()
        || (if emit {
            io::stdout().is_terminal()
        } else {
            io::stdin().is_terminal()
        })
    {
        return Ok(3);
    }
    let file = File::open(name)?;
    if !file.metadata()?.is_file() {
        return Ok(3);
    }
    let input = get(file, MAX_IMAGE)?;
    let src = match check(abi, &input) {
        Ok(x) => x,
        Err(e) => {
            writeln!(io::stderr(), "source {e:?}")?;
            return Ok(2);
        }
    };
    if emit {
        let v = scatter::encode(&src);
        let mut w = io::stdout().lock();
        w.write_all(v.as_bytes())?;
        w.flush()?;
    } else {
        let raw = get(io::stdin().lock(), scatter::MAX_IMAGE)?;
        if let Err(e) = scatter::check(&src, &raw) {
            writeln!(io::stderr(), "EW01 {e:?}")?;
            return Ok(1);
        }
    }
    Ok(0)
}
fn main() -> ExitCode {
    ExitCode::from(run().unwrap_or(3))
}
