extern crate std;
use super::*;
use splendida::events::Audit;

const NUL: &[u8] = b"FT01\0\0\0\x01\xff\0\0";

#[test]
fn exact_offsets_and_work() {
    // Eight selectable seeds. Input bit 3 says emit iff the low three
    // bits match the carry, then advance by one plus the incoming byte.
    let mut policy = [0u8; 6149];
    policy[..5].copy_from_slice(b"FT01\x07");
    for s in 0..8u8 {
        for x in 0..=255u8 {
            let i = 5 + 3 * (s as usize * 256 + x as usize);
            policy[i..i + 3].copy_from_slice(&[
                x,
                (s + 1 + (x & 7)) & 7,
                u8::from((x & 15) == s + 8),
            ]);
        }
    }
    let mut inputs = [0u8; 257];
    let mut cases = 0u64;
    let mut hits = 0;
    let mut depth = 0;
    for m in MODES {
        let rows = material(m, &policy);
        for a in ABIS {
            let b = Binding::check(m, a, &policy, &rows.0[..m.bytes()]).unwrap();
            // Reach every state through a genuine read.
            for s in 0..8u8 {
                let mut c = b.start();
                let before = c.push(&[(s + 7) & 7]).unwrap();
                assert_eq!(s, before.state);
                let mut carry = s;
                let mut idx = [0usize; 257];
                let mut count = 0;
                for (i, x) in inputs.iter_mut().enumerate() {
                    *x = if i == 256 || i % 5 == 0 || i % 7 == 2 {
                        carry + 8
                    } else {
                        (i as u8) & 7
                    };
                    if (*x & 15) == carry + 8 {
                        idx[count] = i;
                        count += 1;
                    }
                    carry = (carry + 1 + (*x & 7)) & 7;
                }
                for n in 0..=inputs.len() {
                    for k in (0..=count as u64).chain([u64::MAX, n as u64, u32::MAX as u64]) {
                        let expected = if k < count as u64 && idx[k as usize] < n {
                            Some(idx[k as usize])
                        } else {
                            None
                        };
                        let mut calls = 0;
                        let mut total = 0;
                        let actual = locate(s, &inputs[..n], k, |seed, block| {
                            assert!(!block.is_empty());
                            calls += 1;
                            total += block.len();
                            b.call(seed, block)
                        });
                        assert_eq!(actual, Ok(expected));
                        assert_eq!(c.select(&inputs[..n], k), Ok(expected));
                        assert_eq!(before, c.report());
                        assert!(total <= n);
                        assert!(
                            calls
                                <= if n == 0 {
                                    0
                                } else {
                                    1 + usize::BITS - (n - 1).leading_zeros()
                                }
                        );
                        depth = depth.max(calls);
                        if expected.is_some() {
                            hits += 1;
                        }
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(depth, 10);
    assert!(hits > 200_000);
    std::println!("{cases} offset and probe checks including {hits} hits and depth {depth}");
}

#[test]
fn streams_switch_and_compare() {
    let cases: &[(&[u8], &[u8], &[u64])] = &[
        (POLICIES[0], b"/* */**/*x*/", &[4, 11]),
        (POLICIES[1], b"From X\n>From a\nFrom ", &[4, 19]),
        (
            POLICIES[2],
            b"\xc2A\xe1\x80\xe0\x80\xf0\x9f\x90\xa7",
            &[0, 1, 2, 4, 5, 6],
        ),
        (
            include_bytes!("../whitespace/events.ft01"),
            b" \t \tX \n \t\n",
            &[1, 3, 6, 8, 9],
        ),
        (
            include_bytes!("../whitespace/diagnostics.ft01"),
            b" \t \tX \n \t\n",
            &[4, 6, 9],
        ),
        (NUL, b"\0\0bad\xff\n\0x", &[0, 1, 7]),
    ];
    let mut checked = 0usize;
    let bad = material(Layout::P32, b"FT01\0\xff\0\0");
    let other =
        Binding::check(Layout::P32, Abi::Windows, b"FT01\0\xff\0\0", &bad.0[..1024]).unwrap();
    for &(p, xs, idx) in cases {
        let t = Table::parse(p).unwrap();
        let m32 = material(Layout::P32, p);
        let m64 = material(Layout::P64, p);
        let pool = [
            Binding::check(Layout::P32, Abi::SystemV, p, &m32.0[..1024]).unwrap(),
            Binding::check(Layout::P32, Abi::Windows, p, &m32.0[..1024]).unwrap(),
            Binding::check(Layout::P64, Abi::SystemV, p, &m64.0).unwrap(),
            Binding::check(Layout::P64, Abi::Windows, p, &m64.0).unwrap(),
        ];
        for i in 0..=xs.len() {
            for j in i..=xs.len() {
                for k in (0..=idx.len() as u64).chain([u64::MAX]) {
                    for start in 0..4 {
                        let mut a = Audit::start(&t, k);
                        let mut q = pool[start].query(k);
                        for (h, (lo, end)) in
                            [(0, i), (i, j), (j, xs.len())].into_iter().enumerate()
                        {
                            q.switch(pool[(start + h) % 4]).unwrap();
                            assert_eq!(q.switch(other), Err(Failure::DifferentPolicy));
                            assert_eq!(q.report(), a.accepted());
                            let answer = q.push(&xs[lo..end]).unwrap();
                            let expected = idx
                                .iter()
                                .copied()
                                .filter(|&x| x < end as u64)
                                .nth(k as usize);
                            assert_eq!(answer.offset, expected, "{i} {j} {k} {xs:?}");
                            a.verify(&xs[lo..end], answer).unwrap();
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    std::println!("{checked} checked chunk boundaries");
}

#[test]
fn probe_refusal() {
    let raw = material(Layout::P32, NUL);
    let b = Binding::check(Layout::P32, Abi::SystemV, NUL, &raw.0[..1024]).unwrap();
    for fail in 1..=4 {
        let mut calls = 0;
        let z = locate(0, &[0; 8], 7, |s, x| {
            calls += 1;
            if calls == fail {
                Err(Failure::Report)
            } else {
                b.call(s, x)
            }
        });
        assert_eq!(z, Err(Failure::Report));
        assert_eq!(calls, fail);
    }
}
