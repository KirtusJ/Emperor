use super::*;
use splendida::fold::{self, stream::Failure, Profile, Table};
const TABLE: &[u8] = include_bytes!("spans.ft01");
pub(super) const FLAG: u8 = 126;
pub(super) const ESC: u8 = 125;

// A batch oracle. Delimit first, then consume escapes in each interior
// segment. Discard exactly the incomplete part after the last flag.
pub(super) fn batch(raw: &[u8]) -> usize {
    let mut spans = raw.split(|&x| x == FLAG);
    spans.next();
    spans.next_back();
    spans
        .filter(|part| {
            let mut bytes = part.iter().copied();
            let mut n = 0;
            while let Some(b) = bytes.next() {
                if b == ESC && bytes.next().is_none() {
                    return false;
                }
                n += 1;
            }
            n >= 4
        })
        .count()
}
pub(super) fn entries() -> [Entry; 2] {
    [Abi::Windows, Abi::SystemV].map(|a| Entry::check(a).unwrap())
}

#[test]
fn every_transition_and_seed() {
    let t = Table::parse(TABLE).unwrap();
    assert_eq!(t.states(), 10);
    for e in entries() {
        for state in 0..10 {
            assert_eq!(e.resume(&[], state), Some((state, 0)));
            for byte in 0..=255 {
                let x = t.step(state, byte).unwrap();
                assert_eq!(e.resume(&[byte], state), Some((x.next, x.event as u32)))
            }
        }
        for bad in 10..=255 {
            assert_eq!(e.resume(&[0], bad), None)
        }
    }
}

#[test]
fn exhaustive_chunks() {
    let mut words = 0usize;
    let mut splits = 0usize;
    let pair = entries();
    let mut buf = [0; 11];
    for n in 0..=buf.len() {
        let word = &mut buf[..n];
        for mut rank in 0..3usize.pow(n as u32) {
            for b in word.iter_mut() {
                *b = [FLAG, ESC, 0][rank % 3];
                rank /= 3;
            }
            let want = batch(word) as u32;
            let whole = pair[0].resume(word, 0).unwrap();
            assert_eq!(whole.1, want);
            for i in 0..=n {
                let (a, b) = word.split_at(i);
                let (q, j) = pair[i % 2].resume(a, 0).unwrap();
                let (z, k) = pair[1 - i % 2].resume(b, q).unwrap();
                assert_eq!(whole, (z, j + k));
                splits += 1;
            }
            words += 1;
        }
    }
    assert_eq!(words, 265720);
    println!("{words} words and {splits} two-part continuations");
}

#[test]
fn streams_and_failures() {
    let pair = entries();
    let mut stream = Stream::new(pair[0].proof()).unwrap();
    let mut x = 23u32;
    let mut data = Vec::new();
    for _ in 0..256 {
        for b in 0..=255 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            data.push(b);
            data.extend_from_slice(&[FLAG, b, (x >> 24) as u8, ESC, b, 0, 1]);
        }
    }
    for (i, chunk) in data.chunks(127).enumerate() {
        let e = &pair[i % 2];
        if i % 101 == 0 {
            let saved = (stream.offset(), stream.events(), stream.state());
            let wrong = &pair[1 - i % 2];
            assert_eq!(
                stream.check(e.proof(), stream.offset(), chunk, |r| wrong.report(r)),
                Err(Failure::Unavailable)
            );
            assert_eq!(
                stream.check(e.proof(), stream.offset(), chunk, |r| e
                    .report(r)
                    .map(|w| w ^ (1 << 60))),
                Err(Failure::ReservedBits)
            );
            assert_eq!(saved, (stream.offset(), stream.events(), stream.state()));
        }
        stream
            .check(e.proof(), stream.offset(), chunk, |r| e.report(r))
            .unwrap();
    }
    let expected = batch(&data);
    assert_eq!(stream.events(), expected as u64);
    let mut text = Vec::new();
    count(&data[..], &mut text).unwrap();
    assert_eq!(text, format!("{expected}\n").as_bytes());
}
#[test]
fn classifying_the_next_byte_requires_the_right_state() {
    // Inert data only. A preamble that loses synchronization starts
    // contributing events later even when every one-step bit agrees.
    for (image, abi, a, witness) in [
        (
            &include_bytes!("sysv.bin")[..],
            Abi::SystemV,
            emperor_fold::Abi::SystemV,
            include_bytes!("sysv.sf01"),
        ),
        (
            &include_bytes!("windows.bin")[..],
            Abi::Windows,
            emperor_fold::Abi::Windows,
            include_bytes!("windows.sf01"),
        ),
    ] {
        let mut bad = image.to_vec();
        let i = bad.windows(4).position(|x| x == [32, 67, 85, 1]).unwrap();
        bad[i] ^= 1;
        let decoded = emperor_fold::register::check(a, &bad).unwrap();
        let table = Table::parse(TABLE).unwrap();
        for state in 0..10 {
            for x in 0..=255 {
                let q = witness[6 + state];
                assert_eq!(
                    decoded.step(q, x).1,
                    table.step(state as u8, x).unwrap().event
                );
            }
        }
        assert!(matches!(
            fold::check_profile(Profile::Er01, abi, &bad, TABLE, witness),
            Err(fold::Error::Step { .. })
        ));
        let mut q = 0;
        let mut tally = 0;
        for &x in b"12345~" {
            let (next, bit) = decoded.step(q, x);
            tally += bit as usize;
            q = next;
        }
        assert_eq!(batch(b"12345~"), 0);
        assert_eq!(tally, 1);
    }
}
