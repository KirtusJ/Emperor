//! Offline type checker. This binary never executes its input.
#![forbid(unsafe_code)]
use emperor_fold::{check, register, Abi, MAX_IMAGE};
use std::{
    env,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};

fn run() -> io::Result<u8> {
    let mut args = env::args_os().skip(1);
    let report = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("check") => false,
        Some("explain") => true,
        _ => return Ok(3),
    };
    let mut target = args.next();
    let extended = target.as_deref() == Some(std::ffi::OsStr::new("er01"));
    if extended {
        target = args.next();
    }
    let abi = match target.as_deref().and_then(|s| s.to_str()) {
        Some("sysv") => Abi::SystemV,
        Some("windows") => Abi::Windows,
        _ => return Ok(3),
    };
    let stdin = io::stdin();
    let stdout = io::stdout();
    if args.next().is_some() || stdin.is_terminal() || (!report && stdout.is_terminal()) {
        return Ok(3);
    }
    let max = if extended {
        register::MAX_IMAGE
    } else {
        MAX_IMAGE
    };
    let mut bytes = Vec::with_capacity(max + 1);
    stdin
        .lock()
        .take((max + 1) as u64)
        .read_to_end(&mut bytes)?;
    let first;
    let second;
    let result = if extended {
        second = register::check(abi, &bytes);
        second.as_ref().map(|t| t.facts())
    } else {
        first = check(abi, &bytes);
        first.as_ref().map(|t| t.facts())
    };
    let facts = match result {
        Err(err) => {
            writeln!(
                io::stderr().lock(),
                "{}\t{}\t{:?}",
                if extended { "ER01" } else { "EF01" },
                err.offset,
                err.reason
            )?;
            return Ok(2);
        }
        Ok(code) => code,
    };
    let mut output = stdout.lock();
    if report {
        writeln!(output, "offset\tbytes\tr8\tr10\tr11\tevent_consumed")?;
        for f in facts {
            let [x, y, z] = f.lanes;
            writeln!(
                output,
                "{}\t{}\t{x:?}\t{y:?}\t{z:?}\t{}",
                f.offset, f.size, f.emitted
            )?;
        }
    } else {
        output.write_all(&bytes)?;
    }
    output.flush()?;
    Ok(0)
}

fn main() -> ExitCode {
    ExitCode::from(run().unwrap_or(3))
}
