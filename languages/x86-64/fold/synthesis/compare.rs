//! Optional processor comparison on a closed inventory. No dynamic code.
//! Build only after replay.py checks the corpus. See README for prerequisites.
#![deny(unsafe_code)]
use emperor_fold::{register, Abi};
use emperor_linked::{Aligned, Binding, Layout};
use splendida::fold::{self, first_fault::FirstFault, Profile, Table};
use std::{hint::black_box, time::Instant};

type Link = (&'static [u8], fn(&[u8], u8) -> Option<u64>);
#[derive(Clone, Copy)]
struct Entry {
    task: &'static str,
    version: &'static str,
    profile: Profile,
    link: fn(bool) -> Link,
    table: &'static [u8],
    maps: [&'static [u8]; 2],
}
#[allow(unsafe_code)]
mod fixed {
    use super::{Entry, Link, Profile};
    include!("fixtures.rs");
    pub(super) fn all() -> [Entry; 22] {
        registry()
    }
}

struct Accepted {
    label: Entry,
    windows: bool,
    call: fn(&[u8], u8) -> Option<u64>,
    contract: fold::Checked<'static>,
}
impl Accepted {
    fn admit(label: Entry, windows: bool) -> Self {
        let abi = if windows { Abi::Windows } else { Abi::SystemV };
        let side = if windows {
            fold::Abi::Windows
        } else {
            fold::Abi::SystemV
        };
        let (image, call) = (label.link)(windows);
        match label.profile {
            Profile::Ef01 => {
                emperor_fold::check(abi, image).unwrap();
            }
            Profile::Er01 => {
                register::check(abi, image).unwrap();
            }
        }
        let contract = fold::check_profile(
            label.profile,
            side,
            image,
            label.table,
            label.maps[windows as usize],
        )
        .unwrap();
        assert!(std::ptr::eq(contract.image(), image));
        Self {
            label,
            windows,
            call,
            contract,
        }
    }
    fn eval(&self, seed: u8, input: &[u8]) -> u64 {
        let word = (self.call)(input, self.contract.encode(seed).unwrap()).unwrap();
        assert!(word >> 40 == 0 && (word as u32) as usize <= input.len());
        let q = self.contract.decode((word >> 32) as u8).unwrap();
        (u64::from(q) << 32) | u64::from(word as u32)
    }
    fn chunked(&self, terminal: u8, input: &[u8]) -> u64 {
        let mut q = 0;
        for chunk in input.chunks(4096) {
            let word = (self.call)(chunk, q).unwrap();
            assert!(word >> 40 == 0);
            q = (word >> 32) as u8;
            if q == terminal {
                assert_eq!(word as u32, 1);
                return (u64::from(self.contract.decode(q).unwrap()) << 32) | 1;
            }
            assert_eq!(word as u32, 0);
        }
        u64::from(self.contract.decode(q).unwrap()) << 32
    }
}

fn rows(t: &Table) -> Vec<u16> {
    (0..t.states())
        .flat_map(|s| {
            t.row(s as u8)
                .unwrap()
                .map(|e| u16::from(e.next) + 256 * u16::from(e.event))
        })
        .collect()
}

#[inline(never)]
fn dense(q: u8, table: &[u16], input: &[u8]) -> u64 {
    let mut state = q;
    let mut count = 0u32;
    for &b in input {
        let edge = table[256 * usize::from(state) + usize::from(b)];
        state = edge as u8;
        count += u32::from(edge >> 8);
    }
    (u64::from(state) << 32) | u64::from(count)
}
#[allow(unsafe_code)]
fn compiled(seed: u8, table: &[u16], x: &[u8]) -> u64 {
    unsafe extern "C" {
        fn dense_c(seed: u8, t: *const u16, p: *const u8, n: u32) -> u64;
    }
    // SAFETY: rows() built all 256 columns of each state, every next
    // state is valid, both input slices live throughout this read-only call.
    unsafe {
        dense_c(
            seed,
            table.as_ptr(),
            x.as_ptr(),
            u32::try_from(x.len()).unwrap(),
        )
    }
}

fn stress(programs: &[Accepted]) {
    let mut calls = 0;
    let mut r = 217u32;
    let data: Vec<_> = (0..8193)
        .map(|_| {
            r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            (r >> 24) as u8
        })
        .collect();
    for p in programs {
        let t = Table::parse(p.label.table).unwrap();
        let table = rows(&t);
        for s in (0..t.states()).map(|s| s as u8) {
            for b in 0..=255 {
                let x = [b];
                assert_eq!(p.eval(s, &x), dense(s, &table, &x));
                calls += 1;
            }
            for n in [
                0, 1, 2, 3, 7, 15, 31, 63, 64, 65, 255, 256, 257, 4095, 4096, 4097, 8192,
            ] {
                for start in [0, 1] {
                    let x = &data[start..start + n];
                    let want = dense(s, &table, x);
                    assert_eq!(p.eval(s, x), want);
                    assert_eq!(compiled(s, &table, x), want);
                    calls += 1;
                }
            }
        }
    }
    eprintln!(
        "{} static bindings, {calls} processor calls compared before timing",
        programs.len()
    );
}
fn stream(task: &str) -> Vec<u8> {
    let pattern: &[u8] = match task {
        "frames" => b"\x7eabc\x7eabcd\x7e\x7d\x5e\x00zz\x7e\x7d",
        "blocks" => b"data /* one */ /a\n x/**/y/* *\0 * /hello*/ ***\n",
        "members" => br#"{"k":"a:b","y":[{"key":0},"\\\""],"nested":{"x":false}}"#,
        "mbox" => b"From one\nnot a match\n>From a\nFrom two\r\n\nFrom \0\n",
        "interlock" => &[1, 2, 3, 0, 2, 0, 1, 3],
        _ => unreachable!(),
    };
    pattern.iter().copied().cycle().take(524288).collect()
}

fn limited(mut apply: impl FnMut(u8, &[u8]) -> u64, x: &[u8]) -> u64 {
    let mut q = 0;
    for c in x.chunks(4096) {
        let w = apply(q, c);
        assert!(w >> 32 <= 4);
        q = (w >> 32) as u8;
        if q == 4 {
            assert_eq!(w as u32, 1);
            return w;
        }
        assert_eq!(w as u32, 0)
    }
    u64::from(q) << 32
}

// Two balanced squares. Every ordered pair of distinct contenders
// occurs twice as consecutive entries within a row, even when n is odd.
fn order(n: usize) -> Vec<Vec<usize>> {
    assert!((2..=16).contains(&n));
    let base: Vec<_> = (0..n)
        .map(|j| {
            if j % 2 == 1 {
                (j + 1) / 2
            } else {
                (n - j / 2) % n
            }
        })
        .collect();
    let mut rows = Vec::new();
    for reverse in [false, true] {
        for i in 0..n {
            let mut row: Vec<_> = base.iter().map(|a| (a + i) % n).collect();
            if reverse {
                row.reverse()
            }
            rows.push(row);
        }
    }
    let mut counts = vec![vec![0; n]; n];
    let mut pairs = counts.clone();
    for row in &rows {
        for (pos, &j) in row.iter().enumerate() {
            counts[pos][j] += 1
        }
        for p in row.windows(2) {
            pairs[p[0]][p[1]] += 1;
        }
    }
    for i in 0..n {
        for j in 0..n {
            assert_eq!(counts[i][j], 2);
            assert_eq!(pairs[i][j], if i == j { 0 } else { 2 });
        }
    }
    rows
}
fn bench(programs: &[Accepted], task: &str, case: &str, x: &[u8]) {
    let subset = programs
        .iter()
        .filter(|p| p.label.task == task && p.windows == cfg!(windows))
        .collect::<Vec<_>>();
    let policy = subset[0].label.table;
    let spec = Table::parse(policy).unwrap();
    let table = rows(&spec);
    let expected = dense(0, &table, x);
    if case == "readings" {
        assert_eq!(expected, 720);
    }
    let data = (spec.states() <= 8).then(|| {
        let v = splendida::packed::derive(splendida::packed::Layout::P64, policy).unwrap();
        Aligned::<2048>(v.as_bytes().try_into().unwrap())
    });
    let abi = if cfg!(windows) {
        Abi::Windows
    } else {
        Abi::SystemV
    };
    let mut runners: Vec<(&str, Box<dyn Fn(&[u8]) -> u64 + '_>)> = vec![
        ("rust-dense", Box::new(|x| dense(0, &table, x))),
        ("c-dense", Box::new(|x| compiled(0, &table, x))),
    ];
    runners.push(("rust-repeat", Box::new(|x| dense(0, &table, x))));
    if task == "interlock" {
        FirstFault::check(policy, 4).unwrap();
        runners.push((
            "rust-4096",
            Box::new(|x| limited(|s, b| dense(s, &table, b), x)),
        ));
        runners.push((
            "c-4096",
            Box::new(|x| limited(|s, b| compiled(s, &table, b), x)),
        ));
    }
    if let Some(v) = data.as_ref() {
        let packed = Binding::check(Layout::P64, abi, policy, &v.0).unwrap();
        if let Some(feature) = emperor_grouped::Bmi2::detect() {
            let fast = emperor_grouped::Accelerated::four(feature, packed).unwrap();
            runners.push((
                "gb4f",
                Box::new(move |x| {
                    let r = fast.start().push(x).unwrap();
                    (u64::from(r.state) << 32) | r.count
                }),
            ));
            if task == "interlock" {
                runners.push((
                    "gb4f-4096",
                    Box::new(move |x| {
                        let mut cursor = fast.start();
                        for b in x.chunks(4096) {
                            if cursor.push(b).unwrap().state == 4 {
                                break;
                            }
                        }
                        let r = cursor.report();
                        (u64::from(r.state) << 32) | r.count
                    }),
                ));
            }
        }
        runners.push((
            "p64f",
            Box::new(move |x| {
                let r = packed.start().push(x).unwrap();
                (u64::from(r.state) << 32) | r.count
            }),
        ));
    }
    if task == "interlock" {
        let packed = Binding::check(Layout::P64, abi, policy, &data.as_ref().unwrap().0).unwrap();
        runners.push((
            "p64f-4096",
            Box::new(move |x| {
                let mut cursor = packed.start();
                for b in x.chunks(4096) {
                    if cursor.push(b).unwrap().state == 4 {
                        break;
                    }
                }
                let r = cursor.report();
                (u64::from(r.state) << 32) | r.count
            }),
        ));
    }
    for &p in &subset {
        assert_eq!(p.label.table, policy);
        runners.push((p.label.version, Box::new(move |x| p.eval(0, x))));
        if task == "interlock" {
            let proof = FirstFault::check(policy, 4).unwrap();
            let terminal = proof.representative(&p.contract).unwrap();
            assert_eq!(terminal, 255);
            runners.push(("factor-4096", Box::new(move |x| p.chunked(terminal, x))));
        }
    }
    // Preflight every operation. Balance positions and predecessor pairs.
    for (_, runner) in &runners {
        assert_eq!(runner(x), expected)
    }
    for (round, row) in order(runners.len()).iter().enumerate() {
        for (j, &k) in row.iter().enumerate() {
            let (method, run) = &runners[k];
            let start = Instant::now();
            for _ in 0..6 {
                assert_eq!(black_box(run(black_box(x))), expected);
            }
            let ns = start.elapsed().as_nanos();
            println!(
                "{task},{case},{method},{round},{j},{},6,{expected},{ns}",
                x.len()
            );
        }
    }
}
fn main() {
    let programs: Vec<_> = fixed::all()
        .into_iter()
        .flat_map(|v| [false, true].map(|w| Accepted::admit(v, w)))
        .collect();
    stress(&programs);
    if std::env::args_os().len() == 1 {
        return;
    }
    assert_eq!(
        std::env::args_os().skip(1).collect::<Vec<_>>(),
        ["--measure"]
    );
    println!("task,case,method,round,slot,bytes,repeats,word,elapsed_ns");
    // A real record corpus. Cross-checked by report.py with a JSON parser.
    let lines: Vec<_> = include_bytes!("../../../../os/query/reading/readings.jsonl")
        .split(|b| *b == b'\n')
        .filter(|s| !s.is_empty())
        .collect();
    assert_eq!(lines.len(), 30);
    let mut records = vec![b'['];
    for line in lines.iter().cycle().take(240) {
        if records.len() > 1 {
            records.push(b',');
        }
        records.extend(*line);
    }
    records.push(b']');
    assert_eq!(records.len(), 616001);
    bench(&programs, "members", "readings", &records);
    for task in ["members", "frames", "blocks", "mbox", "interlock"] {
        let mut x = stream(task);
        bench(&programs, task, "pattern", &x);
        if task == "interlock" {
            for (pos, name) in [
                (524287, "late"),
                (262144, "half"),
                (4096, "next"),
                (5, "early"),
            ] {
                let old = x[pos];
                x[pos] = 255;
                bench(&programs, task, name, &x);
                x[pos] = old;
            }
        } else {
            let mut r = 7131u32;
            for b in x.iter_mut() {
                r = r.wrapping_mul(1664525).wrapping_add(1013904223);
                *b = (r >> 24) as u8;
            }
            bench(&programs, task, "uniform", &x);
        }
    }
}
