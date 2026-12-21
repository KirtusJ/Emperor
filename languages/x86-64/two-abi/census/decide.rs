//! Inert compiler observations. No object loader, disassembly heuristics or execution.
#![forbid(unsafe_code)]
#[path = "../recognize.rs"]
mod shape;
use shape::{Abi, Verdict};
use splendida::threshold as other;
use std::collections::BTreeMap;
use std::io::{self, Write};

fn reverse(a: Abi) -> Abi {
    match a {
        Abi::SystemV => Abi::Win64,
        Abi::Win64 => Abi::SystemV,
    }
}

fn peer(a: Abi) -> other::Abi {
    match a {
        Abi::SystemV => other::Abi::SystemV,
        Abi::Win64 => other::Abi::Win64,
    }
}

fn compare(a: Abi, k: u32, data: &[u8]) -> Verdict {
    let v = shape::check(a, k, data);
    match (v, other::prove(peer(a), k, data)) {
        (Verdict::Outside, Err(other::Failure::Outside)) => {}
        (Verdict::Accepted, Ok(proof)) => {
            assert_eq!(proof.abi(), peer(a));
            assert_eq!(proof.limit(), k);
            assert_eq!(proof.source(), data);
        }
        (Verdict::WrongConvention { found }, Err(other::Failure::WrongConvention { found: b })) => {
            assert_eq!(peer(found), b)
        }
        (
            Verdict::Mismatch {
                x,
                actual,
                expected,
            },
            Err(other::Failure::Mismatch {
                x: y,
                actual: b,
                expected: c,
            }),
        ) => assert_eq!((x, actual, expected), (y, b, c)),
        pair => panic!("reader disagreement {pair:?}"),
    }
    v
}

#[derive(Clone)]
struct Cell<'a> {
    name: &'a str,
    abi: Abi,
    limit: Option<u32>,
    kind: &'a str,
    data: Option<Vec<u8>>,
    measurable: bool,
}

fn read() -> Vec<Cell<'static>> {
    let spec = include_str!("cells.tsv");
    let obj = include_str!("extents.tsv");
    assert_eq!(spec.lines().count(), 457);
    assert_eq!(obj.lines().count(), 457);
    spec.lines()
        .zip(obj.lines())
        .skip(1)
        .map(|(u, v)| {
            let a: Vec<_> = u.split('\t').collect();
            let b: Vec<_> = v.split('\t').collect();
            assert_eq!(a.len(), 9);
            assert_eq!(b.len(), 7);
            assert_eq!(a[0], b[0]);
            let limit = match (a[5], a[7]) {
                ("signed", "-") => None,
                ("lt", "-1") => None,
                _ => Some(a[7].parse().unwrap()),
            };
            let data = if b[6] == "-" {
                None
            } else {
                assert!(b[6].is_ascii() && !b[6].is_empty() && b[6].len().is_multiple_of(2));
                let bytes: Vec<_> = b[6]
                    .as_bytes()
                    .chunks_exact(2)
                    .map(|s| u8::from_str_radix(std::str::from_utf8(s).unwrap(), 16).unwrap())
                    .collect();
                assert!(bytes.len() <= b[3].parse::<usize>().unwrap());
                if a[3] == "win64" {
                    assert_eq!(bytes.len(), b[3].parse::<usize>().unwrap());
                }
                Some(bytes)
            };
            let measurable = b[1] == "measured";
            if measurable {
                assert!(data.is_some());
                assert_eq!(b[4], "0");
            }
            Cell {
                name: a[0],
                abi: match a[3] {
                    "win64" => Abi::Win64,
                    "sysv" => Abi::SystemV,
                    _ => panic!("ABI"),
                },
                limit,
                kind: a[5],
                data,
                measurable,
            }
        })
        .collect()
}

fn name(v: Verdict) -> String {
    match v {
        Verdict::Outside => "outside".into(),
        Verdict::Accepted => "accepted".into(),
        Verdict::WrongConvention { .. } => "other-abi".into(),
        Verdict::Mismatch {
            x,
            actual,
            expected,
        } => format!("x={x}:{}!={}", u8::from(actual), u8::from(expected)),
    }
}

#[derive(Default)]
struct Stats {
    total: u32,
    both_extents: u32,
    identical: u32,
    both_accepted: u32,
    different_supported: u32,
    comparisons: u32,
    discrepancies: u32,
}

fn main() -> io::Result<()> {
    let cells = read();
    // Construct the entire pair list before asking either reader.
    let mut pairs = vec![];
    let mut denominator = [0; 2];
    for (i, a) in cells.iter().enumerate() {
        for (j, b) in cells[..i].iter().enumerate() {
            if a.abi != b.abi {
                continue;
            }
            if let (Some(x), Some(y)) = (a.limit, b.limit) {
                let diff = x.abs_diff(y);
                if diff <= 1 {
                    denominator[diff as usize] += 1;
                    pairs.push((i, j, diff));
                }
            }
        }
    }
    assert_eq!(denominator, [3108, 3744]);
    let mut output = io::BufWriter::new(io::stdout().lock());
    writeln!(output, "cell\tpolicy\tdecision\treversed")?;
    let mut supported = vec![false; cells.len()];
    let mut signed_accept = 0;
    for (i, c) in cells.iter().enumerate() {
        if !c.measurable {
            writeln!(output, "{}\t-\tno-decision\tno-decision", c.name)?;
            continue;
        }
        let body = c.data.as_ref().unwrap();
        let k = c.limit.unwrap_or(if c.kind == "signed" { 10 } else { 0 });
        let v = compare(c.abi, k, body);
        let r = compare(reverse(c.abi), k, body);
        if let Some(limit) = c.limit {
            if v == Verdict::Accepted {
                assert_eq!(r, Verdict::WrongConvention { found: c.abi });
                supported[i] = true;
            }
            writeln!(output, "{}\t{limit}\t{}\t{}", c.name, name(v), name(r))?;
        } else if c.kind == "signed" {
            signed_accept += u32::from(v == Verdict::Accepted);
            writeln!(
                output,
                "{}\tsigned-probe-10\t{}\t{}",
                c.name,
                name(v),
                name(r)
            )?;
        } else {
            // Empty source predicate. A structural probe at zero cannot
            // convert this case into a successful unsigned-policy cell.
            writeln!(
                output,
                "{}\tno-bound-probe-0\t{}\t{}",
                c.name,
                name(v),
                name(r)
            )?;
        }
    }
    output.flush()?;
    let mut by_group = BTreeMap::new();
    for (i, j, diff) in pairs {
        let (a, b) = (&cells[i], &cells[j]);
        let key = (
            match a.abi {
                Abi::Win64 => "win64",
                Abi::SystemV => "sysv",
            },
            diff,
        );
        let s = by_group.entry(key).or_insert_with(Stats::default);
        s.total += 1;
        let (Some(x), Some(y)) = (&a.data, &b.data) else {
            continue;
        };
        s.both_extents += 1;
        s.identical += u32::from(x == y);
        if !supported[i] || !supported[j] {
            continue;
        }
        s.both_accepted += 1;
        s.different_supported += u32::from(x != y);
        for (data, left, right) in [(x, a, b), (y, b, a)] {
            let u = left.limit.unwrap();
            let v = right.limit.unwrap();
            let expected = if u == v {
                Verdict::Accepted
            } else {
                let z = u.max(v);
                Verdict::Mismatch {
                    x: z,
                    actual: z <= u,
                    expected: z <= v,
                }
            };
            let verdict = compare(left.abi, v, data);
            s.comparisons += 1;
            s.discrepancies += u32::from(verdict != expected);
        }
    }
    eprintln!("abi\tdistance\ttotal\textents\tbyte_equal\tboth_accepted\tbytes_differ_among_accepted\tdirections\terrors");
    for ((abi, diff), s) in by_group {
        eprintln!(
            "{abi}\t{diff}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            s.total,
            s.both_extents,
            s.identical,
            s.both_accepted,
            s.different_supported,
            s.comparisons,
            s.discrepancies
        );
        assert_eq!(s.discrepancies, 0);
    }
    assert_eq!(signed_accept, 0, "inspect signed controls");
    Ok(())
}
