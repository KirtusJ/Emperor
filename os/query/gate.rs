//! A static, length-selected monitor model. Only the receiver chooses its shape.
//! Reads one body as data. The original profile must still reject the two new forms.
#![forbid(unsafe_code)]
#[path = "../invariant/monitor.rs"]
mod monitor;
use monitor::{DecodeError, Monitor, Op, Program, SIZE, START};
use splendida::invariant::{check, explore, Next, SearchError};
use std::io::{self, Read};
use std::process::ExitCode;

const LIVE: usize = 199;

fn original_profile() {
    let old = include_bytes!("../pbos.bin");
    Program::parse(&old[..SIZE]).expect("original sector");
    for arg in [0xd0, 0xf0] {
        let mut trial = *old;
        // Replace mov al,ah at offset 146 with one of the two new instructions.
        assert_eq!(&trial[146..148], &[0x88, 0xe0]);
        trial[147] = arg;
        assert!(matches!(
            Program::parse(&trial[..SIZE]),
            Err(DecodeError::Outside(146))
        ));
    }
}

fn main() -> io::Result<ExitCode> {
    original_profile();
    let print = match std::env::args_os().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [flag] if flag == "--graph" => true,
        _ => return Ok(ExitCode::from(2)),
    };
    let mut input = Vec::with_capacity(LIVE + 1);
    io::stdin()
        .take((LIVE + 1) as u64)
        .read_to_end(&mut input)?;
    let p = match Monitor::<LIVE>::parse(&input) {
        Ok(p) => p,
        Err(e) => {
            println!("outside {e:?}");
            return Ok(ExitCode::FAILURE);
        }
    };
    let mut scratch = [START; 768];
    let reached = match explore(START, &mut scratch, |s| p.step(s)) {
        Ok(states) => states,
        Err(SearchError::Local { at, reason }) => {
            println!("refused {} {reason:?} depth={}", at.pc, at.depth());
            return Ok(ExitCode::FAILURE);
        }
        Err(SearchError::Capacity) => {
            println!("no verdict, capacity exhausted");
            return Ok(ExitCode::from(2));
        }
    };
    check(START, reached, |s| p.step(s)).expect("internal closure disagreement");
    let mut peak = 0;
    let mut edges = 0;
    for (i, &s) in reached.iter().enumerate() {
        let (_, op) = p.instruction(s.pc).unwrap();
        let frame = if matches!(op, Op::Key | Op::Video) {
            3
        } else {
            0
        };
        peak = peak.max(s.depth() + frame);
        if print {
            let (a, b, c, d) = s.fields();
            println!("state {a} {b} {c} {d}");
        }
        let mut record = |to| {
            let dest = reached.iter().position(|s| *s == to).unwrap();
            if print {
                println!("edge {i} {dest}");
            }
            edges += 1;
        };
        match p.step(s).unwrap() {
            Next::One(t) => record(t),
            Next::Both(t, u) => {
                record(t);
                record(u);
            }
            Next::Stop => panic!("unexpected stop"),
        }
    }
    assert!(peak <= 8);
    println!("closed {} {edges} {}", reached.len(), peak * 2);
    Ok(ExitCode::SUCCESS)
}
