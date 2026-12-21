//! Check record width and describe the interpretation used by this reader.
//! The byte stream itself cannot tell us whether this is the right layout.

use std::{env, fs::File, io::{self, Read}, process::ExitCode};

fn inspect(mut input: impl Read) -> io::Result<()> {
    let mut lo = [u32::MAX; 3];
    let mut hi = [0u32; 3];
    let mut record = [0u8; 12];
    let mut count = 0u64;
    loop {
        match input.read(&mut record[..1]) {
            Ok(0) => break,
            Ok(_) => input.read_exact(&mut record[1..])?,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
        for (i, chunk) in record.chunks_exact(4).enumerate() {
            let x = u32::from_le_bytes(chunk.try_into().unwrap());
            lo[i] = lo[i].min(x);
            hi[i] = hi[i].max(x);
        }
        count += 1;
    }
    if count == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "empty input"));
    }
    println!("records={count} width=12 header=none padding=none");
    for (i, label) in ["body_bytes", "normalized_characters", "returned_bytes"].iter().enumerate() {
        println!("offset={} u32le {} min={} max={}", 4 * i, label, lo[i], hi[i]);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().collect();
    if args.len() != 2 {
        eprintln!("usage: read FILE");
        return ExitCode::from(2);
    }
    match File::open(&args[1]).and_then(|f| inspect(io::BufReader::new(f))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
