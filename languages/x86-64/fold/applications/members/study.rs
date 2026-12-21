//! Resident corpus, one freshly checked binding and one stream per traversal.
#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
)))]
compile_error!("the binding requires x86-64 Linux or Windows");
mod linked;
use linked::Entry;
use splendida::fold::stream::Stream;
use std::{hint::black_box, time::Instant};

const CHUNK: usize = 4096;
const LARGE: usize = 256 << 20;
const SMALL: &[usize] = &[64, 1024, 4096, 16384, 65536, 1048576];
const ROUNDS: usize = 20;

type Seen = (u64, u64, u8);
fn corpus() -> Vec<u8> {
    let mut args = std::env::args_os().skip(1);
    let parts: [Vec<u8>; 3] = std::array::from_fn(|_| {
        let path = args
            .next()
            .expect("expected catalog, Canada and releases paths");
        let data = std::fs::read(path).expect("read input");
        assert!(!data.is_empty() && data.len() <= 4 * 1024 * 1024);
        data
    });
    assert!(args.next().is_none());
    let mut buf = Vec::with_capacity(LARGE);
    buf.push(b'[');
    for data in parts.iter().cycle() {
        if buf.len() + data.len() + 2 > LARGE {
            break;
        }
        if buf.len() > 1 {
            buf.push(b',');
        }
        buf.extend(data);
    }
    buf.push(b']');
    buf.resize(LARGE, b' ');
    buf
}

// Independent untimed lexical reference. Preserve every checkpoint.
fn reference(data: &[u8]) -> Vec<Seen> {
    let mut pos = 0u64;
    let mut total = 0u64;
    let mut quoted = false;
    let mut odd = false;
    let mut out = Vec::with_capacity(data.len().div_ceil(CHUNK));
    for block in data.chunks(CHUNK) {
        for &b in block {
            if b == b'\\' && quoted {
                odd = !odd;
                continue;
            }
            if b == b'"' && !odd {
                quoted = !quoted;
            }
            if !quoted && b == b':' {
                total += 1;
            }
            odd = false;
        }
        pos += block.len() as u64;
        out.push((pos, total, u8::from(quoted) + u8::from(odd)));
    }
    out
}
fn trial(data: &[u8], out: &mut [Seen], indexed: bool) {
    let entry = Entry::native().expect("refused native binding");
    let p = entry.proof();
    let mut stream = Stream::new(p).expect("stream");
    macro_rules! run {
        ($s:ident) => {
            for (dst, chunk) in out.iter_mut().zip(data.chunks(CHUNK)) {
                $s.check(p, $s.offset(), chunk, |q| entry.report(q))
                    .expect("replay");
                *dst = ($s.offset(), $s.events(), $s.state());
            }
        };
    }
    if indexed {
        let mut view = stream.indexed().expect("index");
        run!(view);
    } else {
        run!(stream);
    }
}
fn main() {
    let data = corpus();
    let mut records = vec![];
    for &n in std::iter::once(&LARGE).chain(SMALL) {
        let input = &data[..n];
        let expected = reference(input);
        let mut got = vec![(0, 0, 0); expected.len()];
        let &(_, members, phase) = expected.last().unwrap();
        if n == LARGE {
            assert_eq!(phase, 0);
        }
        for round in 0..=ROUNDS {
            for order in 0..2 {
                let indexed = (round + order) % 2 == 0;
                got.fill((u64::MAX, 0, 255));
                let start = Instant::now();
                trial(black_box(input), black_box(&mut got), black_box(indexed));
                let ns = start.elapsed().as_nanos();
                assert_eq!(got, expected);
                if round > 0 {
                    records.push((
                        n,
                        round,
                        order,
                        if indexed { "indexed" } else { "regular" },
                        ns,
                        expected.len(),
                        members,
                        phase,
                    ));
                }
            }
        }
    }
    println!("bytes,round,order,mode,ns,checkpoints,members,phase");
    for (n, round, i, mode, ns, k, members, phase) in records {
        println!("{n},{round},{i},{mode},{ns},{k},{members},{phase}");
    }
}
