//! Independent inputs and two more Rust controls for the chosen schedule.
use super::*;
const MASK: &[u8] = if cfg!(windows) {
    include_bytes!("detail/mask-windows.bin")
} else {
    include_bytes!("detail/mask-sysv.bin")
};
leaf!(fr_r0, R0, "C", MASK, (OFF + 0) % 64);
leaf!(fr_r1, R1, "C", MASK, (OFF + 12) % 64);
leaf!(fr_r2, R2, "C", MASK, (OFF + 22) % 64);
const EXTRA: &[u8] = if cfg!(windows) {
    include_bytes!("detail/dependent-windows.bin")
} else {
    include_bytes!("detail/dependent-sysv.bin")
};
leaf!(fr_p0, P0, "C", EXTRA, (OFF + 0) % 64);
leaf!(fr_p1, P1, "C", EXTRA, (OFF + 12) % 64);
leaf!(fr_p2, P2, "C", EXTRA, (OFF + 22) % 64);
const FRESH: &[u8] = if cfg!(windows) {
    include_bytes!("detail/independent-windows.bin")
} else {
    include_bytes!("detail/independent-sysv.bin")
};
leaf!(fr_k0, K0, "C", FRESH, (OFF + 0) % 64);
leaf!(fr_k1, K1, "C", FRESH, (OFF + 12) % 64);
leaf!(fr_k2, K2, "C", FRESH, (OFF + 22) % 64);

pub(super) fn proposals() -> [Method; 16] {
    let base = methods();
    // SAFETY: the RX aliases and sizes are fixed by slots.rs.
    unsafe {
        [
            base[3],
            base[4],
            base[5],
            bind("mask", 0, fr_r0, &R0, MASK, false),
            bind("mask", 12, fr_r1, &R1, MASK, false),
            bind("mask", 22, fr_r2, &R2, MASK, false),
            bind("dependent", 0, fr_p0, &P0, EXTRA, false),
            bind("dependent", 12, fr_p1, &P1, EXTRA, false),
            bind("dependent", 22, fr_p2, &P2, EXTRA, false),
            bind("independent", 0, fr_k0, &K0, FRESH, false),
            bind("independent", 12, fr_k1, &K1, FRESH, false),
            bind("independent", 22, fr_k2, &K2, FRESH, false),
            base[9],
            base[10],
            Method {
                name: "rust-dense",
                pos: 64,
                scan: dense,
                compact: false,
            },
            Method {
                name: "rust-class",
                pos: 64,
                scan: grouped,
                compact: false,
            },
        ]
    }
}

// Ordinary, escape or flag. The fourth cell lets the index use two bits.
const fn category(b: u8) -> usize {
    match b {
        125 => 1,
        126 => 2,
        _ => 0,
    }
}
const fn step(y: usize, c: usize) -> u8 {
    let n = (y & 7) as u8;
    if c == 2 {
        return if y == 5 { 17 } else { 1 };
    }
    if c == 1 && y < 8 {
        return (y as u8) + 8;
    }
    if n == 0 {
        0
    } else if n < 5 {
        n + 1
    } else {
        5
    }
}
const fn classes() -> [u8; 256] {
    let mut map = [0; 256];
    let mut i = 0;
    while i < 256 {
        map[i] = category(i as u8) as u8;
        i += 1
    }
    map
}
const fn table<const N: usize>(bits: usize) -> [u8; N] {
    let mut values = [0u8; N];
    let mut i = 0;
    while i < N {
        let cat = if bits == 2 { i & 3 } else { category(i as u8) };
        values[i] = step(i >> bits, cat);
        i += 1;
    }
    values
}
static DENSE: [u8; 4096] = table(8);
static CLASS: [u8; 256] = classes();
static GROUP: [u8; 64] = table(2);

#[inline(never)]
unsafe extern "C" fn dense(p: *const u8, n: u32, mut s: u8) -> u64 {
    // SAFETY: benchmark input uses a slice and its exact length.
    let input = unsafe { std::slice::from_raw_parts(p, n as usize) };
    let mut events = 0u32;
    for &b in input {
        s = DENSE[(usize::from(s & 15) << 8) | usize::from(b)];
        events += u32::from(s >> 4);
    }
    (u64::from(s & 15) << 32) | u64::from(events)
}

#[inline(never)]
unsafe extern "C" fn grouped(p: *const u8, n: u32, mut s: u8) -> u64 {
    // SAFETY: same ABI and input lifetime as dense.
    let input = unsafe { std::slice::from_raw_parts(p, n as usize) };
    let mut events = 0u32;
    for &b in input {
        s = GROUP[(usize::from(s & 15) << 2) | usize::from(CLASS[b as usize] & 3)];
        events += u32::from(s >> 4);
    }
    (u64::from(s & 15) << 32) | u64::from(events)
}

fn remainder(bytes: &[u8]) -> u16 {
    let mut a = 0xffffu16;
    for &b in bytes {
        a ^= u16::from(b);
        for _ in 0..8 {
            let m = if a & 1 == 1 { 0x8408 } else { 0 };
            a = (a >> 1) ^ m
        }
    }
    a
}

fn emit(dst: &mut Vec<u8>, payload: &[u8]) {
    // Test-only frame-shaped data. Do not put these on a link.
    let mut framed = vec![0xff, 3, 0x00, 0xfd];
    framed.extend(payload);
    let check = (!remainder(&framed)).to_le_bytes();
    framed.extend(check);
    assert_eq!(remainder(&framed), 0xf0b8);
    for b in framed {
        if b == 125 || b == 126 {
            dst.extend([125, b ^ 32])
        } else {
            dst.push(b)
        }
    }
    dst.push(126)
}

pub(super) fn inputs() -> [Corpus; 5] {
    // Identical payload set on both platforms. Only data is read here.
    let blobs: &[&[u8]] = &[
        include_bytes!("sysv.bin"),
        include_bytes!("windows.bin"),
        include_bytes!("spans.ft01"),
        include_bytes!("detail/spans.ft01"),
    ];
    let mut r = Rand(0x63af71f54bc12);
    let make = |enrich: bool| {
        let mut data = vec![126];
        for _ in 0..1850 {
            for &b in blobs {
                if enrich {
                    let expanded = b.iter().flat_map(|&x| [125, x, 126]).collect::<Vec<_>>();
                    emit(&mut data, &expanded)
                } else {
                    emit(&mut data, b)
                }
            }
        }
        let lens = data.chunks(8191).map(|q| q.len() as u32).collect();
        Corpus {
            name: if enrich { "escaped" } else { "artifact" },
            data,
            lens,
        }
    };
    let samples = |r: &mut Rand, name: &'static str, skew: bool, tiny: bool| {
        let lens: Vec<u32> = if tiny {
            (0..100000).map(|_| (1 + r.next() % 16) as u32).collect()
        } else {
            vec![8191; 192]
        };
        let size = lens.iter().map(|&x| x as usize).sum::<usize>();
        let data = (0..size)
            .map(|_| {
                let v = r.next() as u8;
                if skew {
                    [126, 125, 125, 0][(v & 3) as usize]
                } else {
                    v
                }
            })
            .collect();
        Corpus { name, lens, data }
    };
    [
        make(false),
        make(true),
        samples(&mut r, "uniform2", false, false),
        samples(&mut r, "delimiters2", true, false),
        samples(&mut r, "tiny2", false, true),
    ]
}
