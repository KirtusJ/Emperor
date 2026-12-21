//! In-process paired timings for the fixed replacement-count policy.
//! See MEASUREMENT.md for the design and README.md for the calling contract.
#![deny(unsafe_code)]
#[path = "../applications/utf8/contract.rs"]
pub mod contract;
// The same two audited linked symbols used by the previous experiment.
#[allow(unsafe_code)]
#[path = "../applications/utf8/fixed.rs"]
pub mod fixed;

use emperor_fold::{packed as types, register};
use emperor_linked::{Abi, Aligned, Binding, Layout, Report};
use splendida::{fold, packed};
use std::{fs, hint::black_box as barrier, time::Instant};

const SPEC: &[u8] = include_bytes!("../applications/utf8/scalars.ft01");
const ABI: Abi = if cfg!(windows) {
    Abi::Windows
} else {
    Abi::SystemV
};
const ONE: usize = 1024 * 1024;
#[cfg(all(gb01, not(bounded)))]
compile_error!("the GB01 comparison requires the bounded arithmetic control");
#[cfg(gb01)]
use emperor_grouped::{Accelerated, Bmi2};
#[cfg(gb01)]
const NAMES: [&str; 4] = ["rust64", "P64F", "GB01F", "ER01"];
#[cfg(gb01)]
const ORDER: [usize; 4] = [0, 1, 3, 2];
#[cfg(not(gb01))]
const NAMES: [&str; 8] = [
    "P32F", "P64F", "rust32", "rust64", "unscaled", "ER01", "matrix", "branch",
];
#[cfg(not(gb01))]
const ORDER: [usize; 8] = [0, 1, 7, 2, 6, 3, 5, 4];

#[repr(align(64))]
struct Tables {
    nibble: [u32; 256],
    scaled: [u64; 256],
    unscaled: [u64; 256],
    matrix: [[u16; 256]; 8],
}

impl Tables {
    #[inline(never)]
    fn new() -> Self {
        let mut t = Self {
            nibble: [0; 256],
            scaled: [0; 256],
            unscaled: [0; 256],
            matrix: [[0; 256]; 8],
        };
        for s in 0..8 {
            for x in 0..256 {
                let (q, e) = contract::step(s as u8, x as u8);
                t.nibble[x] |= u32::from(q | ((e as u8) << 3)) << (s * 4);
                t.scaled[x] |= u64::from((q << 3) | ((e as u8) << 6)) << (s * 8);
                t.unscaled[x] |= u64::from(q | ((e as u8) << 6)) << (s * 8);
                t.matrix[s][x] = u16::from(q) << 8 | u16::from(e);
            }
        }
        t
    }

    fn agree(&self, p32: &[u8], p64: &[u8]) {
        for index in 0..256 {
            assert_eq!(self.nibble[index].to_le_bytes(), p32[index * 4..][..4]);
            assert_eq!(self.scaled[index].to_le_bytes(), p64[index * 8..][..8]);
        }
    }
}

// All three private callers take chunks checked at the call boundary,
// or single bytes during preflight. Each iteration adds at most one
// to a local initially zero count. Even the last sum fits in u32.
#[inline(always)]
fn add_event(n: u32, bit: u32) -> u32 {
    if cfg!(bounded) {
        n.wrapping_add(bit)
    } else {
        n + bit
    }
}

#[inline(never)]
fn rust32(t: &[u32; 256], x: &[u8], seed: u8) -> u64 {
    let mut v = u32::from(seed);
    let mut n = 0u32;
    for &b in x {
        v = t[usize::from(b)].wrapping_shr(v.wrapping_mul(4));
        n = add_event(n, (v >> 3) & 1);
    }
    u64::from(n) | (u64::from(v & 7) << 32)
}

#[inline(never)]
fn rust64(t: &[u64; 256], x: &[u8], seed: u8) -> u64 {
    let mut v = u64::from(seed) << 3;
    let mut n = 0u32;
    for &b in x {
        v = t[usize::from(b)].wrapping_shr(v as u32);
        n = add_event(n, ((v >> 6) & 1) as u32);
    }
    u64::from(n) | (((v >> 3) & 7) << 32)
}

#[inline(never)]
fn unscaled(t: &[u64; 256], x: &[u8], seed: u8) -> u64 {
    let mut v = u64::from(seed);
    let mut n = 0u32;
    for &b in x {
        v = t[usize::from(b)].wrapping_shr((v as u32).wrapping_mul(8));
        n = add_event(n, ((v >> 6) & 1) as u32);
    }
    u64::from(n) | ((v & 7) << 32)
}

#[inline(never)]
fn matrix(t: &[[u16; 256]; 8], x: &[u8], seed: u8) -> u64 {
    let mut state = usize::from(seed);
    let mut n = 0u32;
    for &b in x {
        let item = t[state][usize::from(b)];
        n += u32::from(item as u8);
        state = usize::from(item >> 8);
    }
    u64::from(n) | ((state as u64) << 32)
}

#[inline(never)]
fn linked(binding: Binding<'_>, x: &[u8], width: usize) -> Report {
    let mut c = binding.start();
    for chunk in x.chunks(width) {
        c.push(chunk).unwrap();
    }
    c.report()
}

#[inline(never)]
fn checked(x: &[u8], width: usize, f: impl Fn(&[u8], u8) -> u64) -> Report {
    let mut report = Report::default();
    for chunk in x.chunks(width) {
        let len = u32::try_from(chunk.len()).unwrap();
        let word = f(chunk, report.state);
        assert!(word >> 32 < 8 && word as u32 <= len);
        report.length += u64::from(len);
        report.count += u64::from(word as u32);
        report.state = (word >> 32) as u8;
    }
    report
}

#[cfg(gb01)]
#[inline(never)]
fn grouped(binding: Accelerated<'_>, x: &[u8], w: usize) -> Report {
    let mut cursor = binding.start();
    for part in x.chunks(w) {
        cursor.push(part).unwrap();
    }
    cursor.report()
}

struct Group<'a> {
    #[cfg(gb01)]
    fast: Accelerated<'a>,
    p32: Binding<'a>,
    p64: Binding<'a>,
    t: &'a Tables,
}

impl Group<'_> {
    #[cfg(gb01)]
    fn run(&self, who: usize, x: &[u8], w: usize) -> Report {
        match who {
            0 => checked(x, w, |z, s| rust64(&self.t.scaled, z, s)),
            1 => linked(self.p64, x, w),
            2 => grouped(self.fast, x, w),
            3 if cfg!(windows) => checked(x, w, fixed::windows),
            3 => checked(x, w, fixed::sysv),
            _ => unreachable!(),
        }
    }

    #[cfg(not(gb01))]
    fn run(&self, who: usize, x: &[u8], w: usize) -> Report {
        let t = self.t;
        match who {
            0 => linked(self.p32, x, w),
            1 => linked(self.p64, x, w),
            2 => checked(x, w, |z, s| rust32(&t.nibble, z, s)),
            3 => checked(x, w, |z, s| rust64(&t.scaled, z, s)),
            4 => checked(x, w, |z, s| unscaled(&t.unscaled, z, s)),
            5 if cfg!(windows) => checked(x, w, fixed::windows),
            5 => checked(x, w, fixed::sysv),
            6 => checked(x, w, |z, s| matrix(&t.matrix, z, s)),
            7 => checked(x, w, contract::scan),
            _ => unreachable!(),
        }
    }
}

// One invocation is one whole stream, possibly delivered in many pieces.
#[inline(never)]
fn bulk(x: &[u8]) -> u64 {
    String::from_utf8_lossy(x).chars().count() as u64
}

fn preparation<B>(op: &str, iterations: usize, mut f: impl FnMut() -> B) {
    barrier(f());
    for round in 0..16 {
        let start = Instant::now();
        for _ in 0..iterations {
            barrier(f());
        }
        println!(
            "setup,{op},0,{round},0,0,{iterations},{},0,0",
            start.elapsed().as_nanos()
        );
    }
}

fn setup(g: &Group<'_>) {
    for (mode, proof, make, typecheck, bind, b) in [
        (
            Layout::P32,
            packed::Layout::P32,
            "generate32",
            "type32",
            "binding32",
            g.p32,
        ),
        (
            Layout::P64,
            packed::Layout::P64,
            "generate64",
            "type64",
            "binding64",
            g.p64,
        ),
    ] {
        let image = b.evidence().image();
        let data = b.evidence().data();
        preparation(make, 96, || packed::derive(proof, barrier(SPEC)).unwrap());
        preparation(typecheck, 1024, || {
            types::check_fenced(mode, ABI, barrier(image), barrier(data)).unwrap()
        });
        preparation(bind, 96, || {
            Binding::check(mode, ABI, barrier(SPEC), barrier(data)).unwrap()
        });
    }
    #[cfg(gb01)]
    {
        let proof = g.p64.evidence();
        let code = g.fast.evidence().image();
        let feature = Bmi2::detect().expect("BMI2 support");
        preparation("full", 96, || {
            splendida::grouped::check_fenced(
                proof.abi(),
                4,
                barrier(SPEC),
                barrier(code),
                barrier(proof.data()),
            )
            .unwrap()
        });
        preparation("transfer", 1024, || {
            splendida::grouped::transfer_fenced(barrier(proof), 4, barrier(code)).unwrap()
        });
        preparation("accelerated", 1024, || {
            Accelerated::four(feature, barrier(g.p64)).unwrap()
        });
    }
}

fn verify_er01() {
    let (abi, raw, proof): (_, _, &[u8]) = if cfg!(windows) {
        (
            fold::Abi::Windows,
            include_bytes!("../applications/utf8/windows.bin") as &[u8],
            include_bytes!("../applications/utf8/windows.sf01"),
        )
    } else {
        (
            fold::Abi::SystemV,
            include_bytes!("../applications/utf8/sysv.bin") as &[u8],
            include_bytes!("../applications/utf8/sysv.sf01"),
        )
    };
    let r = register::check(ABI, raw).unwrap();
    let claim = fold::check_profile(fold::Profile::Er01, abi, raw, SPEC, proof).unwrap();
    for s in 0..8 {
        assert_eq!(claim.encode(s), Some(s));
        for x in 0..=255 {
            assert_eq!(r.step(s, x), contract::step(s, x));
        }
    }
}

fn prepare_fixture(g: &Group<'_>) {
    let t = g.t;
    for seed in 0..8u8 {
        for b in 0..=255 {
            let data = [b];
            let expected = contract::scan(&data, seed);
            assert_eq!(rust32(&t.nibble, &data, seed), expected);
            assert_eq!(rust64(&t.scaled, &data, seed), expected);
            assert_eq!(unscaled(&t.unscaled, &data, seed), expected);
            assert_eq!(matrix(&t.matrix, &data, seed), expected);
            if cfg!(windows) {
                assert_eq!(fixed::windows(&data, seed), expected);
            } else {
                assert_eq!(fixed::sysv(&data, seed), expected);
            }
        }
    }
    let states: [&[u8]; 8] = [
        b"", b"\xc2", b"\xe1", b"\xf1", b"\xe0", b"\xed", b"\xf0", b"\xf4",
    ];
    for (seed, head) in states.iter().enumerate() {
        for b in 0..=255 {
            let mut probe = head.to_vec();
            probe.push(b);
            let (state, flag) = contract::step(seed as u8, b);
            for profile in [g.p32, g.p64] {
                let mut c = profile.start();
                let prev = c.push(head).unwrap();
                assert_eq!(prev.state, seed as u8);
                assert_eq!(c.push(&[]).unwrap(), prev);
                let now = c.push(&[b]).unwrap();
                assert_eq!(
                    (now.count - prev.count, now.state),
                    (u64::from(flag), state)
                );
                assert_eq!(now, linked(profile, &probe, 3));
            }
        }
    }
}

const CASES: [(&str, usize, u64); 5] = [
    ("emoji", 669326, 623275),
    ("layout", 2318308, 1974996),
    ("ascii", ONE, 1048576),
    ("random", ONE, 993228),
    ("late", ONE, 393216),
];
struct Data {
    name: &'static str,
    x: Vec<u8>,
    expected: Report,
}
impl Data {
    fn widths(&self) -> [usize; 4] {
        [1, 32, 4096, self.x.len()]
    }
    fn read(root: &std::path::Path, (name, n, k): (&'static str, usize, u64)) -> Self {
        let path = root.join(format!("{name}.data"));
        assert_eq!(fs::metadata(&path).unwrap().len(), n as u64);
        let x = fs::read(path).unwrap();
        assert_eq!(x.len(), n);
        let word = contract::scan(&x, 0);
        assert_eq!(word & 0xffffffff, k);
        assert!(word >> 32 < 8);
        assert_eq!(bulk(&x), k);
        let expected = Report {
            count: k,
            length: n as u64,
            state: (word >> 32) as u8,
        };
        Self { name, x, expected }
    }
    fn validate(&self, g: &Group<'_>) {
        for width in self.widths() {
            for (i, label) in NAMES.iter().enumerate() {
                assert_eq!(
                    g.run(i, &self.x, width),
                    self.expected,
                    "{} {width} {label}",
                    self.name
                );
            }
        }
    }
    fn time(&self, g: &Group<'_>) {
        let name = self.name;
        let n = self.x.len();
        let reps = ONE.div_ceil(n);
        let k = self.expected.count;
        let state = self.expected.state;
        for width in self.widths() {
            let call = |i| barrier(barrier(g).run(i, barrier(&self.x), barrier(width)));
            for i in 0..NAMES.len() {
                assert_eq!(call(i), self.expected);
            }
            for round in 0..16 {
                for (pos, &j) in ORDER.iter().enumerate() {
                    let i = (j + round) % NAMES.len();
                    let start = Instant::now();
                    for _ in 0..reps {
                        assert_eq!(call(i), self.expected);
                    }
                    let ns = start.elapsed().as_nanos();
                    println!(
                        "{name},{},{width},{round},{pos},{n},{reps},{ns},{k},{state}",
                        NAMES[i]
                    );
                }
            }
        }
        assert_eq!(bulk(&self.x), k);
        for round in 0..16 {
            let start = Instant::now();
            for _ in 0..reps {
                assert_eq!(barrier(bulk(barrier(&self.x))), k);
            }
            let ns = start.elapsed().as_nanos();
            println!("{name},lossy,{n},{round},0,{n},{reps},{ns},{k},-");
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [mode, path] = args.as_slice() else {
        panic!("--check or --time plus fixture directory")
    };
    assert!(mode == "--time" || mode == "--check");
    assert_eq!(contract::table(), SPEC);
    verify_er01();
    let s = packed::derive(packed::Layout::P32, SPEC).unwrap();
    let l = packed::derive(packed::Layout::P64, SPEC).unwrap();
    let p32 = Aligned::<1024>(s.as_bytes().try_into().unwrap());
    let p64 = Aligned::<2048>(l.as_bytes().try_into().unwrap());
    let t = Tables::new();
    t.agree(&p32.0, &p64.0);
    let primary = Binding::check(Layout::P64, ABI, SPEC, &p64.0).unwrap();
    let g = Group {
        #[cfg(gb01)]
        fast: Accelerated::four(Bmi2::detect().expect("BMI2 required"), primary).unwrap(),
        p32: Binding::check(Layout::P32, ABI, SPEC, &p32.0).unwrap(),
        p64: primary,
        t: &t,
    };
    prepare_fixture(&g);
    let cases = CASES.map(|row| Data::read(path.as_ref(), row));
    for item in &cases {
        item.validate(&g);
    }
    if mode == "--check" {
        for item in &cases {
            println!(
                "{} {} {} {}",
                item.name,
                item.x.len(),
                item.expected.count,
                item.expected.state
            );
        }
        return;
    }
    println!("case,path,width,round,position,bytes,repetitions,elapsed_ns,count,state");
    setup(&g);
    for item in cases {
        item.time(&g);
    }
}
