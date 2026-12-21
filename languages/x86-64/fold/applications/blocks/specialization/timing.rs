use std::{hint::black_box, time::Instant};

pub fn data(n: usize, kind: &str) -> Vec<u8> {
    let mut buf = vec![b'x'; n];
    match kind {
        "sparse" => {
            for c in buf.chunks_mut(1024) {
                c[..4].copy_from_slice(b"/**/");
            }
        }
        "dense" => {
            for c in buf.chunks_exact_mut(4) {
                c.copy_from_slice(b"/**/");
            }
        }
        "mixed" => {
            let mut v = 0x0C0F_FEE1u32;
            for b in &mut buf {
                v = v.wrapping_mul(1664525).wrapping_add(1013904223);
                *b = b"/*xy"[(v >> 30) as usize];
            }
        }
        _ => unreachable!(),
    }
    buf
}

pub fn elapsed(calls: usize, expect: u64, mut scan: impl FnMut() -> u64) -> u128 {
    let mut result = 0;
    let start = Instant::now();
    for _ in 0..calls {
        result = black_box(scan());
    }
    let ns = start.elapsed().as_nanos();
    assert_eq!(result, expect);
    ns
}
