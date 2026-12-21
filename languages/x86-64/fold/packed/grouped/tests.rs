//! No file-provided code. Exercising the other widths requires this test binary.
use super::*;
use emperor_linked::{Aligned, Layout};
use splendida::packed::{derive, Layout as Mode};

const ABIS: [Abi; 2] = [Abi::SystemV, Abi::Windows];

fn cap() -> Option<Bmi2> {
    let c = Bmi2::detect();
    if c.is_none() {
        eprintln!("No BMI2 detected. Processor trials skipped.")
    }
    c
}

fn rows(policy: &[u8]) -> Aligned<2048> {
    Aligned(
        derive(Mode::P64, policy)
            .unwrap()
            .as_bytes()
            .try_into()
            .unwrap(),
    )
}

#[test]
fn downgrade_and_retarget_rejected_without_bmi2() {
    let policy = b"FT01\0\xff\0\0";
    let bytes = rows(policy);
    for a in ABIS {
        let prior = Binding::check(Layout::P64, a, policy, &bytes.0)
            .unwrap()
            .evidence();
        for k in 2..=8 {
            let block = Block::new(k).unwrap();
            let (_, linked) = images::linked(a, k).unwrap();
            let verify = |x: &[u8], ok: bool| {
                assert_eq!(grouped::check_fenced(a, block, x, &bytes.0).is_ok(), ok);
                assert_eq!(semantics::transfer_fenced(prior, k, x).is_ok(), ok);
                assert_eq!(
                    semantics::check_fenced(prior.abi(), k, policy, x, &bytes.0).is_ok(),
                    ok
                );
            };
            verify(linked, true);
            verify(grouped::encode(a, block).as_bytes(), false);
            let mut data = linked.to_vec();
            for i in 0..data.len() {
                for bit in 0..8 {
                    data[i] ^= 1 << bit;
                    verify(&data, false);
                    data[i] ^= 1 << bit;
                }
            }
            // Keep both LFENCEs but land after one or the other.
            let head = if a == Abi::Windows { 24 } else { 25 };
            let block_back = head + 3 + 18 * usize::from(k) + 12;
            let scalar_back = data.len() - 15;
            for at in [block_back, scalar_back] {
                let old = data[at];
                data[at] = old.wrapping_add(3);
                verify(&data, false);
                data[at] = old;
            }
        }
    }
}

#[test]
fn images_match_even_on_baseline_hardware() {
    for a in ABIS {
        for k in 2..=8 {
            let (_, text) = images::linked(a, k).unwrap();
            let expected = grouped::encode_fenced(a, Block::new(k).unwrap());
            assert_eq!(text, expected.as_bytes());
        }
    }
}

// Zero keeps the state fixed, so probe every possible input in every
// lane with every starting state. Adjacent transitions always differ.
fn edge(seed: u8, byte: u8) -> (u8, u32) {
    (
        seed.wrapping_add(byte) & 7,
        u32::from(((seed >> 1) ^ (byte >> 3)) & 1),
    )
}

#[test]
fn every_position() {
    let Some(cpu) = cap() else { return };
    let mut p = b"FT01\x07".to_vec();
    for s in 0..8 {
        for b in 0..=255 {
            let (next, n) = edge(s, b);
            p.extend_from_slice(&[b, next, n as u8]);
        }
    }
    assert_eq!(p.len(), 6149);
    let r = rows(&p);
    let mut trials = 0;
    for a in ABIS {
        let old = Binding::check(Layout::P64, a, &p, &r.0).unwrap();
        for k in 2..=8 {
            let g = Accelerated::prepare(cpu, old, k).unwrap();
            assert_eq!(g.evidence().steps(), k);
            assert_eq!(g.call(8, &[]), Err(Failure::Report));
            for seed in 0..8u8 {
                assert_eq!(g.call(seed, &[]), Ok(u64::from(seed) << 32));
                for index in 0..k {
                    for b in 0..=255 {
                        let mut probe = [0u8; 8];
                        probe[index as usize] = b;
                        let x = &probe[..k as usize];
                        let mut state = seed;
                        let mut count = 0;
                        for &v in x {
                            let (s, i) = edge(state, v);
                            state = s;
                            count += i;
                        }
                        assert_eq!(
                            g.call(seed, x),
                            Ok(u64::from(count) | (u64::from(state) << 32))
                        );
                        trials += 1;
                    }
                }
            }
        }
    }
    assert_eq!(trials, 143360);
    println!("{trials} native lane trials");
}

#[test]
fn streams() {
    let Some(cpu) = cap() else { return };
    let corpus: Vec<u8> = (0u32..4101)
        .map(|v| ((v * v + v * 39) ^ (v >> 2)) as u8)
        .collect();
    let mut cases = 0;
    for p in [
        include_bytes!("../../applications/utf8/scalars.ft01").as_slice(),
        include_bytes!("../../applications/mbox/starts.ft01"),
        include_bytes!("../../applications/blocks/blocks.ft01"),
        include_bytes!("../whitespace/events.ft01"),
        include_bytes!("../whitespace/diagnostics.ft01"),
    ] {
        let storage = rows(p);
        for abi in ABIS {
            let old = Binding::check(Layout::P64, abi, p, &storage.0).unwrap();
            let both = Accelerated::four(cpu, old).unwrap();
            assert_eq!(both.evidence().policy(), p);
            let narrow = derive(Mode::P32, p).unwrap();
            let short = Aligned::<1024>(narrow.as_bytes().try_into().unwrap());
            let p32 = Binding::check(Layout::P32, abi, p, &short.0).unwrap();
            assert!(Accelerated::four(cpu, p32).is_err());
            for k in 2..=8 {
                let g = Accelerated::prepare(cpu, old, k).unwrap();
                let mut view = g.start();
                let mut base = old.start();
                for n in (0..=3 * k as usize + 1).chain([257, 4096, 4101]) {
                    let buf = &corpus[4101 - n..];
                    assert_eq!(view.push(buf).unwrap(), base.push(buf).unwrap());
                    assert_eq!(view.push(&[]).unwrap(), base.report());
                    cases += 1;
                }
                view.view.length = u64::MAX;
                let frozen = view.report();
                assert_eq!(view.push(&[1]), Err(Failure::Overflow));
                assert_eq!(view.report(), frozen);
            }
        }
    }
    assert_eq!(cases, 1400);
    println!("{cases} native stream checkpoints");
}
