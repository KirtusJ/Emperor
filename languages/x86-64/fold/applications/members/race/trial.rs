//! One process, identical bytes, full (state,count) results, external references.
#![deny(unsafe_op_in_unsafe_fn)]
#[path = "../linked.rs"]
pub mod linked;
#[path = "../masks.rs"]
pub mod masks;
#[path = "../rechecked.rs"]
pub mod rechecked;
use masks::{Wide, SPECIAL};
use rechecked::{Reader, CAP};
use splendida::fold::parity::Rule;
use std::{hint::black_box, time::Instant};

unsafe extern "C" {
    fn race_c(data: *const u8, size: u32, seed: u8) -> u64;
    fn race_cpp(data: *const u8, size: u32, seed: u8) -> u64;
}

type Pair = (u8, u32);
const PATHS: [&str; 8] = [
    "direct", "old", "word", "portable", "rust", "hybrid", "c", "cpp",
];
const ORDER: [usize; 8] = [0, 1, 7, 2, 6, 3, 5, 4];
struct Run {
    r: Reader,
    wide: Wide,
    rule: Rule,
    buf: [u8; CAP],
}
impl Run {
    fn bind() -> Self {
        assert!(
            std::is_x86_feature_detected!("popcnt"),
            "POPCNT required for benchmark only"
        );
        let wide = Wide::detect().expect("benchmark requires AVX2");
        let [q, c, b] = SPECIAL;
        let rule = Rule::bind(include_bytes!("../members.ft01"), q, c, b).unwrap();
        Self {
            r: Reader::new().unwrap(),
            wide,
            rule,
            buf: [0; CAP],
        }
    }
    #[inline(never)]
    fn evaluate(&mut self, method: usize, s: u8, data: &[u8]) -> Pair {
        assert!(s < 3);
        let n = u32::try_from(data.len()).unwrap();
        let reply = match method {
            0 => self.r.direct(s, data).unwrap(),
            1 => self.r.run::<false>(s, data, &mut self.buf).unwrap(),
            2 => self.r.count(s, data, &mut self.buf).unwrap(),
            3 => {
                let (st, k) = self.rule.run(s, data).unwrap();
                (st, u32::try_from(k).unwrap())
            }
            4 => masks::scalar(s, data),
            5 => masks::hybrid(self.wide, s, data),
            6 | 7 => {
                // SAFETY: only the two linked read-only controls. Each reads
                // exactly within data[0..n], including for an unaligned tail.
                // Run::bind requires both AVX2 and POPCNT before construction.
                let raw = unsafe {
                    if method == 6 {
                        race_c(data.as_ptr(), n, s)
                    } else {
                        race_cpp(data.as_ptr(), n, s)
                    }
                };
                assert!(raw >> 32 < 3);
                ((raw >> 32) as u8, raw as u32)
            }
            _ => unreachable!(),
        };
        assert!(reply.0 < 3 && reply.1 <= n);
        reply
    }
    fn stress(&mut self, data: &[u8], cut: usize) -> u64 {
        let mut calls = 0;
        for s in 0..=2 {
            let want = masks::scalar(s, data);
            let left = masks::scalar(s, &data[..cut]);
            let right = masks::scalar(left.0, &data[cut..]);
            assert_eq!((right.0, left.1 + right.1), want);
            for m in 0..8 {
                let got = self.evaluate(m, s, data);
                let first = self.evaluate(m, s, &data[..cut]);
                let last = self.evaluate(m, first.0, &data[cut..]);
                assert_eq!(
                    (got, first, last),
                    (want, left, right),
                    "{} cut {cut} length {} initial {s}",
                    PATHS[m],
                    data.len()
                );
                calls += 3;
            }
        }
        calls
    }
    fn timed(&mut self, case: &str, data: &[u8], want: Pair) {
        assert!(!data.is_empty() && data.len() <= 4 * 1024 * 1024);
        let mut rows = Vec::with_capacity(128);
        let k = (524_288 / data.len()).max(1);
        for m in 0..8 {
            assert_eq!(self.evaluate(m, 0, data), want);
        }
        for round in 0..16 {
            for (pos, &index) in ORDER.iter().enumerate() {
                let m = (index + round) % 8;
                let start = Instant::now();
                for _ in 0..k {
                    let answer = black_box(self.evaluate(black_box(m), 0, black_box(data)));
                    assert_eq!(answer, want);
                }
                let ns = start.elapsed().as_nanos();
                rows.push((round, pos, m, ns));
            }
        }
        for (round, pos, m, ns) in rows {
            println!(
                "{case},{},{round},{pos},{},{k},{ns},{},{}",
                data.len(),
                PATHS[m],
                want.0,
                want.1
            );
        }
    }
}

fn seam(n: usize) -> Vec<u8> {
    assert!(n > 0);
    let mut v = Vec::with_capacity(64 * n + 5);
    for i in 0..n {
        if i == 0 {
            v.extend_from_slice(b"[{\"a\":{\"b\":\":\"},\"v\":\"");
        } else {
            v.extend_from_slice(b"\":\"},{\"a\":{\"b\":\":\"},\"v\":\"");
        }
        v.resize(v.len() + if i == 0 { 42 } else { 38 }, b'x');
        v.push(92);
        assert_eq!(v.len(), 64 * (i + 1));
    }
    v.extend_from_slice(b"\":\"}]");
    assert_eq!(v.iter().filter(|&&b| b == 58).count(), 5 * n);
    v
}

fn dense() -> Vec<u8> {
    let mut v = vec![b'['];
    for i in 0..32768 {
        if i != 0 {
            v.push(b',');
        }
        v.extend_from_slice(b"{\"\":0}");
    }
    v.push(b']');
    v
}

fn stress(r: &mut Run) {
    let mut calls = 0u64;
    let mut v = seam(1);
    assert_eq!(masks::scalar(0, &v), (0, 3));
    v[62] = 92;
    assert_eq!(masks::scalar(0, &v), (1, 4));
    for cut in 0..=v.len() {
        calls += r.stress(&v, cut);
    }
    // A permutation with identical histogram and initial count that
    // changes the continuation. Test actual state transfer at the seam.
    for (order, n) in [([34, 92, 34], 0), ([92, 34, 34], 1)] {
        let mut row = [b'a'; 65];
        row[61..64].copy_from_slice(&order);
        row[64] = 58;
        assert_eq!(masks::scalar(0, &row).1, n);
        calls += r.stress(&row, 64);
    }
    let mut buf = [0u8; 256];
    for len in 0..=129 {
        for align in 0..64 {
            for (i, b) in buf.iter_mut().enumerate() {
                *b = [34, 34, 92, 92, 92, 58, 128, 0, 255, 65][(len + align + i * 3) % 10];
            }
            calls += r.stress(&buf[align..align + len], align.min(len));
        }
    }
    let classes = [34, 58, 92, 0xff];
    for i in 0..65536usize {
        let mut block = [b'a'; 132];
        let at = if i & 1 == 1 { 60 } else { 124 };
        for j in 0..8 {
            block[at + j] = classes[i >> (2 * j) & 3];
        }
        calls += r.stress(&block, at + 4);
    }
    let mut random = 0x9c00_b211_629c_f03bu64;
    let mut data = [0u8; CAP * 2 + 66];
    for trial in 0..128 {
        for x in &mut data {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            *x = match trial % 4 {
                0 => random as u8,
                1 => classes[random as usize & 3],
                2 => {
                    if random & 511 == 0 {
                        58
                    } else {
                        92
                    }
                }
                _ => {
                    if random & 31 == 0 {
                        34
                    } else {
                        b'a'
                    }
                }
            };
        }
        calls += r.stress(&data[..CAP * 2 + 65 - trial % 66], CAP + trial % 33 - 16);
    }
    println!("all paths and states, direct and split checks, {calls} top-level calls");
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut r = Run::bind();
    if args.len() == 1 && args[0] == "--stress" {
        stress(&mut r);
        return;
    }
    assert_eq!(
        args.len(),
        3,
        "supply catalog, Canada and releases or --stress"
    );
    println!("case,size,round,order,path,calls,ns,state,count");
    for (path, (name, n)) in
        args.iter()
            .zip([("catalog", 25869), ("canada", 8), ("releases", 19124)])
    {
        assert!(std::fs::metadata(path).unwrap().len() <= 4 * 1024 * 1024);
        r.timed(name, &std::fs::read(path).unwrap(), (0, n));
    }
    r.timed("dense", &dense(), (0, 32768));
    r.timed("seam", &seam(4096), (0, 3 * 4096));
}
