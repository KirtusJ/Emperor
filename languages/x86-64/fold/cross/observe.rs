//! Optional comparison with an independent explicit product exploration.
//! All programs are inert data. Build instructions in TESTING.md.
#![forbid(unsafe_code)]
use emperor_fold::{check, Abi, Typed};
use splendida::fold::{
    self,
    observe::{self, Finding},
};
use std::collections::VecDeque;

fn reference(code: &Typed<'_>, rule: impl Fn(u8, u8) -> (u8, bool)) -> (Option<usize>, usize) {
    let mut q = VecDeque::new();
    let mut seen = vec![false; 65536];
    let mut count = 0;
    q.push_back((0, 0, 0));
    seen[0] = true;
    while let Some((s, t, d)) = q.pop_front() {
        count += 1;
        for b in 0..=255u8 {
            let (p, e) = rule(s, b);
            let (r, f) = code.step(t, b);
            if e != f {
                return (Some(d + 1), count);
            }
            let j = usize::from(p) * 256 + usize::from(r);
            if !seen[j] {
                seen[j] = true;
                q.push_back((p, r, d + 1));
            }
        }
    }
    (None, count)
}

#[derive(Default, Debug)]
struct Stats {
    equal: usize,
    different: usize,
    strict: usize,
    cases: usize,
    max_pairs: usize,
    max_length: usize,
}

fn case(
    image: &[u8],
    table: &[u8],
    rule: impl Fn(u8, u8) -> (u8, bool),
    stats: &mut Stats,
) -> Option<usize> {
    let code = check(Abi::Windows, image).unwrap();
    let (expect, size) = reference(&code, &rule);
    let abi = fold::Abi::Windows;
    let p = observe::compare(abi, image, table).unwrap();
    let receipt = observe::check(abi, image, table, p.as_bytes()).unwrap();
    let strict = fold::prove(abi, image, table).is_ok();
    match receipt.finding() {
        Finding::EqualCounts => {
            assert_eq!(expect, None);
            assert!(receipt.word().is_none());
            stats.equal += 1;
        }
        Finding::Different {
            receiver_event,
            program_event,
        } => {
            assert!(!strict);
            let w = receipt.word().unwrap();
            // Measure minimality here. The receiver does not require it.
            assert_eq!(Some(w.len()), expect);
            let (mut s, mut t) = (0, 0);
            for (i, &b) in w.iter().enumerate() {
                let (p, e) = rule(s, b);
                let (r, f) = code.step(t, b);
                if i + 1 == w.len() {
                    assert_ne!(e, f);
                    assert_eq!((e, f), (receiver_event, program_event));
                } else {
                    assert_eq!(e, f);
                }
                (s, t) = (p, r);
            }
            stats.different += 1;
            stats.max_length = stats.max_length.max(w.len());
        }
    }
    stats.strict += usize::from(strict);
    stats.cases += 1;
    stats.max_pairs = stats.max_pairs.max(size);
    expect
}

// Compile a mathematical rule as canonical consecutive runs without the
// reader's parser. An explicit-product oracle uses the original function.
fn table(last: u8, step: impl Fn(u8, u8) -> (u8, bool)) -> Vec<u8> {
    let mut t = b"FT01".to_vec();
    t.push(last);
    for s in 0..=last {
        for x in 0..=255u8 {
            let (q, e) = step(s, x);
            assert!(q <= last);
            if x == 255 || (q, e) != step(s, x + 1) {
                t.extend([x, q, e as u8]);
            }
        }
    }
    t
}

fn masked(saved: u8, observed: u8) -> Vec<u8> {
    let mut body = vec![
        0x41, 0x80, 0xe2, observed, // previous value projects to observed bits
        0x41, 0x80, 0xfa, 0, 0x41, 0x0f, 0x94, 0xc2, // emit when zero
        0x44, 0x01, 0xd0, 0x45, 0x89, 0xc2, 0x41, 0x80, 0xe2, saved,
    ];
    let mut bytes = vec![
        0x45, 0x0f, 0xb6, 0xd0, 0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73, 0x23, 0x46,
        0x0f, 0xb6, 4, 9,
    ];
    bytes.append(&mut body);
    bytes.extend([
        0x41, 0xff, 0xc1, 0x41, 0x39, 0xd1, 0x72, 0xdd, 0x49, 0xc1, 0xe2, 0x20, 0x4c, 9, 0xd0, 0xc3,
    ]);
    bytes
}

fn main() {
    let mut stats = Stats::default();
    let masks = [0, 1, 3, 7, 15, 31, 63, 127, 255];
    for l in masks {
        for m in masks {
            let rule = |s: u8, b: u8| (b & l, s & m == 0);
            let spec = table(l, rule);
            for r in masks {
                let n = case(&masked(r, m), &spec, rule, &mut stats);
                assert_eq!(n, if l & m == r & m { None } else { Some(2) });
            }
        }
    }
    println!("retention and observation masks {stats:?}");
    let mut clocks = Stats::default();
    // Input-independent register increments. Emit on wrap. A different
    // receiver reset position can delay the first observable disagreement.
    let mut tick = vec![
        0x45, 0x0f, 0xb6, 0xd0, 0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73, 31, 0x46,
        0x0f, 0xb6, 4, 9, 0x41, 0x80, 0xfa, 255, 0x41, 0x0f, 0x94, 0xc0, 0x44, 0x01, 0xc0, 0x41,
        0x80, 0xf2, 255, 0x41, 0xf6, 0xda, 0x41, 0xff, 0xc1, 0x41, 0x39, 0xd1, 0x72, 225, 0x49,
        0xc1, 0xe2, 0x20, 0x4c, 9, 0xd0, 0xc3,
    ];
    for reset in 0..=255u8 {
        let rule = |s: u8, _: u8| (if s == 255 { reset } else { s + 1 }, s == 255);
        let n = case(&tick, &table(255, rule), rule, &mut clocks);
        assert_eq!(
            n,
            if reset == 0 {
                None
            } else {
                Some(512 - usize::from(reset))
            }
        );
    }
    println!("different resets {clocks:?}");
    // Every pair is reachable. The abstract state saves the last byte,
    // the register saves length modulo 256. Neither emits an event.
    let mut full = Stats::default();
    tick[22] = 0;
    tick[25] = 0x92;
    let rule = |_: u8, b: u8| (b, false);
    assert_eq!(case(&tick, &table(255, rule), rule, &mut full), None);
    assert_eq!(full.max_pairs, 65536);
    println!("Cartesian product {full:?}");
}
