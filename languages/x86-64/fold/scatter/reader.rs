//! Fixed program indexer for byte streams. Never accepts executable code.
#![forbid(unsafe_code)]
use emperor_index::{Abi, Decision, Index, Task};
use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;

fn run() -> io::Result<u8> {
    let mut args = std::env::args_os().skip(1);
    let task = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("lf-byte") => Task::Lines,
        Some("gzip-magic-end") => Task::Gzip,
        Some("qa-run") => Task::Pixel,
        _ => return Ok(3),
    };
    let verify = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("verify") => true,
        Some("index") => false,
        _ => return Ok(3),
    };
    if args.next().is_some() || io::stdin().is_terminal() {
        return Ok(3);
    }
    let abi = if cfg!(windows) {
        Abi::Windows
    } else {
        Abi::SystemV
    };
    let Ok(tool) = Index::bind(task, abi) else {
        return Ok(2);
    };
    const N: usize = 16384;
    let mut data = [0; N];
    let mut slots = [0; N];
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut source = io::stdin().lock();
    let (mut state, mut base) = (0, 0u64);
    loop {
        let n = match source.read(&mut data) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let Some(end) = base.checked_add(n as u64) else {
            return Ok(1);
        };
        let trial = if verify {
            let saved = slots;
            tool.compare(state, &data[..n], &saved, &mut slots)
        } else {
            tool.positions(state, &data[..n], &mut slots)
        };
        let Ok(Decision::Written(v)) = trial else {
            return Ok(1);
        };
        let mut prior = None;
        for &i in &slots[..v.count as usize] {
            if i as usize >= n || prior.is_some_and(|k| i <= k) {
                return Ok(1);
            }
            writeln!(output, "{}", base + u64::from(i))?;
            prior = Some(i);
        }
        state = v.state;
        base = end;
    }
    output.flush()?;
    Ok(0)
}

fn main() -> ExitCode {
    let code = run().unwrap_or(3);
    if code == 3 {
        let _ = writeln!(
            io::stderr(),
            "usage: emperor-index lf-byte|gzip-magic-end|qa-run index|verify < bytes"
        );
    }
    ExitCode::from(code)
}
