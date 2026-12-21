//! Independent inert image family. Neither submitted nor generated code runs.
use emperor_fold::{check, scatter, Abi};
use splendida::fold::{self, scatter as evidence};

fn source(abi: Abi, body: &[u8]) -> Vec<u8> {
    let mut out = match abi {
        Abi::Windows => vec![69, 15, 182, 208],
        Abi::SystemV => vec![72, 137, 249, 68, 15, 182, 210, 137, 242],
    };
    let jump = 13 + body.len() as u8;
    out.extend([
        49, 192, 69, 49, 201, 65, 57, 209, 115, jump, 70, 15, 182, 4, 9,
    ]);
    out.extend_from_slice(body);
    out.extend([
        65,
        255,
        193,
        65,
        57,
        209,
        114,
        0u8.wrapping_sub(jump),
        73,
        193,
        226,
        32,
        76,
        9,
        208,
        195,
    ]);
    out
}

fn receive(abi: Abi, body: &[u8], pred: impl Fn(u8) -> bool) -> usize {
    let raw = source(abi, body);
    let src = check(abi, &raw).unwrap();
    let proposal = scatter::encode(&src);
    let bytes = proposal.as_bytes();
    let typed = scatter::check(&src, bytes).unwrap();
    let mut table = b"FT01\0".to_vec();
    for x in 0..=255u8 {
        if x == 255 || pred(x) != pred(x + 1) {
            table.extend([x, 0, u8::from(pred(x))]);
        }
    }
    let a = if abi == Abi::Windows {
        fold::Abi::Windows
    } else {
        fold::Abi::SystemV
    };
    let map = fold::prove(a, &raw, &table).unwrap();
    let proof = fold::check(a, &raw, &table, map.as_bytes()).unwrap();
    let index = evidence::transfer(proof, bytes).unwrap();
    let input = core::array::from_fn::<_, 256, _>(|i| i as u8);
    let before = [u32::MAX; 256];
    let mut after = before;
    let answer = typed.model(&input, 0, &mut after).unwrap();
    let positions: Vec<_> = (0..=255u8).filter(|&x| pred(x)).map(u32::from).collect();
    assert_eq!(after[..positions.len()], positions);
    assert!(index
        .observe(0, &input, &before, &after, answer.packed())
        .is_ok());
    bytes.len()
}

#[test]
fn immediate_relations_across_registers() {
    let mut cases = 0;
    for abi in [Abi::SystemV, Abi::Windows] {
        for code in 0..6 {
            for k in 0..=255u8 {
                for dst in [0, 2, 3] {
                    // A body contains literals equal to opcodes, three event
                    // lanes, six relations and a variable emission boundary.
                    let mut logic = Vec::new();
                    if dst == 3 {
                        logic.extend([69, 137, 195])
                    }
                    logic.extend([65, 128, 248, k, 65, 15, 146 + code, 192 + dst]);
                    for _ in 0..(k % 5) {
                        logic.extend([69, 137, 192]);
                    }
                    logic.extend([68, 1, 192 + 8 * dst]);
                    if dst == 2 {
                        logic.extend([69, 49, 210]);
                    }
                    receive(abi, &logic, |x| match code {
                        0 => x < k,
                        1 => x >= k,
                        2 => x == k,
                        3 => x != k,
                        4 => x <= k,
                        _ => x > k,
                    });
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 9216);
}

#[test]
fn tight_max_and_tiny_body() {
    let mut body = vec![69, 49, 192, 68, 1, 192];
    assert_eq!(receive(Abi::Windows, &body, |_| false), 134);
    for _ in 0..36 {
        body.extend([69, 137, 192]);
    }
    assert_eq!(receive(Abi::SystemV, &body, |_| false), scatter::MAX_IMAGE);
    assert_eq!(scatter::MAX_IMAGE, evidence::MAX_IMAGE);
    body.extend([69, 137, 192]);
    assert!(check(Abi::SystemV, &source(Abi::SystemV, &body)).is_err());
}
