//! Independent receiver oracle and adversarial inputs. No native dispatch.
#![forbid(unsafe_code)]

mod receiver;
use receiver::{Input, Layout, Reject, ReviewError, SIZE};

const LIMIT: u32 = 4064;
const AT_MOST: [u8; 12] = [
    0x31, 0xc0, 0x81, 0xff, 0xe0, 0x0f, 0, 0, 0x0f, 0x96, 0xc0, 0xc3,
];

fn source(inclusive: bool, k: u32) -> [u8; 12] {
    let mut bytes = AT_MOST;
    bytes[4..8].copy_from_slice(&k.to_le_bytes());
    bytes[9] = if inclusive { 0x96 } else { 0x92 };
    bytes
}

fn numerical(layout: Layout) {
    // The two boundary values are decisive *only* for an initial segment.
    // This test does not rely on the checker's exclusive cutoff arithmetic.
    for (inclusive, k, edge, first) in [
        (true, 4064, None, None),
        (false, 4065, None, None),
        (true, 4063, Some(4064), Some(4064)),
        (false, 4064, Some(4064), Some(4064)),
        (true, 4065, Some(4065), Some(4065)),
        (true, 4096, Some(4065), Some(4065)),
        (true, 32, Some(4064), Some(33)),
        (true, 1016, Some(4064), Some(1017)),
        (true, u32::MAX, Some(4065), Some(4065)),
    ] {
        let proposal = |x: u32| if inclusive { x <= k } else { x < k };
        let differs = |&x: &u32| proposal(x) != (x <= LIMIT);
        assert_eq!([4064, 4065].into_iter().find(differs), edge);
        assert_eq!((0..=4065).find(differs), first);
        let bytes = source(inclusive, k);
        match layout.inspect(Some(&bytes)) {
            Ok(review) => {
                assert!(edge.is_none() && first.is_none());
                assert_eq!(review.proof().limit(), LIMIT);
                assert_eq!(review.proof().source(), bytes);
                assert!(std::ptr::eq(review.proof().source(), &bytes[..]));
                for x in [
                    0,
                    1,
                    31,
                    32,
                    33,
                    4062,
                    4063,
                    4064,
                    4065,
                    4095,
                    4096,
                    4097,
                    65535,
                    65536,
                    0x7fffffff,
                    0x80000000,
                    u32::MAX,
                ] {
                    assert_eq!(proposal(x), x <= LIMIT);
                }
            }
            Err(ReviewError::Mismatch {
                x,
                actual,
                expected,
            }) => {
                assert_eq!(Some(x), first);
                assert_eq!((actual, expected), (proposal(x), x <= LIMIT));
                assert_ne!(actual, expected);
            }
            other => panic!("unexpected review: {other:?}"),
        }
    }
    assert_eq!(layout.inspect(None).unwrap_err(), ReviewError::Missing);
    for bad in [&AT_MOST[..11], &AT_MOST[..0], &[0xc3][..]] {
        assert_eq!(layout.inspect(Some(bad)).unwrap_err(), ReviewError::Outside);
    }
    let hole = |x| x <= LIMIT && x != 4;
    assert!(hole(4064) && !hole(4065) && !hole(4));
    println!("9 predicate proposals, 2 matches, 7 concrete first differences, 4 evidence errors");
}

fn pattern(i: usize) -> u8 {
    (i * 73 + i / 256 + 11) as u8
}

// Count actual slots independently and assign each available slot in order.
// Derive no indices by adding a possibly untrusted length to an offset.
fn oracle(before: &[u8], header: usize, input: Input<'_>) -> (bool, Vec<u8>) {
    let mut expected = before.to_vec();
    let count = expected.iter().skip(header).count();
    if before.len() != 4096
        || !input.complete
        || input.data.len() as u128 != u128::from(input.declared)
        || input.data.len() > count
    {
        return (false, expected);
    }
    for (slot, &value) in expected.iter_mut().skip(header).zip(input.data) {
        *slot = value;
    }
    (true, expected)
}

fn main() {
    let layout = Layout::new(32).unwrap();
    assert_eq!(layout.limit(), LIMIT);
    assert_eq!(Layout::new(4097), None);
    assert_eq!(Layout::new(usize::MAX), None);
    assert_eq!(Layout::new(4096).unwrap().limit(), 0);
    numerical(layout);
    let verified = layout.inspect(Some(&AT_MOST)).unwrap();
    println!(
        "representation bytes: Layout {}, Reviewed {}, Proof {}, source {}",
        std::mem::size_of_val(&layout),
        std::mem::size_of_val(&verified),
        std::mem::size_of_val(verified.proof()),
        verified.proof().source().len()
    );
    let before: Vec<u8> = (0..SIZE + 1).map(pattern).collect();
    // Every byte in the normal payload differs from the old slot.
    let data: Vec<u8> = (0..65536).map(|i| !pattern(i + 32)).collect();
    let mut copies = 0;
    let mut oracle_case = |dest_len, n, declared, complete| {
        let prior = &before[..dest_len];
        let input = Input {
            data: &data[..n],
            declared,
            complete,
        };
        let (ok, expected) = oracle(prior, 32, input);
        let (mut left, mut right) = (prior.to_vec(), prior.to_vec());
        let result = layout.store(&mut left, input);
        let reviewed = verified.store(layout, &mut right, input);
        assert_eq!(result, reviewed);
        assert_eq!(result.is_ok(), ok);
        assert_eq!(left, expected);
        assert_eq!(right, expected);
        copies += 1;
    };
    for n in 0..=4097 {
        oracle_case(4096, n, n as u64, true);
        oracle_case(4096, n, n as u64, false);
        oracle_case(4096, n, (n + 1) as u64, true);
        if n > 0 {
            oracle_case(4096, n, (n - 1) as u64, true);
        }
    }
    for dest in [0, 31, 32, 4032, 4095, 4097] {
        oracle_case(dest, 0, 0, true);
        oracle_case(dest, 4064, 4064, true);
    }
    println!("{copies} paired full-record comparisons");

    for (actual, declared, header, extent, reason) in [
        (4065, 4064, 32, 4096, Reject::Length),
        (4096, 4064, 32, 4096, Reject::Length),
        (4096, 1024, 32, 4096, Reject::Length),
        (65536, 0, 32, 4096, Reject::Length),
        (12, 4064, 32, 4096, Reject::Length),
        (4065, 4064, 32, 4096, Reject::Length),
        (4064, 4064, 64, 4096, Reject::LayoutChanged),
        (4064, 4064, 32, 4032, Reject::Destination),
    ] {
        assert!(declared <= u64::from(verified.proof().limit()));
        let input = Input {
            data: &data[..actual],
            declared,
            complete: true,
        };
        let mut dest = before[..extent].to_vec();
        let current = Layout::new(header).unwrap();
        assert_eq!(verified.store(current, &mut dest, input), Err(reason));
        assert_eq!(dest, &before[..extent]);
        assert!(current.store(&mut dest, input).is_err());
        assert_eq!(dest, &before[..extent]);
    }
    let mut dest = before[..SIZE].to_vec();
    for declared in [1u64 << 32, (1u64 << 32) + 20, u64::MAX] {
        let input = Input {
            data: &data[..20],
            declared,
            complete: true,
        };
        assert_eq!(verified.store(layout, &mut dest, input), Err(Reject::Width));
        assert_eq!(dest, &before[..SIZE]);
    }
    // A shorter record fits both layouts. Evidence still has to be refreshed.
    let moved = Layout::new(64).unwrap();
    let input = Input {
        data: &data[..13],
        declared: 13,
        complete: true,
    };
    assert_eq!(
        verified.store(moved, &mut dest, input),
        Err(Reject::LayoutChanged)
    );
    assert_eq!(dest, &before[..SIZE]);
    assert!(matches!(
        moved.inspect(Some(&AT_MOST)),
        Err(ReviewError::Mismatch { x: 4033, .. })
    ));
    let smaller = source(true, 4032);
    moved
        .inspect(Some(&smaller))
        .unwrap()
        .store(moved, &mut dest, input)
        .unwrap();
    assert_eq!(dest, oracle(&before[..SIZE], 64, input).1);

    // No receiver shown a completed 13-byte slice can tell from it whether
    // the framing layer discarded an unreported suffix.
    let longer = &data[..14];
    assert_eq!(&longer[..13], input.data);
    assert_eq!(verified.store(layout, &mut dest, input), Ok(()));
    println!("8 false caller stories rejected (7 distinct tuples), 3 width errors, layout change and framing limit confirmed");
}
