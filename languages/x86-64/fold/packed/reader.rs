//! Count a stream using one of the verified layouts and the host ABI.
//! Operate on files and stdin only. Caller-supplied code is never loaded.
#![forbid(unsafe_code)]

use emperor_linked::{Abi, Aligned, Binding, Layout};
use splendida::packed::MAX_POLICY;
use std::{
    env,
    fs::File,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};

#[cfg(target_os = "windows")]
const HOST: Abi = Abi::Windows;
#[cfg(target_os = "linux")]
const HOST: Abi = Abi::SystemV;

fn run() -> io::Result<u8> {
    let mut args = env::args_os().skip(1);
    let mode = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("p32") => Layout::P32,
        Some("p64") => Layout::P64,
        _ => return Ok(3),
    };
    let (Some(tp), Some(dp), None) = (args.next(), args.next(), args.next()) else {
        return Ok(3);
    };
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Ok(3);
    }
    let ft = File::open(tp)?;
    let mut data = File::open(dp)?;
    if !ft.metadata()?.is_file() || !data.metadata()?.is_file() {
        return Ok(3);
    }
    let mut policy = Vec::new();
    ft.take((MAX_POLICY + 1) as u64).read_to_end(&mut policy)?;
    let mut dst = Aligned([0u8; 2048]);
    let rows = &mut dst.0[..mode.bytes()];
    match data.read_exact(rows) {
        Ok(()) => (),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(2),
        Err(e) => return Err(e),
    }
    if data.read(&mut [0])? != 0 {
        return Ok(2);
    }
    let bound = match Binding::check(mode, HOST, &policy, rows) {
        Ok(v) => v,
        Err(e) => {
            writeln!(io::stderr().lock(), "refused {e:?}")?;
            return Ok(2);
        }
    };
    let mut reader = bound.start();
    let mut input = stdin.lock();
    let mut buf = [0; 32768];
    loop {
        let n = match input.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if let Err(e) = reader.push(&buf[..n]) {
            writeln!(io::stderr().lock(), "refused {e:?}")?;
            return Ok(1);
        }
    }
    let v = reader.report();
    let mut out = io::stdout().lock();
    writeln!(out, "{}\t{}\t{}", v.length, v.count, v.state)?;
    out.flush()?;
    Ok(0)
}

fn main() -> ExitCode {
    ExitCode::from(run().unwrap_or(3))
}
