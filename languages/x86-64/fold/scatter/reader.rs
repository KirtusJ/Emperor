//! Fixed program indexer for byte streams. Never accepts executable code.
#![forbid(unsafe_code)]
use emperor_index::{Abi, Decision, Index, Task};
use emperor_parallel::{Audit, Parallel, MAX_WORKERS};
use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;

fn batch(source: &mut impl Read, data: &mut [u8], fill: bool) -> io::Result<usize> {
    let mut size = 0;
    while size < data.len() {
        match source.read(&mut data[size..]) {
            Ok(0) => break,
            Ok(n) => {
                size += n;
                if !fill {
                    break;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(size)
}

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
    let jobs = match args.next() {
        None => None,
        Some(key) if key == "--jobs" => {
            let arg = args.next();
            let Some(text) = arg.as_ref().and_then(|s| s.to_str()) else {
                return Ok(3);
            };
            let Ok(n) = text.parse::<usize>() else {
                return Ok(3);
            };
            if !(1..=MAX_WORKERS).contains(&n) || n.to_string() != text {
                return Ok(3);
            }
            Some(n)
        }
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
    // Opt in to throughput at the cost of extra storage and read-ahead.
    let limit = if jobs.is_some() { 1 << 20 } else { 16384 };
    let mut data = vec![0; limit];
    let mut slots = vec![0; limit];
    let mut plans = [None, None];
    let mut saved = if jobs.is_none() && verify {
        vec![0; limit]
    } else {
        Vec::new()
    };
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut source = io::stdin().lock();
    let (mut state, mut base) = (0, 0u64);
    loop {
        let n = batch(&mut source, &mut data, jobs.is_some())?;
        if n == 0 {
            break;
        }
        let Some(end) = base.checked_add(n as u64) else {
            return Ok(1);
        };
        let v = if let Some(workers) = jobs {
            let Some(plan) = plans.get_mut(usize::from(state)) else {
                return Ok(1);
            };
            if plan.is_none() {
                let Ok(p) = Parallel::bind(&tool, state) else {
                    return Ok(2);
                };
                *plan = Some(p);
            }
            let Some(binding) = plan else { return Ok(2) };
            let mode = if verify {
                Audit::Replay
            } else {
                Audit::Structural
            };
            let Ok(result) = binding.collect(&data[..n], workers, mode, &mut slots) else {
                return Ok(1);
            };
            result
        } else {
            let trial = if verify {
                saved.copy_from_slice(&slots);
                tool.compare(state, &data[..n], &saved, &mut slots)
            } else {
                tool.positions(state, &data[..n], &mut slots)
            };
            let Ok(Decision::Written(v)) = trial else {
                return Ok(1);
            };
            v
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
            "usage: emperor-index lf-byte|gzip-magic-end|qa-run index|verify [--jobs 1..32] < bytes"
        );
    }
    ExitCode::from(code)
}
