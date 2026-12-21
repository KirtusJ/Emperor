//! Type a fixed leaf and its separate data argument. No installation step.
#![forbid(unsafe_code)]
use emperor_fold::{
    packed::{check, Layout, MAX_IMAGE},
    Abi,
};
use std::{
    env,
    fs::File,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};

fn run() -> io::Result<u8> {
    let mut args = env::args_os().skip(1);
    let layout = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("p32") => Layout::P32,
        Some("p64") => Layout::P64,
        _ => return Ok(3),
    };
    let abi = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("sysv") => Abi::SystemV,
        Some("windows") => Abi::Windows,
        _ => return Ok(3),
    };
    let Some(path) = args.next() else {
        return Ok(3);
    };
    let input = io::stdin();
    if args.next().is_some() || input.is_terminal() {
        return Ok(3);
    }
    let f = File::open(path)?;
    if !f.metadata()?.is_file() {
        return Ok(3);
    }
    let mut code = Vec::with_capacity(MAX_IMAGE + 1);
    f.take((MAX_IMAGE + 1) as u64).read_to_end(&mut code)?;
    let mut data = Vec::with_capacity(layout.bytes() + 1);
    input
        .lock()
        .take((layout.bytes() + 1) as u64)
        .read_to_end(&mut data)?;
    if let Err(e) = check(layout, abi, &code, &data) {
        writeln!(io::stderr().lock(), "{layout:?}\t{e:?}")?;
        return Ok(2);
    }
    Ok(0)
}

fn main() -> ExitCode {
    ExitCode::from(run().unwrap_or(3))
}
