//! Check the published monitor. No file is mapped for execution.
#![forbid(unsafe_code)]
mod monitor;
use monitor::{DecodeError, Fault, Op, Program, State, SIZE, START};
use splendida::invariant::{check, explore, Next, SearchError};
use std::collections::{BTreeMap, BTreeSet};

const IMAGE: &[u8; 512] = include_bytes!("../pbos.bin");
const LIMIT: usize = 768;

#[derive(Debug, PartialEq, Eq)]
enum ResultKind {
    Closed,
    Entry,
    Outside,
    Fault(Fault),
    Capacity,
}

fn classify(bytes: &[u8], storage: &mut [State]) -> ResultKind {
    let prog = match Program::parse(bytes) {
        Err(DecodeError::Entry) => return ResultKind::Entry,
        Err(DecodeError::Length | DecodeError::Outside(_)) => return ResultKind::Outside,
        Ok(p) => p,
    };
    match explore(START, storage, |s| prog.step(s)) {
        Err(SearchError::Local { reason, .. }) => ResultKind::Fault(reason),
        Err(SearchError::Capacity) => ResultKind::Capacity,
        Ok(states) => {
            check(START, states, |s| prog.step(s)).expect("candidate check failed");
            ResultKind::Closed
        }
    }
}

fn mutator(pos: usize, old: u8, value: u8) -> [u8; SIZE] {
    let mut b: [u8; SIZE] = IMAGE[..SIZE].try_into().unwrap();
    assert_eq!(b[pos], old);
    assert_ne!(old, value);
    b[pos] = value;
    b
}

fn controls() {
    use ResultKind::*;
    let mut scratch = [START; LIMIT];
    for (pos, old, value, expected) in [
        (0x47, 0x7e, 0x7c, Fault(monitor::Fault::DataWrite)),
        (0x0c, 0x7e, 0x7c, Fault(monitor::Fault::DataWrite)),
        (0x11, 0xc3, 0xc7, Fault(monitor::Fault::DataWrite)),
        (0x55, 0x7e, 0x7f, Fault(monitor::Fault::DataRead)),
        (0x82, 0x7e, 0x7c, Fault(monitor::Fault::DataRead)),
        (0x08, 0x7c, 0x7f, Entry),
        (0xa3, 0x01, 0x00, Fault(monitor::Fault::Pop)),
        (0x13, 0xf9, 0xfa, Fault(monitor::Fault::Target)), // middle of store
        (0xb3, 0xcd, 0x58, Outside),                       // replacement breaks linear decode
        (0x17, 0x3e, 0x23, Closed),                        // changed prompt
        (0x0b, 0x00, 0x80, Closed),                        // starts at cell 128
        (0x0f, 0x00, 0x01, Closed),                        // fills with 1
        (0x11, 0xc3, 0xc0, Closed),                        // inc al, leaving stale cells
        (0x12, 0x75, 0xeb, Closed),                        // spin forever
        (0x75, 0x0f, 0x0e, Closed),                        // no F digit
    ] {
        let outcome = classify(&mutator(pos, old, value), &mut scratch);
        assert_eq!(outcome, expected, "control at {pos:02x}");
        println!("control {pos:02x}: {old:02x}->{value:02x} {outcome:?}");
    }
    assert_eq!(classify(&IMAGE[..SIZE], &mut []), Capacity);
    // The same inert control as in Monitor.lean. The last instruction
    // calls its own site and has no valid continuation to save.
    let mut terminal = [0x2f; SIZE];
    terminal[..10].copy_from_slice(&IMAGE[..10]);
    terminal[180..].copy_from_slice(&[0xe8, 0xfd, 0xff]);
    let program = Program::parse(&terminal).unwrap();
    let mut last = START;
    last.pc = 180;
    assert_eq!(program.instruction(last.pc), Some((3, Op::Call(-3))));
    assert!(matches!(program.step(last), Err(monitor::Fault::Target)));
    for n in 0..=IMAGE.len() {
        if n != SIZE {
            assert_eq!(classify(&IMAGE[..n], &mut scratch), Outside);
        }
    }
    // Same zeroing, same data and control footprint. The SUB forms can
    // differ in flags, but those flags cannot influence a modeled edge.
    let mut twins = 0;
    for (pos, old) in [
        (0, 0x31),
        (0x14, 0x31),
        (0x83, 0x31),
        (0x1b, 0x30),
        (0x87, 0x30),
    ] {
        for new in [old + 2, old - 8] {
            let kind = classify(&mutator(pos, old, new), &mut scratch);
            assert!(matches!(kind, Entry | Outside));
            twins += 1;
        }
    }
    println!("outside grammar, independently identified zeroing alternatives {twins}");
}

fn original(details: bool) {
    assert_eq!(&IMAGE[510..], &[0x55, 0xaa]);
    assert!(IMAGE[SIZE..510].iter().all(|&v| v == 0));
    let p = Program::parse(&IMAGE[..SIZE]).unwrap();
    let mut scratch = [START; LIMIT];
    let states = explore(START, &mut scratch, |s| p.step(s)).expect("search");
    check(START, states, |s| p.step(s)).expect("closure");
    let mut visits: BTreeMap<u8, BTreeSet<usize>> = BTreeMap::new();
    let mut returns = BTreeSet::new();
    let mut deepest = 0;
    let mut links = 0;
    for &s in states {
        visits.entry(s.pc).or_default().insert(s.depth());
        let (_, op) = p.instruction(s.pc).unwrap();
        let frame = if matches!(op, Op::Key | Op::Video) {
            3
        } else {
            0
        };
        deepest = deepest.max(s.depth() + frame);
        match p.step(s).unwrap() {
            Next::One(t) => {
                links += 1;
                if op == Op::Ret {
                    returns.insert(t.pc);
                }
            }
            Next::Both(_, _) => links += 2,
            Next::Stop => panic!("unexpected termination"),
        }
    }
    let boundaries = (0..SIZE as u8)
        .filter(|&pc| p.instruction(pc).is_some())
        .count();
    println!(
        "reachable post-entry instruction sites {}/{boundaries}, states {}, edges {links}",
        visits.len(),
        states.len()
    );
    println!("maximum words including interrupt frame {deepest}, return offsets {returns:02x?}");
    println!(
        "bytes: partition {}, scratch {}, used states {}",
        std::mem::size_of::<Program>(),
        std::mem::size_of::<[State; LIMIT]>(),
        std::mem::size_of_val(states)
    );
    if details {
        for (pc, depths) in &visits {
            println!(
                "{pc:02x} {:?} depths {depths:?}",
                p.instruction(*pc).unwrap().1
            );
        }
    }
    assert_eq!(visits.len(), boundaries);
    assert_eq!(deepest, 8);
    assert_eq!(
        returns,
        BTreeSet::from([0x1b, 0x26, 0x2b, 0x38, 0x5d, 0x62, 0x97, 0x9b, 0xa5])
    );
    // Every state in the inferred least set must be necessary.
    for i in 0..states.len() {
        let mut shorter = states.to_vec();
        shorter.swap_remove(i);
        assert!(check(START, &shorter, |s| p.step(s)).is_err());
    }
    println!("one-state omissions rejected {}", states.len());
    if details {
        for (i, &s) in states.iter().enumerate() {
            let (ip, bx, ah, stack) = s.fields();
            println!("state {ip} {bx} {ah} {stack}");
            let edge = |to: State| {
                let j = states
                    .iter()
                    .position(|t| *t == to)
                    .expect("missing successor");
                println!("edge {i} {j}");
            };
            match p.step(s).unwrap() {
                Next::One(a) => edge(a),
                Next::Both(a, b) => {
                    edge(a);
                    edge(b);
                }
                Next::Stop => panic!("unexpected termination"),
            }
        }
    }
}

// Include every instruction, including unreachable sites in parseable
// substitutions. Count repeated encodings only once for disassembly.
fn collect(b: &[u8], keys: &mut BTreeMap<Vec<u8>, (Op, usize)>) -> bool {
    let Ok(prog) = Program::parse(b) else {
        return false;
    };
    let mut pc = monitor::FIRST;
    while (pc as usize) < SIZE {
        let (len, effect) = prog.instruction(pc).unwrap();
        let bytes = &b[pc as usize..(pc + len) as usize];
        if let Some((seen, n)) = keys.get_mut(bytes) {
            assert_eq!(*seen, effect);
            *n += 1;
        } else {
            keys.insert(bytes.to_vec(), (effect, 1));
        }
        pc += len;
    }
    assert_eq!(pc as usize, SIZE);
    true
}

fn survey(catalog: bool) {
    let mut b: [u8; SIZE] = IMAGE[..SIZE].try_into().unwrap();
    let mut counts = BTreeMap::new();
    let mut keys = BTreeMap::new();
    let mut decoded = usize::from(collect(&b, &mut keys));
    let mut scratch = [START; LIMIT];
    for pos in 0..SIZE {
        let old = b[pos];
        for value in 0..=255 {
            if value != old {
                b[pos] = value;
                let outcome = classify(&b, &mut scratch);
                if catalog {
                    let parsed = collect(&b, &mut keys);
                    assert_eq!(
                        parsed,
                        !matches!(outcome, ResultKind::Entry | ResultKind::Outside)
                    );
                    decoded += usize::from(parsed);
                }
                *counts.entry(format!("{outcome:?}")).or_insert(0usize) += 1;
            }
        }
        b[pos] = old;
    }
    assert_eq!(counts.values().sum::<usize>(), SIZE * 255);
    println!("one-byte code substitutions {counts:?}");
    if catalog {
        println!("catalog {decoded} {}", keys.len());
        for (bytes, (op, count)) in keys {
            print!("form ");
            for b in bytes {
                print!("{b:02x}");
            }
            println!(" {op:?} {count}");
        }
    }
}

fn main() {
    let option = std::env::args().nth(1);
    original(option.as_deref() == Some("--details"));
    controls();
    match option.as_deref() {
        Some("--survey") => survey(false),
        Some("--catalog") => survey(true),
        Some("--details") | None => (),
        Some(_) => panic!("expected --survey, --catalog, --details or no arguments"),
    }
}
