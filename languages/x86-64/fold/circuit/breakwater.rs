//! Test driver for breakwater.py. The numeric fixture on stdin is private
//! test data. Any malformed fixture is a failed test. No writable code.
#![forbid(unsafe_code)]
mod route;
use emperor_linked::{Abi, Aligned};
use route::{Bound, Proposal};
use splendida::fold::circuit::{Graph, Node, CELLS};
use std::{hint::black_box, io::Read, time::Instant};

fn take<'a>(buf: &mut &'a [u8], n: usize) -> &'a [u8] {
    buf.split_off(..n).unwrap()
}
fn word(buf: &mut &[u8]) -> u16 {
    u16::from_le_bytes(take(buf, 2).try_into().unwrap())
}
struct Trial<'a> {
    start: &'a [u8],
    events: &'a [u8],
    name: &'static str,
}
fn replay<const DATA: bool, const CACHE: bool>(plan: &Bound<'_>, trial: &Trial<'_>) -> usize {
    // Allocate fresh scratch and an empty cache for every trace.
    let mut runner = plan.session::<DATA, CACHE>();
    let mut current = [0; 86];
    current.copy_from_slice(trial.start);
    let mut state = [0; 87];
    let mut count = 0;
    for event in trial.events.chunks_exact(88) {
        count += runner.evaluate(event[0], &current, &mut state).unwrap();
        assert_eq!(&state, &event[1..]);
        current.copy_from_slice(&state[..86]);
    }
    black_box(count)
}
fn main() {
    let mut args = std::env::args_os().skip(1);
    let measure = if let Some(mode) = args.next() {
        assert_eq!(mode, "--measure");
        true
    } else {
        false
    };
    assert!(args.next().is_none());
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(600001)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 600000);
    let mut buf = bytes.as_slice();
    let ps = (0..16)
        .map(|_| {
            let n = word(&mut buf);
            take(&mut buf, usize::from(n))
        })
        .collect::<Vec<_>>();
    let calls = (0..576)
        .map(|_| Node {
            gate: word(&mut buf),
            seed: word(&mut buf),
            input: word(&mut buf),
        })
        .collect::<Vec<_>>();
    let pins = (0..87).map(|_| word(&mut buf)).collect::<Vec<_>>();
    let source = Graph {
        registers: 86,
        calls: &calls,
        outputs: &pins,
    };
    let mut trials = Vec::new();
    for (name, n) in [("live", 121), ("mixed", 4096), ("intermittent", 561)] {
        let len = u32::from_le_bytes(take(&mut buf, 4).try_into().unwrap());
        assert_eq!(len, n);
        trials.push(Trial {
            name,
            start: take(&mut buf, 86),
            events: take(&mut buf, n as usize * 88),
        });
    }
    assert!(buf.is_empty());
    let full = Proposal::make(&ps, source, false).unwrap();
    let shared = Proposal::make(&ps, source, true).unwrap();
    let tables = || {
        (0..ps.len())
            .map(|_| Aligned([0; CELLS]))
            .collect::<Vec<_>>()
    };
    let mut ra = tables();
    let mut rb = tables();
    // Change one legal source, keep all individual transitions unmodified.
    let mut altered = calls.clone();
    altered[0].seed = if calls[0].seed == 1 { 2 } else { 1 };
    assert!(matches!(
        shared.bind(
            &ps,
            Graph {
                calls: &altered,
                ..source
            },
            Abi::SystemV,
            &mut ra
        ),
        Err(route::Error::Claim(
            splendida::fold::circuit::Error::Routing(0)
        ))
    ));
    println!("abi,trial,round,slot,method,events,calls,ns");
    for abi in [Abi::SystemV, Abi::Windows] {
        let original = full.bind(&ps, source, abi, &mut ra).unwrap();
        let compact = shared.bind(&ps, source, abi, &mut rb).unwrap();
        assert_eq!((original.calls(), compact.calls()), (576, 560));
        for trial in &trials {
            let n = trial.events.len() / 88;
            let methods = ["linked", "shared", "cached", "host"];
            let do_run = |k: usize| match k {
                0 => replay::<false, false>(&original, trial),
                1 => replay::<false, false>(&compact, trial),
                2 => replay::<false, true>(&compact, trial),
                3 => replay::<true, false>(&compact, trial),
                _ => unreachable!(),
            };
            let expected = std::array::from_fn::<_, 4, _>(do_run);
            assert_eq!(expected[0], n * 576);
            assert_eq!(expected[1], n * 560);
            assert!(expected[2] >= 560 && expected[2] < expected[1]);
            assert_eq!(expected[3], n * 560);
            for round in 0..if measure { 8 } else { 1 } {
                for (slot, offset) in [0, 1, 3, 2].into_iter().enumerate() {
                    let k = (round + offset) % 4;
                    let time = Instant::now();
                    let calls = do_run(k);
                    let elapsed = if measure {
                        time.elapsed().as_nanos()
                    } else {
                        0
                    };
                    assert_eq!(calls, expected[k]);
                    println!(
                        "{abi:?},{},{round},{slot},{},{n},{calls},{elapsed}",
                        trial.name, methods[k]
                    );
                }
            }
        }
    }
}
