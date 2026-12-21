//! Single-stream comparison. Only fixed, reviewed programs
//! selected for the local platform. No file bytes enter executable memory.
#![deny(unsafe_op_in_unsafe_fn)]
use splendida::fold::{self, Abi, Profile};
use std::{hint::black_box, time::Instant};
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "windows", target_os = "linux")
)))]
compile_error!("Only Linux and Windows x86-64 targets are supported");
include!("slots.rs");
type Scan = unsafe extern "C" fn(*const u8, u32, u8) -> u64;

#[cfg(windows)]
const ABI: Abi = Abi::Windows;
#[cfg(target_os = "linux")]
const ABI: Abi = Abi::SystemV;
const START: usize = if cfg!(windows) { 17 } else { 19 };
const OFF: usize = 64 - START;
const SHORT: &[u8] = if cfg!(windows) {
    include_bytes!("windows.bin")
} else {
    include_bytes!("sysv.bin")
};
const RICH: &[u8] = if cfg!(windows) {
    include_bytes!("detail/windows.bin")
} else {
    include_bytes!("detail/sysv.bin")
};
const INERT: &[u8] = if cfg!(windows) {
    include_bytes!("detail/inert-windows.bin")
} else {
    include_bytes!("detail/inert-sysv.bin")
};

leaf!(fr_n0, N0, "C", SHORT, OFF);
leaf!(fr_n1, N1, "C", SHORT, (OFF + 12) % 64);
leaf!(fr_n2, N2, "C", SHORT, (OFF + 22) % 64);
leaf!(fr_f0, F0, "C", RICH, OFF);
leaf!(fr_f1, F1, "C", RICH, (OFF + 12) % 64);
leaf!(fr_f2, F2, "C", RICH, (OFF + 22) % 64);
leaf!(fr_i0, I0, "C", INERT, OFF);
leaf!(fr_i1, I1, "C", INERT, (OFF + 12) % 64);
leaf!(fr_i2, I2, "C", INERT, (OFF + 22) % 64);

#[derive(Clone, Copy)]
struct Method {
    name: &'static str,
    pos: usize,
    scan: Scan,
    compact: bool,
}
fn bind(
    name: &'static str,
    pos: usize,
    scan: Scan,
    text: &[u8],
    bytes: &[u8],
    compact: bool,
) -> Method {
    assert_eq!(scan as *const u8, text.as_ptr());
    assert_eq!((text.as_ptr() as usize + START) % 64, pos);
    assert_eq!(&text[..bytes.len()], bytes);
    assert!(text[bytes.len()..].iter().all(|&v| v == PAD));
    let abi = if cfg!(windows) {
        emperor_fold::Abi::Windows
    } else {
        emperor_fold::Abi::SystemV
    };
    let table: &[u8] = if compact {
        include_bytes!("spans.ft01")
    } else {
        include_bytes!("detail/spans.ft01")
    };
    let proof: &[u8] = match (ABI, compact) {
        (Abi::SystemV, true) => include_bytes!("sysv.sf01"),
        (Abi::SystemV, false) => include_bytes!("detail/sysv.sf01"),
        (Abi::Windows, true) => include_bytes!("windows.sf01"),
        (Abi::Windows, false) => include_bytes!("detail/windows.sf01"),
    };
    let code = &text[..bytes.len()];
    emperor_fold::register::check(abi, code).unwrap();
    fold::check_profile(Profile::Er01, ABI, code, table, proof).unwrap();
    Method {
        name,
        pos,
        scan,
        compact,
    }
}

fn methods() -> [Method; 11] {
    // SAFETY: each immutable symbol aliases a constant-size block of
    // reviewed instructions and padding on a readable text segment.
    unsafe {
        [
            bind("compact", 0, fr_n0, &N0, SHORT, true),
            bind("compact", 12, fr_n1, &N1, SHORT, true),
            bind("compact", 22, fr_n2, &N2, SHORT, true),
            bind("detail", 0, fr_f0, &F0, RICH, false),
            bind("detail", 12, fr_f1, &F1, RICH, false),
            bind("detail", 22, fr_f2, &F2, RICH, false),
            bind("inert", 0, fr_i0, &I0, INERT, false),
            bind("inert", 12, fr_i1, &I1, INERT, false),
            bind("inert", 22, fr_i2, &I2, INERT, false),
            Method {
                name: "rust-direct",
                pos: 64,
                scan: direct,
                compact: false,
            },
            Method {
                name: "rust-bits",
                pos: 64,
                scan: bits,
                compact: false,
            },
        ]
    }
}

#[inline(never)]
unsafe extern "C" fn direct(data: *const u8, len: u32, mut state: u8) -> u64 {
    // SAFETY: only called with the length of a borrowed slice.
    let bytes = unsafe { std::slice::from_raw_parts(data, len as usize) };
    let mut count = 0u32;
    for &b in bytes {
        if b == 126 {
            count += u32::from(state == 5);
            state = 1;
        } else if b == 125 && state < 8 {
            state += 8;
        } else {
            state &= 7;
            if state != 0 && state < 5 {
                state += 1;
            }
        }
    }
    ((state as u64) << 32) | count as u64
}

#[inline(never)]
unsafe extern "C" fn bits(data: *const u8, len: u32, mut state: u8) -> u64 {
    // SAFETY: only called with the length of a borrowed slice.
    let bytes = unsafe { std::slice::from_raw_parts(data, len as usize) };
    let mut count = 0u32;
    for &x in bytes {
        let n = state & 7;
        let flag = x == 126;
        let esc = (x == 125) & (state < 8);
        let inc = u8::from((n > 0) & (n < 5) & !esc);
        count += u32::from(flag & (state == 5));
        state = if flag {
            1
        } else {
            (n + inc) | (u8::from(esc) << 3)
        };
    }
    ((state as u64) << 32) | count as u64
}

fn project(z: u8) -> u8 {
    match z {
        8 => 0,
        13 => 12,
        _ => z,
    }
}

fn cross(short: bool, bytes: &[u8], q: &mut u8) -> u64 {
    let mut escape = *q >= 8;
    let mut length = *q & 7;
    let mut total = 0;
    for &b in bytes {
        if b == 0x7e {
            if length == 5 && !escape {
                total += 1;
            }
            escape = false;
            length = 1;
        } else if b == 0x7d && !escape {
            escape = true;
        } else {
            if length != 0 {
                length = (length + 1).min(5);
            }
            escape = false;
        }
    }
    *q = length + u8::from(escape) * 8;
    let carried = if short { project(*q) } else { *q };
    ((carried as u64) << 32) | total
}

struct Rand(u64);
impl Rand {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as usize
    }
    fn shuffle<T>(&mut self, items: &mut [T]) {
        for k in (1..items.len()).rev() {
            items.swap(k, self.next() % (k + 1));
        }
    }
}

struct Corpus {
    name: &'static str,
    data: Vec<u8>,
    lens: Vec<u32>,
}
fn corpus(name: &'static str) -> Corpus {
    let mut r = Rand(0xa3b286f037);
    let lens: Vec<u32> = if name == "tiny" {
        (0..65536).map(|_| 1 + (r.next() % 16) as u32).collect()
    } else {
        vec![8191; 192]
    };
    let bytes = lens.iter().map(|&x| x as usize).sum::<usize>();
    let mut data = Vec::with_capacity(bytes);
    let mut remaining = 0;
    while data.len() < bytes {
        let byte = r.next() as u8;
        match name {
            "uniform" | "tiny" => data.push(byte),
            "flat" => data.push(65),
            "flips" => data.push(125),
            "delimiters" => data.push([125, 126, 125, 65][byte as usize % 4]),
            "stuffed" => {
                if remaining == 0 {
                    data.push(126);
                    remaining = 32 + (r.next() % 1450);
                } else {
                    if byte == 125 || byte == 126 {
                        data.extend([125, byte ^ 32])
                    } else {
                        data.push(byte)
                    }
                    remaining -= 1;
                }
            }
            _ => unreachable!(),
        }
    }
    data.truncate(bytes);
    Corpus { name, data, lens }
}
// Per-call equality outside the measured loop. Every timed pass also
// checks the aggregate count and final native state against its control.
fn reference(m: Method, c: &Corpus) -> (u64, u8) {
    let mut actual = 0;
    let mut want = 0;
    let mut offset = 0;
    let mut total = 0;
    for &n in &c.lens {
        let data = &c.data[offset..offset + n as usize];
        offset += n as usize;
        let expected = cross(m.compact, data, &mut want);
        // SAFETY: the checked constant consumes a live range, valid
        // representation and exact length under the local C ABI.
        let word = unsafe { (m.scan)(data.as_ptr(), n, actual) };
        assert_eq!(word, expected);
        actual = (word >> 32) as u8;
        total += word as u32 as u64;
    }
    assert_eq!(offset, c.data.len());
    (total, actual)
}
#[inline(never)]
fn run(scan: Scan, c: &Corpus) -> (u64, u8) {
    let mut total = 0;
    let mut carry = 0;
    let mut pos = 0;
    for &n in &c.lens {
        let data = &c.data[pos..pos + n as usize];
        pos += n as usize;
        // SAFETY: same reviewed entries and ranges as reference. The
        // detailed, inert and compact images all preserve legal seeds.
        let z = unsafe { scan(data.as_ptr(), n, carry) };
        carry = (z >> 32) as u8;
        total += z as u32 as u64;
    }
    (total, carry)
}

mod followup;
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.is_empty() {
        measure(
            methods(),
            ["flat", "flips", "delimiters", "uniform", "stuffed", "tiny"].map(corpus),
            Rand(0x6d5738f6c),
            11,
            1,
        )
    } else if args.len() == 1 && args[0] == "--followup" {
        measure(
            followup::proposals(),
            followup::inputs(),
            Rand(0x3a567db4701),
            13,
            2,
        )
    } else {
        panic!("expected no arguments or --followup")
    }
}

fn measure<const N: usize, const K: usize>(
    m: [Method; N],
    cases: [Corpus; K],
    mut order: Rand,
    samples: usize,
    warm: usize,
) {
    let expected: Vec<_> = cases.iter().map(|c| m.map(|f| reference(f, c))).collect();
    let mut rows = Vec::with_capacity(samples * N * cases.len());
    for epoch in 0..(warm + samples) {
        let mut outer: [usize; K] = std::array::from_fn(|i| i);
        order.shuffle(&mut outer);
        for i in outer {
            let c = &cases[i];
            let mut indices: [usize; N] = std::array::from_fn(|i| i);
            order.shuffle(&mut indices);
            for (place, j) in indices.into_iter().enumerate() {
                let f = m[j];
                let start = Instant::now();
                let got = black_box(run(black_box(f.scan), black_box(c)));
                let elapsed = start.elapsed().as_nanos();
                assert_eq!(got, expected[i][j]);
                if epoch >= warm {
                    rows.push((epoch + 1 - warm, place, c, f, elapsed, got));
                }
            }
        }
    }
    println!("round,order,case,parts,bytes,method,head,ns,events,raw");
    for (epoch, place, c, f, elapsed, (count, seed)) in rows {
        println!(
            "{epoch},{place},{},{},{},{},{},{elapsed},{count},{seed}",
            c.name,
            c.lens.len(),
            c.data.len(),
            f.name,
            f.pos
        );
    }
}
