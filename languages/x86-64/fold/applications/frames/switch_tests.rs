use super::tests::{batch, entries, ESC, FLAG};
use super::*;
use crate::migration::{describe, policies};
use splendida::fold::{stream::Failure, Table};
use splendida::{
    fold::stream::Transfer,
    handoff::{self, Handoff},
};

#[test]
fn expanded_image_and_circuit() {
    let (f, g) = policies().unwrap();
    let spec = Table::parse(g.target()).unwrap();
    let old = entries();
    for (i, abi) in [Abi::Windows, Abi::SystemV].into_iter().enumerate() {
        let full = Entry::detail(abi).unwrap();
        assert!(f.bind(full.proof()).is_err());
        assert!(g.bind(old[i].proof()).is_err());
        let a = f.bind(old[i].proof()).unwrap();
        let b = g.bind(full.proof()).unwrap();
        for k in 0..=255 {
            match old[i].proof().decode(k) {
                None => assert_eq!(
                    handoff::from_native(&a, k, &g).unwrap_err(),
                    handoff::Error::UnknownSource
                ),
                Some(class) => match handoff::from_native(&a, k, &g).unwrap() {
                    Handoff::Ready(r) => {
                        assert!(class != 0 && class != 9);
                        assert!(r.encode(&a).is_err());
                        assert_eq!(b.unique_pair(r.encode(&b).unwrap()), a.unique_pair(k))
                    }
                    Handoff::Pending(p) => {
                        assert!(a.unique_pair(k).is_none());
                        let candidates = p.possible().collect::<Vec<_>>();
                        assert_eq!(
                            candidates,
                            match class {
                                0 => [0, 6],
                                9 => [10, 11],
                                _ => panic!(),
                            }
                        );
                    }
                },
            }
        }
        for class in 0..12 {
            assert_eq!(full.resume(&[], class), Some((class, 0)));
            let Handoff::Ready(r) =
                handoff::from_native(&b, full.proof().encode(class).unwrap(), &f).unwrap()
            else {
                panic!()
            };
            let encoded = r.encode(&a).unwrap();
            assert_eq!(Some(encoded), a.seed(class / 6, class % 6));
            for x in 0..=255 {
                let p = spec.step(class, x).unwrap();
                assert_eq!(full.resume(&[x], class), Some((p.next, p.event as u32)));
            }
        }
    }
}

// This oracle uses only the construction of the escape protocol. It does
// not read a certificate, decompress a transition table or use a bitset.
fn progress(mut old: u8, word: &[u8]) -> (u8, u64) {
    let mut count = 0;
    for &b in word {
        let (pending, n) = (old >= 6, old % 6);
        if b == FLAG {
            count += u64::from(!pending && n == 5);
            old = 1
        } else if b == ESC && !pending {
            old = 6 + n
        } else if n == 0 {
            old = 0
        } else {
            old = (n + 1).min(5)
        }
    }
    (old, count)
}

#[test]
fn across_every_short_cut() {
    let (compact, detailed) = policies().unwrap();
    let short = entries();
    let long = [Abi::SystemV, Abi::Windows].map(|abi| Entry::detail(abi).unwrap());
    let destinations = [
        detailed.bind(long[0].proof()).unwrap(),
        detailed.bind(long[1].proof()).unwrap(),
    ];
    let mut buf = [0; 9];
    let (mut immediate, mut delayed, mut unresolved) = (0, 0, 0);
    for n in 0..=buf.len() {
        let raw = &mut buf[..n];
        for mut rank in 0..3usize.pow(n as u32) {
            for byte in raw.iter_mut() {
                *byte = [0, ESC, FLAG][rank % 3];
                rank /= 3
            }
            let expected = progress(0, raw);
            assert_eq!(expected.1, batch(raw) as u64);
            for at in 0..=n {
                let i = at % 2;
                let (head, tail) = raw.split_at(at);
                let src = &short[i];
                let dst = &long[i];
                let mut q = Stream::new(src.proof()).unwrap();
                q.check(src.proof(), 0, head, |r| src.report(r)).unwrap();
                let mut z = q.transfer(&compact, &destinations[i]).unwrap();
                let actual = progress(0, head).0;
                let mut other = match actual {
                    0 | 6 => 6 - actual,
                    10 | 11 => 21 - actual,
                    _ => actual,
                };
                let mut p = actual;
                let mut k = 0;
                while k < tail.len() && other != p {
                    other = progress(other, &tail[k..k + 1]).0;
                    p = progress(p, &tail[k..k + 1]).0;
                    k += 1;
                }
                if let Transfer::Pending(wait) = z {
                    let (moved, rest) = wait.advance(at as u64, tail).unwrap();
                    assert_eq!(rest, &tail[k..]);
                    z = moved;
                }
                match z {
                    Transfer::Pending(wait) => {
                        assert_ne!(p, other);
                        assert_eq!(k, tail.len());
                        assert_eq!(wait.offset(), n as u64);
                        assert_eq!(wait.events(), expected.1);
                        assert!(wait.possible().eq([p.min(other), p.max(other)]));
                        unresolved += 1;
                    }
                    Transfer::Ready(y) => {
                        assert_eq!(p, other);
                        let mut d = y.open().unwrap();
                        assert_eq!((d.offset(), d.state()), ((at + k) as u64, p));
                        let offset = d.offset();
                        d.check(dst.proof(), offset, &tail[k..], |r| dst.report(r))
                            .unwrap();
                        assert_eq!(
                            (d.offset(), d.state(), d.events()),
                            (n as u64, expected.0, expected.1)
                        );
                        if k == 0 {
                            immediate += 1
                        } else {
                            delayed += 1
                        };
                    }
                }
            }
        }
    }
    assert_eq!((immediate, delayed, unresolved), (191_316, 86_200, 2_967));
    println!("handoffs {immediate} immediate, {delayed} delayed, {unresolved} unresolved at end");
}
#[test]
fn incompatible_and_deferred_calls() {
    let (compact, detailed) = policies().unwrap();
    let a = Entry::check(Abi::SystemV).unwrap();
    let b = Entry::detail(Abi::Windows).unwrap();
    let dst = detailed.bind(b.proof()).unwrap();
    let prefix = Stream::new(a.proof()).unwrap();
    assert_eq!(
        prefix.transfer(&detailed, &dst).unwrap_err(),
        Failure::DifferentTable
    );
    let Transfer::Pending(w) = prefix.transfer(&compact, &dst).unwrap() else {
        panic!()
    };
    assert_eq!(w.advance(1, b"~").unwrap_err(), Failure::Position);
    let (Transfer::Pending(q), []) = w.advance(0, &[ESC; 8191]).unwrap() else {
        panic!()
    };
    assert_eq!(q.possible().collect::<Vec<_>>(), [0, 6]);
    let (Transfer::Ready(r), rest) = q.advance(q.offset(), b"}}~1234~").unwrap() else {
        panic!()
    };
    let mut s = r.open().unwrap();
    assert_eq!(rest, b"1234~");
    assert_eq!((s.offset(), s.events(), s.state()), (8194, 0, 1));
    assert_eq!(
        s.check(a.proof(), 8194, rest, |_| panic!()),
        Err(Failure::DifferentTable)
    );
    assert_eq!(
        s.check(b.proof(), 8194, rest, |_| Some(0)),
        Err(Failure::Disagreement)
    );
    assert_eq!((s.offset(), s.events(), s.state()), (8194, 0, 1));
    s.check(b.proof(), 8194, rest, |r| b.report(r)).unwrap();
    assert_eq!((s.offset(), s.events(), s.state()), (8199, 1, 1));
    let src = compact.bind(a.proof()).unwrap();
    let Transfer::Ready(back) = s.transfer(&detailed, &src).unwrap() else {
        panic!()
    };
    let restored = back.open().unwrap();
    assert_eq!(
        (restored.offset(), restored.events(), restored.state()),
        (8199, 1, 1)
    );
}

#[test]
fn desktop_status() {
    for abi in [Abi::SystemV, Abi::Windows] {
        let mut out = Vec::new();
        describe(&b"~123}"[..], &mut out, 5, abi).unwrap();
        assert_eq!(
            out,
            b"{\"status\":\"pending\",\"bytes\":5,\"count\":0,\"candidates\":[10,11]}\n"
        );
        out.clear();
        describe(&b"~123}}~"[..], &mut out, 5, abi).unwrap();
        assert_eq!(out,b"{\"status\":\"ready\",\"bytes\":7,\"count\":1,\"exact_at\":6,\"escape_bit\":false,\"length_capped\":0}\n");
        out.clear();
        assert_eq!(
            describe(&b"x"[..], &mut out, 3, abi).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert!(out.is_empty());
    }
}
