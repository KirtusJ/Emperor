//! Emit or type inert grouped instruction bytes. No permissions, no calls.
#![forbid(unsafe_code)]
use emperor_fold::{
    grouped::{self, Block},
    Abi,
};
use std::{
    env,
    fs::File,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};

fn run() -> io::Result<u8> {
    let mut it = env::args_os().skip(1);
    let emit = match it.next().as_deref().and_then(|s| s.to_str()) {
        Some("emit") => true,
        Some("check") => false,
        _ => return Ok(3),
    };
    let abi = match it.next().as_deref().and_then(|s| s.to_str()) {
        Some("sysv") => Abi::SystemV,
        Some("windows") => Abi::Windows,
        _ => return Ok(3),
    };
    let block = match it
        .next()
        .as_deref()
        .and_then(|s| s.to_str())
        .map(str::as_bytes)
    {
        Some([k @ b'2'..=b'8']) => Block::new(k - b'0').unwrap(),
        _ => return Ok(3),
    };
    if emit {
        let mut out = io::stdout().lock();
        if it.next().is_some() || out.is_terminal() {
            return Ok(3);
        }
        out.write_all(grouped::encode(abi, block).as_bytes())?;
        out.flush()?;
        return Ok(0);
    }
    let Some(code) = it.next() else { return Ok(3) };
    let input = io::stdin();
    if it.next().is_some() || input.is_terminal() {
        return Ok(3);
    }
    let f = File::open(code)?;
    if !f.metadata()?.is_file() {
        return Ok(3);
    }
    let mut image = Vec::new();
    let mut data = Vec::new();
    f.take(grouped::MAX_IMAGE as u64 + 1)
        .read_to_end(&mut image)?;
    input.lock().take(2049).read_to_end(&mut data)?;
    match grouped::check(abi, block, &image, &data) {
        Ok(_) => Ok(0),
        Err(e) => {
            writeln!(io::stderr().lock(), "{e:?}")?;
            Ok(2)
        }
    }
}
fn main() -> ExitCode {
    ExitCode::from(run().unwrap_or(3))
}
