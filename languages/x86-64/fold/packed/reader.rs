//! Count a stream using one of the verified layouts and the host ABI.
//! Operate on files and stdin only. Caller-supplied code is never loaded.
#![forbid(unsafe_code)]

use emperor_linked::{Abi, Aligned, Binding, Layout};
use splendida::{events::Audit, fold::Table, packed::MAX_POLICY};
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

fn read_retry(input: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    loop {
        match input.read(buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => return result,
        }
    }
}

fn exact_rows(input: &mut impl Read, rows: &mut [u8]) -> io::Result<bool> {
    match input.read_exact(rows) {
        Ok(()) => Ok(read_retry(input, &mut [0])? == 0),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(e),
    }
}

fn request(mode: &std::ffi::OsStr, arg: &std::ffi::OsStr) -> Option<(u64, bool)> {
    let check = match mode.to_str()? {
        "select" => false,
        "verify-select" => true,
        _ => return None,
    };
    let text = arg.to_str()?;
    if text.len() > 20
        || (text.len() > 1 && text.starts_with('0'))
        || !text.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some((text.parse().ok()?, check))
}

fn query(
    b: Binding<'_>,
    k: u64,
    check: bool,
    mut input: impl Read,
    mut out: impl Write,
) -> io::Result<u8> {
    let table = if check {
        match Table::parse(b.evidence().policy()) {
            Ok(p) => Some(p),
            Err(_) => return Ok(2),
        }
    } else {
        None
    };
    let mut audit = table.as_ref().map(|t| Audit::start(t, k));
    let mut live = b.query(k);
    let mut buf = [0; 32768];
    loop {
        let n = read_retry(&mut input, &mut buf)?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        let Ok(v) = live.push(chunk) else {
            return Ok(1);
        };
        if let Some(a) = &mut audit {
            if a.verify(chunk, v).is_err() {
                return Ok(1);
            }
        }
    }
    let v = live.report();
    if audit.is_some_and(|a| a.accepted() != v) {
        return Ok(1);
    }
    write!(out, "{}\t{}\t{}\t", v.length, v.count, v.state)?;
    if let Some(i) = v.offset {
        writeln!(out, "{i}")?;
    } else {
        writeln!(out, "-")?;
    }
    out.flush()?;
    Ok(0)
}

fn run() -> io::Result<u8> {
    let mut args = env::args_os().skip(1);
    let mode = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("p32") => Layout::P32,
        Some("p64") => Layout::P64,
        _ => return Ok(3),
    };
    let (Some(tp), Some(dp)) = (args.next(), args.next()) else {
        return Ok(3);
    };
    let op = match (args.next(), args.next(), args.next()) {
        (None, None, None) => None,
        (Some(op), Some(k), None) => match request(&op, &k) {
            Some(q) => Some(q),
            None => return Ok(3),
        },
        _ => return Ok(3),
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
    if !exact_rows(&mut data, rows)? {
        return Ok(2);
    }
    let bound = match Binding::check(mode, HOST, &policy, rows) {
        Ok(v) => v,
        Err(e) => {
            writeln!(io::stderr().lock(), "refused {e:?}")?;
            return Ok(2);
        }
    };
    if let Some((k, check)) = op {
        return query(bound, k, check, stdin.lock(), io::stdout().lock());
    }
    let mut reader = bound.start();
    let mut input = stdin.lock();
    let mut buf = [0; 32768];
    loop {
        let n = read_retry(&mut input, &mut buf)?;
        if n == 0 {
            break;
        }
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

#[test]
fn interruption_before_the_trailing_byte_preserves_the_decision() {
    use io::ErrorKind::{Interrupted, PermissionDenied};

    struct Tail(u8, Result<usize, io::ErrorKind>);
    impl Read for Tail {
        fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
            if self.0 > 0 {
                self.0 -= 1;
                return Err(Interrupted.into());
            }
            let n = self.1?;
            dst[..n].fill(7);
            Ok(n)
        }
    }
    for (tail, expected) in [
        (Ok(0), Ok(true)),
        (Ok(1), Ok(false)),
        (Err(PermissionDenied), Err(PermissionDenied)),
    ] {
        let mut input = b"ok".as_slice().chain(Tail(3, tail));
        let mut rows = [0; 2];
        assert_eq!(
            exact_rows(&mut input, &mut rows).map_err(|e| e.kind()),
            expected
        );
        assert_eq!(&rows, b"ok");
    }
    assert!(!exact_rows(&mut b"x".as_slice(), &mut [0; 2]).unwrap());
}
