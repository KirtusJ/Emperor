//! Reuse the existing, checked ER01 leaf on a possibly shorter input.
//! This program is an experiment on known, valid documents.
//! The vector classifier is outside the proof. In strict mode each proposed
//! contraction is checked against the certificate bound to the actual policy.
#![deny(unsafe_op_in_unsafe_fn)]
pub mod linked;
mod masks;
use linked::Entry;
use masks::{Wide, SPECIAL};
use splendida::fold::{parity::Rule, runs::Contraction};
use std::{hint::black_box as keep, time::Instant};

type Answer = (u8, u32);
const CAP: usize = 16 * 1024;

struct Reader {
    leaf: Entry,
    law: Contraction<'static>,
}
impl Reader {
    fn new() -> Option<Self> {
        let leaf = Entry::native()?;
        let law = Contraction::derive(leaf.proof().table(), &SPECIAL).ok()?;
        Some(Self { leaf, law })
    }
    fn direct(&self, seed: u8, data: &[u8]) -> Option<Answer> {
        let pair = self.leaf.resume(data, seed)?;
        (pair.1 as usize <= data.len()).then_some(pair)
    }
    fn shorter<const CHECK: bool>(
        &self,
        wide: Option<Wide>,
        mut seed: u8,
        input: &[u8],
        buffer: &mut [u8; CAP],
    ) -> Option<Answer> {
        u32::try_from(input.len()).ok()?;
        let mut total = 0u32;
        for chunk in input.chunks(CAP) {
            let (blocks, tail) = chunk.as_chunks::<64>();
            let mut n = 0;
            for block in blocks {
                let start = n;
                let mut mask = match wide {
                    Some(w) => w.marks(block),
                    None => masks::basic(block),
                }
                .retain();
                if mask.count_ones() > 32 {
                    buffer[n..n + 64].copy_from_slice(block);
                    n += 64;
                } else {
                    while mask != 0 {
                        buffer[n] = block[mask.trailing_zeros() as usize];
                        n += 1;
                        mask &= mask - 1;
                    }
                }
                if CHECK && !self.law.check(block, &buffer[start..n]) {
                    return None;
                }
            }
            // Never speculate about padding or run a synthetic final byte.
            buffer[n..n + tail.len()].copy_from_slice(tail);
            let (next, emitted) = self.direct(seed, &buffer[..n + tail.len()])?;
            seed = next;
            total = total.checked_add(emitted)?;
        }
        Some((seed, total))
    }
}

fn timed(r: &Reader, wide: Option<Wide>, label: &str, data: &[u8]) {
    let n = data.len();
    assert!(n > 0 && n <= 4 * 1024 * 1024);
    let [q, c, b] = SPECIAL.map(|x| data.iter().filter(|&&v| v == x).count());
    let kept: usize = data
        .as_chunks::<64>()
        .0
        .iter()
        .map(|block| match masks::basic(block).retain().count_ones() {
            k if k <= 32 => k as usize,
            _ => 64,
        })
        .sum::<usize>()
        + n % 64;
    let mut tmp = [0u8; CAP];
    let correct = masks::scalar(0, data);
    assert_eq!(correct.0, 0);
    // Independent portable path. Binding and this comparison are untimed.
    let rule = Rule::bind(r.leaf.proof().table(), SPECIAL[0], SPECIAL[1], SPECIAL[2]).unwrap();
    let (state, total) = rule.run(0, data).unwrap();
    assert_eq!((state, total), (correct.0, correct.1 as usize));
    let methods = if wide.is_some() { 5 } else { 4 };
    let iters = usize::max(1, 262144 / n);
    for rep in 0..=methods * 2 {
        for pos in 0..methods {
            let path = (pos + rep) % methods;
            let mut last = (0, 0);
            let start = Instant::now();
            for _ in 0..iters {
                let input = keep(data);
                last = keep(match path {
                    0 => masks::scalar(0, input),
                    1 => r.direct(0, input).unwrap(),
                    2 => r.shorter::<false>(wide, 0, input, keep(&mut tmp)).unwrap(),
                    3 => r.shorter::<true>(wide, 0, input, keep(&mut tmp)).unwrap(),
                    _ => masks::hybrid(wide.unwrap(), 0, input),
                });
            }
            let ns = start.elapsed().as_nanos();
            assert_eq!(last, correct);
            if rep > 0 {
                let variant = ["scalar", "direct", "short", "checked", "hybrid"][path];
                let cpu = if wide.is_some() { "avx2" } else { "scalar" };
                println!(
                    "{label},{n},{q},{c},{b},{kept},{rep},{pos},{variant},{iters},{ns},{},{cpu}",
                    last.1
                );
            }
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    assert_eq!(
        args.len(),
        3,
        "supply the catalog, Canada and releases files"
    );
    let r = Reader::new().unwrap();
    let wide = Wide::detect();
    println!("case,size,quotes,colons,backslashes,retained,round,order,path,calls,ns,count,cpu");
    for (path, label) in args.iter().zip(["catalog", "canada", "releases"]) {
        assert!(std::fs::metadata(path).unwrap().len() <= 4 * 1024 * 1024);
        timed(&r, wide, label, &std::fs::read(path).unwrap());
    }
    // Fixed byte budget. All data here is generated JSON, independently
    // parseable. The same member can occur more than once.
    for (s, pattern) in [
        ("plain", format!("{{\"k\":\"{}\"}}", "x".repeat(245))),
        ("dense", "{\"\":0}".to_string()),
        ("slash", format!("{{\"k\":\"{}x\"}}", "\\\\".repeat(122))),
    ] {
        for size in [256usize, 16384, 1048576] {
            let mut data = String::from("[");
            while data.len() + pattern.len() + usize::from(data.len() > 1) < size {
                if data.len() > 1 {
                    data.push(',')
                }
                data.push_str(&pattern)
            }
            data.push(']');
            // Keep exactly the requested length. Do not time invalid prefixes.
            let mut bytes = data.into_bytes();
            bytes.resize(size, b' ');
            timed(&r, wide, s, &bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn compare_case(r: &Reader, data: &[u8], scratch: &mut [u8; CAP]) {
        let wide = Wide::detect();
        let rule = Rule::bind(r.leaf.proof().table(), SPECIAL[0], SPECIAL[1], SPECIAL[2]).unwrap();
        for start in 0..=2 {
            let expect = masks::scalar(start, data);
            assert_eq!(rule.run(start, data), Ok((expect.0, expect.1 as usize)));
            if let Some(w) = wide {
                assert_eq!(masks::hybrid(w, start, data), expect);
            }
            assert_eq!(r.leaf.resume(data, start), Some(expect));
            assert_eq!(r.shorter::<true>(None, start, data, scratch), Some(expect));
            assert_eq!(r.shorter::<true>(wide, start, data, scratch), Some(expect));
            assert_eq!(r.shorter::<false>(wide, start, data, scratch), Some(expect));
        }
    }
    #[test]
    fn lexical_equivalence() {
        let r = Reader::new().unwrap();
        let mut scratch = [0; CAP];
        let mut g = 3456u32;
        for n in [
            0usize,
            1,
            2,
            31,
            32,
            33,
            63,
            64,
            65,
            127,
            128,
            129,
            CAP - 1,
            CAP,
            CAP + 1,
            CAP * 2 + 7,
        ] {
            for ch in [0, 34, 58, 92, 255] {
                compare_case(&r, &vec![ch; n], &mut scratch)
            }
            for d in 0..=4 {
                let data: Vec<_> = (0..n)
                    .map(|_| {
                        g = g.wrapping_mul(1664525).wrapping_add(1013904223);
                        if g >> 29 < d {
                            SPECIAL[(g as usize) % 3]
                        } else {
                            (g >> 19) as u8
                        }
                    })
                    .collect();
                compare_case(&r, &data, &mut scratch);
            }
        }
        // Every length-six word over the transition classes, straddling a cut.
        for i in 0..4096 {
            let mut chunk = [b'x'; 128];
            for j in 0..6 {
                chunk[61 + j] = [b'x', 34, 58, 92][(i >> (2 * j)) & 3]
            }
            compare_case(&r, &chunk, &mut scratch);
        }
        // Every possible placement of one and two signed movemask lanes.
        for i in 0..64 {
            for j in i..64 {
                let mut data = [b'a'; 64];
                data[i] = 92;
                data[j] = 34;
                compare_case(&r, &data, &mut scratch);
            }
        }
    }
}
