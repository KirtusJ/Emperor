//! Descriptive cost comparison for the fixed receiver in MEASURE.md.
#![forbid(unsafe_code)]
mod receiver;

use receiver::{Input, Layout, Reviewed, SIZE};
use std::hint::black_box;
use std::time::Instant;

const ARTIFACT: [u8; 12] = [
    0x31, 0xc0, 0x81, 0xff, 0xe0, 0x0f, 0, 0, 0x0f, 0x96, 0xc0, 0xc3,
];
const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];
const ARMS: [&str; 3] = ["plain", "once", "repeat"];

struct Batch<'a> {
    layout: Layout,
    reviewed: Reviewed<'a>,
    src: Vec<[u8; SIZE]>,
    dst: Vec<[u8; SIZE]>,
    visits: usize,
}

#[inline(never)]
fn registration(layout: Layout, visits: usize) -> u128 {
    let start = Instant::now();
    for _ in 0..visits {
        let inspected = black_box(layout)
            .inspect(Some(black_box(&ARTIFACT)))
            .unwrap();
        black_box(inspected.proof().source());
        black_box(inspected);
    }
    start.elapsed().as_nanos()
}

#[inline(never)]
fn visit<const KIND: usize>(b: &mut Batch<'_>, n: usize, declared: u64) -> u128 {
    let mask = b.src.len() - 1;
    let mut accepted = 0;
    let mut i = 0;
    let start = Instant::now();
    for _ in 0..b.visits {
        let layout = black_box(b.layout);
        let input = black_box(Input {
            data: &b.src[i][..n],
            declared,
            complete: true,
        });
        let dest = black_box(&mut b.dst[i][..]);
        let outcome = match KIND {
            0 => layout.store(dest, input),
            1 => black_box(&b.reviewed).store(layout, dest, input),
            2 => layout
                .inspect(Some(black_box(&ARTIFACT)))
                .unwrap()
                .store(layout, dest, input),
            _ => unreachable!(),
        };
        accepted += usize::from(black_box(outcome).is_ok());
        black_box(dest);
        i = (i + 1291) & mask;
    }
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(
        accepted,
        if n <= 4064 && n as u64 == declared {
            b.visits
        } else {
            0
        }
    );
    elapsed
}

fn main() {
    let layout = Layout::new(32).unwrap();
    let calls = 131072usize;
    let _ = registration(layout, calls);
    println!("slots\tlength\tdeclared\tround\tposition\tarm\tvisits\tns");
    for round in 0..12 {
        let elapsed = registration(layout, calls);
        println!("0\t0\t0\t{round}\t0\tregister\t{calls}\t{elapsed}");
    }
    for slots in [1usize, 4096] {
        let mut b = Batch {
            layout,
            reviewed: layout.inspect(Some(&ARTIFACT)).unwrap(),
            src: vec![[0; SIZE]; slots],
            dst: vec![[0x57; SIZE]; slots],
            visits: if slots == 1 { calls } else { 32768 },
        };
        for (i, slot) in b.src.iter_mut().enumerate() {
            for (j, v) in slot.iter_mut().enumerate() {
                *v = (i + j * 73) as u8;
            }
        }
        for (n, declared) in [(0, 0), (32, 32), (4064, 4064), (4065, 4065), (12, 4064)] {
            for round in 0..=12 {
                for (position, &arm) in ORDERS[round % 6].iter().enumerate() {
                    let elapsed = match arm {
                        0 => visit::<0>(&mut b, n, declared),
                        1 => visit::<1>(&mut b, n, declared),
                        2 => visit::<2>(&mut b, n, declared),
                        _ => unreachable!(),
                    };
                    if round != 0 {
                        println!(
                            "{slots}\t{n}\t{declared}\t{}\t{position}\t{}\t{}\t{elapsed}",
                            round - 1,
                            ARMS[arm],
                            b.visits
                        );
                    }
                }
            }
        }
    }
}
