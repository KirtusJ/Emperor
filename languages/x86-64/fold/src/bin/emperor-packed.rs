//! Emit or check inert P32 and P64 images. No installation or execution.
#![forbid(unsafe_code)]
mod regular;
use emperor_fold::{
    packed::{self, Layout},
    Abi,
};
use std::{
    env,
    ffi::OsStr,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};

// Use the published plain images as templates. The receiver in packed.rs
// uses separate literals and checks the entire result before publication.
fn template(layout: Layout, abi: Abi) -> &'static [u8] {
    match (layout, abi) {
        (Layout::P32, Abi::SystemV) => include_bytes!("../../packed/p32-sysv.bin"),
        (Layout::P32, Abi::Windows) => include_bytes!("../../packed/p32-windows.bin"),
        (Layout::P64, Abi::SystemV) => include_bytes!("../../packed/p64-sysv.bin"),
        (Layout::P64, Abi::Windows) => include_bytes!("../../packed/p64-windows.bin"),
    }
}

fn emit(layout: Layout, abi: Abi, fenced: bool) -> io::Result<u8> {
    let mut out = io::stdout().lock();
    if out.is_terminal() {
        return Ok(3);
    }
    let mut code = template(layout, abi).to_vec();
    let blank = &[0u8; packed::MAX_DATA][..layout.bytes()];
    if packed::check(layout, abi, &code, blank).is_err() {
        return Ok(2);
    }
    if fenced {
        let load = match abi {
            Abi::SystemV => 20,
            Abi::Windows => 19,
        };
        // The zero-trip jump skips the fence as well. The loop jumps
        // three bytes farther back to execute it on every active round.
        code[load - 4] += 3;
        let back = code.len() - 15;
        code[back] -= 3;
        code.splice(load..load, [0x0f, 0xae, 0xe8]);
        if packed::check_fenced(layout, abi, &code, blank).is_err() {
            return Ok(2);
        }
    }
    out.write_all(&code)?;
    out.flush()?;
    Ok(0)
}

fn run() -> io::Result<u8> {
    let mut args = env::args_os().skip(1).peekable();
    let emitting = args.peek().is_some_and(|k| k == OsStr::new("emit"));
    if emitting {
        args.next();
    }
    let (layout, fenced) = match args.next().as_deref().and_then(OsStr::to_str) {
        Some("p32") => (Layout::P32, false),
        Some("p64") => (Layout::P64, false),
        Some("p32f") => (Layout::P32, true),
        Some("p64f") => (Layout::P64, true),
        _ => return Ok(3),
    };
    let abi = match args.next().as_deref().and_then(OsStr::to_str) {
        Some("sysv") => Abi::SystemV,
        Some("windows") => Abi::Windows,
        _ => return Ok(3),
    };
    if emitting {
        if args.next().is_some() {
            return Ok(3);
        }
        return emit(layout, abi, fenced);
    }
    let Some(path) = args.next() else {
        return Ok(3);
    };
    let input = io::stdin();
    if args.next().is_some() || input.is_terminal() {
        return Ok(3);
    }
    let f = regular::open(path)?;
    let mut code = Vec::with_capacity(packed::MAX_FENCED + 1);
    f.take(packed::MAX_FENCED as u64 + 1)
        .read_to_end(&mut code)?;
    let mut data = Vec::with_capacity(layout.bytes() + 1);
    input
        .lock()
        .take((layout.bytes() + 1) as u64)
        .read_to_end(&mut data)?;
    let accept = if fenced {
        packed::check_fenced
    } else {
        packed::check
    };
    if let Err(e) = accept(layout, abi, &code, &data) {
        writeln!(io::stderr().lock(), "{layout:?}\t{e:?}")?;
        return Ok(2);
    }
    Ok(0)
}
fn main() -> ExitCode {
    ExitCode::from(run().unwrap_or(3))
}
