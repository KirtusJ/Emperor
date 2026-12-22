//! Paired P64F recognizer. No byte from disk is installed as code.
//! Only the doubly admitted static binding executes on the host.
#![forbid(unsafe_code)]
use emperor_linked::{Abi, Aligned, Binding, Layout};
use std::{collections::BTreeSet, hint::black_box, time::Instant};
const L: [Aligned<2048>; 2] = [
    Aligned(*include_bytes!("mod3.rows")),
    Aligned(*include_bytes!("mod4.rows")),
];
const P: [&[u8]; 2] = [include_bytes!("mod3.ft01"), include_bytes!("mod4.ft01")];
type Duo<'a> = [Binding<'a>; 2];

fn spec(q: u8, x: u8) -> (u8, bool) {
    let r = x >> 4;
    let p = x & 15;
    if q == 11 || r != if q == 0 { 10 } else { q } || p > r {
        return (11, false);
    }
    if q == 0 && p < 10 {
        (10 - p, false)
    } else {
        (0, true)
    }
}

fn project(a: u8, b: u8) -> u8 {
    if a == 7 || b == 7 {
        return 11;
    }
    if a == 0 && b == 0 {
        return 0;
    }
    (1..=10u8)
        .find(|q| 1 + q % 3 == a && 1 + q % 4 == b)
        .expect("incompatible residues")
}

fn explore(bind: Duo) {
    let mut seen = BTreeSet::new();
    let mut work = vec![(0u8, 0u8)];
    let mut classes = BTreeSet::new();
    let mut local = 0;
    let mut success = 0;
    let mut fault = 0;
    while let Some((a, b)) = work.pop() {
        if !seen.insert((a, b)) {
            continue;
        }
        let q = project(a, b);
        classes.insert(q);
        for x in 0..=255u8 {
            let (i, e) = bind[0].step(a, x).unwrap();
            let (j, h) = bind[1].step(b, x).unwrap();
            let (next, flag) = spec(q, x);
            assert_eq!(project(i, j), next);
            if a == 7 {
                assert_eq!((i, e), (7, false));
            }
            if b == 7 {
                assert_eq!((j, h), (7, false));
            }
            if q != 11 {
                if next != 11 {
                    assert_eq!((e, h), (flag, flag));
                    success += 1;
                } else {
                    assert!((i == 7 && !e) || (j == 7 && !h));
                    fault += 1;
                }
            }
            work.push((i, j));
            local += 1;
        }
    }
    assert_eq!(classes.len(), 12);
    println!(
        "reachable_pairs={} reachable_edges={} valid_steps={} first_refusals={}",
        seen.len(),
        local,
        success,
        fault
    );
}

fn plain(bytes: &[u8]) -> (u8, u64) {
    let mut q = 0;
    let mut n = 0u64;
    for &x in bytes {
        let (s, ok) = spec(q, x);
        q = s;
        n += u64::from(ok);
    }
    (q, n)
}

fn paired(bind: Duo, chunks: &[&[u8]]) -> (u8, u64) {
    let [mut a, mut b] = bind.map(|p| p.start());
    for &chunk in chunks {
        a.push(chunk).unwrap();
        b.push(chunk).unwrap();
    }
    let (x, y) = (a.report(), b.report());
    assert_eq!(x.length, y.length);
    (project(x.state, y.state), x.count.min(y.count))
}
fn main() {
    let abi = if cfg!(windows) {
        Abi::Windows
    } else {
        Abi::SystemV
    };
    let rows = L;
    let bind = [0, 1].map(|k| Binding::check(Layout::P64, abi, P[k], &rows[k].0).unwrap());
    for i in 0..2 {
        assert!(Binding::check(Layout::P64, abi, P[i], &rows[1 - i].0).is_err());
        let mut corrupt = Aligned(rows[i].0);
        corrupt.0[0xaa * 8] ^= 64;
        assert!(Binding::check(Layout::P64, abi, P[i], &corrupt.0).is_err());
    }
    explore(bind);
    // A complete boundary is accepted iff project == 0. State 11 is sticky.
    for (s, expect) in [
        (&[0xa1, 0xaa][..], (11, 0)),
        (&[0xaa, 0xa1, 0xaa, 0xaa, 0xaa], (11, 1)),
        (&[0xa0], (10, 0)),
        (&[0xa0, 0xaa], (0, 1)),
        (&[0xaa], (0, 1)),
        (&[], (0, 0)),
    ] {
        assert_eq!(paired(bind, &[s]), expect);
    }
    // Each residue alone admits an inconsistent history.
    for (k, bad) in [(0, [0xa3, 0xa0]), (1, [0xa4, 0xa0])] {
        let x = bind[k].start().push(&bad).unwrap();
        assert_eq!((x.state, x.count), (0, 1));
        assert_eq!(paired(bind, &[&bad]), (11, 0));
    }
    for z in 0..65536u32 {
        let pair = (z as u16).to_be_bytes();
        let expected = plain(&pair);
        assert_eq!(paired(bind, &[&pair]), expected);
        assert_eq!(paired(bind, &[&pair[..1], &[], &pair[1..]]), expected);
    }
    let mut n = 0u64;
    let mut state = 311u32;
    let mut rand = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        state >> 16
    };
    let mut valid = Vec::new();
    for _ in 0..8192 {
        let first = (rand() % 11) as u8;
        valid.push(160 + first);
        if first < 10 {
            valid.push(16 * (10 - first) + (rand() % (11 - first as u32)) as u8);
        }
    }
    assert_eq!(paired(bind, &[&valid]), (0, 8192));
    for _ in 0..12288 {
        let len = (rand() as usize % 384) + 1;
        let mut xs = valid[..len].to_vec();
        let pos = rand() as usize % len;
        xs[pos] = rand() as u8;
        let cut = rand() as usize % (len + 1);
        let expected = plain(&xs);
        assert_eq!(paired(bind, &[&xs[..cut], &xs[cut..]]), expected);
        n += u64::from(expected.0 == 11);
    }
    println!("2-byte words=65536 split_and_whole=true long_substitutions=12288 invalid={} legal_reference_bytes={} frames=8192",n,valid.len());
    let repetitions = 128;
    let time = |part: bool| {
        let start = Instant::now();
        for _ in 0..repetitions {
            let data = black_box(valid.as_slice());
            let actual = if part {
                paired(black_box(bind), &[data])
            } else {
                plain(data)
            };
            assert_eq!(black_box(actual), (0, 8192));
        }
        start.elapsed().as_secs_f64() * 1e9 / (repetitions * valid.len()) as f64
    };
    for i in 0..9 {
        let (a, b) = if i % 2 == 0 {
            (time(true), time(false))
        } else {
            let b = time(false);
            (time(true), b)
        };
        println!(
            "round={} paired_ns_B={:.4} ordinary_rust_ns_B={:.4}",
            i, a, b
        );
    }
}
