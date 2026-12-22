#![forbid(unsafe_code)]
mod route;
use emperor_linked::{Abi, Aligned};
use route::{Error, Proposal};
use splendida::fold::circuit::{Graph, Node, CELLS};

fn xor(k: u8) -> Vec<u8> {
    let mut p = b"FT01\x07".to_vec();
    for q in 0..8 {
        for b in 0u8..=255 {
            p.extend_from_slice(&[b, q ^ (b & 7) ^ k, u8::from(b >= 128)]);
        }
    }
    p
}

const A: Node = Node {
    gate: 0,
    seed: 9,
    input: 0,
};
const NETWORK: Graph<'static> = Graph {
    registers: 2,
    calls: &[
        A,
        A,
        Node {
            gate: 1,
            seed: 10,
            input: 14,
        },
        Node {
            gate: 0,
            seed: 15,
            input: 13,
        },
    ],
    outputs: &[17, 11, 12, 15, 16],
};

#[test]
fn all_states_and_bytes_adversarial_hits() {
    let a = xor(0);
    let b = xor(5);
    for abi in [Abi::SystemV, Abi::Windows] {
        for share in [true, false] {
            let mut rows = [Aligned([0; CELLS]), Aligned([0; CELLS])];
            let p = Proposal::make(&[&a, &b], NETWORK, share).unwrap();
            let bound = p.bind(&[&a, &b], NETWORK, abi, &mut rows).unwrap();
            assert_eq!(bound.calls(), if share { 3 } else { 4 });
            let mut native = bound.session::<false, true>();
            let mut full = bound.session::<false, false>();
            let mut reference = bound.session::<true, false>();
            let mut memo = bound.session::<true, true>();
            let mut out = [255; 5];
            for i in 0..8 {
                for j in 0..8 {
                    for raw in 0u8..=255 {
                        // Interleave bytes with identical low bits and different pulse.
                        let x = raw.rotate_right(1);
                        let e = u8::from(x >= 128);
                        let u = i ^ (x & 7);
                        let v = j ^ e ^ 5;
                        let expected = [v ^ u, u, e, v, 0];
                        assert_eq!(full.evaluate(x, &[i, j], &mut out), Ok(bound.calls()));
                        assert_eq!(out, expected);
                        native.evaluate(x, &[i, j], &mut out).unwrap();
                        assert_eq!(out, expected);
                        out.fill(99);
                        assert_eq!(native.evaluate(x, &[i, j], &mut out), Ok(0));
                        assert_eq!(out, expected);
                        reference.evaluate(x, &[i, j], &mut out).unwrap();
                        assert_eq!(out, expected);
                        memo.evaluate(x, &[i, j], &mut out).unwrap();
                        assert_eq!(out, expected);
                    }
                }
            }
            out.fill(21);
            for bad in [&[1, 8][..], &[1], &[0, 1, 2]] {
                assert_eq!(native.evaluate(7, bad, &mut out), Err(Error::Frame));
            }
            assert_eq!(
                native.evaluate(7, &[1, 1], &mut out[..4]),
                Err(Error::Frame)
            );
            assert_eq!(out, [21; 5]);
            // A second execution context never inherits hits from the first.
            assert_eq!(
                bound
                    .session::<false, true>()
                    .evaluate(255, &[7, 7], &mut out),
                Ok(bound.calls())
            );
        }
    }
}

#[test]
fn correct_cells_do_not_authorize_a_wrong_wire() {
    let a = xor(0);
    let b = xor(5);
    let mut rows = [Aligned([0; CELLS]), Aligned([0; CELLS])];
    let p = Proposal::make(&[&a, &b], NETWORK, true).unwrap();
    let mut calls = NETWORK.calls.to_vec();
    calls[2].input = 13; // state instead of bit
    let altered = Graph {
        calls: &calls,
        ..NETWORK
    };
    assert!(matches!(
        p.bind(&[&a, &b], altered, Abi::SystemV, &mut rows),
        Err(Error::Claim(_))
    ));
    assert!(matches!(
        p.bind(&[&b, &a], NETWORK, Abi::SystemV, &mut rows),
        Err(Error::Claim(_))
    ));
    calls[2].input = u16::MAX;
    assert!(matches!(
        Proposal::make(
            &[&a, &b],
            Graph {
                calls: &calls,
                ..NETWORK
            },
            true
        ),
        Err(Error::Route)
    ));
    assert!(matches!(
        Proposal::make(&[&a, &b[..b.len() - 1]], NETWORK, true),
        Err(Error::Policy)
    ));
}
