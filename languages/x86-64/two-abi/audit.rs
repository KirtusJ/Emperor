//! Deterministic profile audit. Never invokes an input. Build with
//! --cfg companion and --extern splendida=... for a separate proof check.
#![forbid(unsafe_code)]

#[allow(dead_code)]
#[path = "../check.rs"]
mod original;
mod recognize;

use recognize::{check, Abi, Verdict::*};
use std::collections::BTreeSet;
use Abi::*;

type Code = Vec<u8>;

const BOTH: [(Abi, Abi, u8); 2] = [(SystemV, Win64, 255), (Win64, SystemV, 249)];

/// Test-side inverse. The policy is widened before forming a successor.
/// Re-encode even the operands not expressible in a single byte.
fn inverse(m: u8, k: u32) -> BTreeSet<Code> {
    let mut solutions = BTreeSet::new();
    for (delta, left, right) in [
        (0, &[49, 192][..], &[15, 150, 192, 195][..]),
        (1, &[49, 192][..], &[15, 146, 192, 195][..]),
        (1, &[][..], &[25, 192, 247, 216, 195][..]),
    ] {
        let n = u64::from(k) + delta;
        if n >= 1 << 32 {
            continue;
        }
        for op in [129, 131] {
            let mut cmp = vec![op, m];
            let word = n as u32;
            if op == 131 {
                if i8::try_from(word as i32).is_err() {
                    continue;
                }
                cmp.push(word as u8);
            } else {
                for j in 0..4 {
                    cmp.push((word >> (8 * j)) as u8);
                }
            }
            assert!(solutions.insert([left, &cmp, right].concat()));
        }
    }
    solutions
}

#[cfg(companion)]
fn compared(abi: Abi, k: u32, bytes: &[u8]) -> recognize::Verdict {
    use splendida::threshold::{self as t, Failure};
    let a = if abi == SystemV {
        t::Abi::SystemV
    } else {
        t::Abi::Win64
    };
    match t::prove(a, k, bytes) {
        Ok(p) => {
            assert_eq!((p.abi(), p.limit()), (a, k));
            assert!(std::ptr::eq(p.source(), bytes));
            Accepted
        }
        Err(Failure::Outside) => Outside,
        Err(Failure::WrongConvention { found }) => WrongConvention {
            found: if found == t::Abi::SystemV {
                SystemV
            } else {
                Win64
            },
        },
        Err(Failure::Mismatch {
            x,
            actual,
            expected,
        }) => Mismatch {
            x,
            actual,
            expected,
        },
    }
}

#[derive(Default)]
struct Counts {
    originals: u64,
    queries: u64,
    repaired: u64,
    preserved: u64,
    edits: u64,
}

impl Counts {
    fn query(&mut self, a: Abi, k: u32, b: &[u8]) -> recognize::Verdict {
        self.queries += 1;
        let v = check(a, k, b);
        if a == SystemV {
            assert_eq!(v == Accepted, original::matches(b, k), "k={k} {b:x?}");
        }
        #[cfg(companion)]
        assert_eq!(v, compared(a, k, b), "k={k} {a:?} {b:x?}");
        v
    }

    fn neighbors(&mut self, a: Abi, k: u32, b: &[u8], good: &BTreeSet<Code>) {
        let mut trial = b.to_vec();
        for (i, &old) in b.iter().enumerate() {
            assert_eq!(self.query(a, k, &b[..i]), Outside);
            for value in 0..=255 {
                if value == old {
                    continue;
                }
                trial[i] = value;
                self.edits += 1;
                let accepted = self.query(a, k, &trial) == Accepted;
                assert_eq!(accepted, good.contains(&trial), "k={k} {trial:x?}");
                if accepted {
                    if good.contains(b) {
                        self.preserved += 1;
                    } else {
                        self.repaired += 1;
                    }
                }
            }
            trial[i] = old;
        }
        for noise in 0..=255 {
            assert_eq!(self.query(a, k, &[&[noise], b].concat()), Outside);
            assert_eq!(self.query(a, k, &[b, &[noise]].concat()), Outside);
        }
    }
}

fn controls(stats: &mut Counts) {
    let mut totals = [0; 5];
    let mut lines = include_str!("controls.tsv").lines();
    assert_eq!(lines.next(), Some("id\tbytes\tsysv\twin64"));
    for (i, row) in lines.enumerate() {
        let parts: Vec<_> = row.split('\t').collect();
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[0], format!("W{:02}", i + 1));
        let hex = parts[1];
        assert!(hex.is_ascii() && hex.len() % 2 == 0);
        let code: Code = (0..hex.len())
            .step_by(2)
            .map(|j| u8::from_str_radix(&hex[j..j + 2], 16).unwrap())
            .collect();
        for (column, (a, _, _)) in BOTH.into_iter().enumerate() {
            let label = parts[column + 2];
            let decision = stats.query(a, 10, &code);
            let slot = match (label, decision) {
                ("Y", Accepted) => 0,
                ("Y", Outside) => 1,
                ("N", Outside) => 2,
                ("N", WrongConvention { .. }) => 3,
                (
                    "N",
                    Mismatch {
                        x: 10,
                        actual: false,
                        expected: true,
                    },
                ) => 4,
                _ => panic!("{row} {a:?} {decision:?}"),
            };
            totals[slot] += 1;
            println!("{} {a:?} {label} {decision:?}", parts[0]);
        }
    }
    assert_eq!(totals, [8, 2, 16, 9, 1]);
    println!("controls {totals:?}");
}

fn main() {
    let mut s = Counts::default();
    controls(&mut s);
    let mut limits = BTreeSet::from([
        0,
        1,
        10,
        127,
        128,
        129,
        254,
        255,
        256,
        4064,
        0x0102_0304,
        0x7fff_ffff,
        0x8000_0000,
        0xffff_ff7e,
        0xffff_ff7f,
        0xffff_ff80,
        u32::MAX,
    ]);
    for b in 0..=255 {
        let x = if b < 128 { b } else { 0xffff_ff00 + b };
        limits.insert(x);
        if x > 0 {
            limits.insert(x - 1);
        }
    }
    for (a, other, m) in BOTH {
        for &k in &limits {
            let solutions = inverse(m, k);
            #[cfg(companion)]
            {
                use splendida::threshold as t;
                let mut generated = BTreeSet::new();
                let wanted = if a == SystemV {
                    t::Abi::SystemV
                } else {
                    t::Abi::Win64
                };
                t::alternatives(wanted, k, |_, b| assert!(generated.insert(b.to_vec())));
                assert_eq!(solutions, generated);
            }
            for code in &solutions {
                s.originals += 1;
                assert_eq!(s.query(a, k, code), Accepted);
                for q in [0, 127, 128, k, k ^ 1, u32::MAX] {
                    assert_eq!(s.query(other, q, code), WrongConvention { found: a });
                    if q != k {
                        assert_eq!(
                            s.query(a, q, code),
                            Mismatch {
                                x: k.min(q) + 1,
                                actual: k > q,
                                expected: k < q
                            }
                        );
                    }
                }
                s.neighbors(a, k, code, &solutions);
            }
        }
        // Empty strict cutoffs have no matching policy and never arise
        // from inverse(). Force all four encodings through the forward path.
        for cmp in [vec![131, m, 0], vec![129, m, 0, 0, 0, 0]] {
            for b in [
                [&[49, 192][..], &cmp, &[15, 146, 192, 195]].concat(),
                [&cmp[..], &[25, 192, 247, 216, 195]].concat(),
            ] {
                assert_eq!(s.query(other, 0, &b), WrongConvention { found: a });
                assert_eq!(
                    s.query(a, u32::MAX, &b),
                    Mismatch {
                        x: 0,
                        actual: false,
                        expected: true
                    }
                );
                s.neighbors(a, 0, &b, &inverse(m, 0));
            }
        }
    }
    println!("companion={} limits={} accepted sources={} checks={} substitutions={} preserved={} repaired={}",
             cfg!(companion),limits.len(),s.originals,s.queries,s.edits,s.preserved,s.repaired);
}
