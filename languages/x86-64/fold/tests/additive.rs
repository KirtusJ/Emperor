use emperor_fold::{
    packed::{
        additive::{Mismatch, Plan},
        check, Layout, State,
    },
    Abi, Outcome,
};

fn data(layout: Layout, weight: impl Fn(u8) -> u8) -> Vec<u8> {
    let mut table = vec![0; layout.bytes()];
    for x in 0..=255u8 {
        for s in 0..8usize {
            let v = (weight(x) + s as u8) as usize;
            let k = 8 * x as usize + s;
            match layout {
                Layout::P32 => table[k / 2] |= (v as u8) << (4 * (k % 2)),
                Layout::P64 => table[k] = (v as u8) << 3,
            }
        }
    }
    table
}

#[test]
fn every_seed_layout_abi_and_event() {
    use Layout::*;
    for (layout, abi, code) in [
        (
            P32,
            Abi::Windows,
            include_bytes!("../packed/p32-windows.bin").as_slice(),
        ),
        (
            P32,
            Abi::SystemV,
            include_bytes!("../packed/p32-sysv.bin").as_slice(),
        ),
        (
            P64,
            Abi::Windows,
            include_bytes!("../packed/p64-windows.bin").as_slice(),
        ),
        (
            P64,
            Abi::SystemV,
            include_bytes!("../packed/p64-sysv.bin").as_slice(),
        ),
    ] {
        let weights = |x: u8| (u16::from(x) * 7 % 9) as u8;
        let bytes = data(layout, weights);
        let typed = check(layout, abi, code, &bytes).unwrap();
        let plan = Plan::derive(&typed).unwrap();
        assert!(core::ptr::eq(plan.program(), &typed));
        for x in 0..=255 {
            assert_eq!(plan.weights()[x as usize], weights(x));
        }
        let input: Vec<u8> = (0..=255u8).cycle().take(4097).collect();
        for s in 0..8 {
            let seed = State::new(s).unwrap();
            for k in [0, 1, 7, 8, 21, 63, 64, 65, 255, 256, 257, 4097] {
                let slice = &input[..k];
                let normal = typed.model(seed, slice).unwrap();
                assert_eq!(plan.model(seed, slice).unwrap(), normal);
                let total = slice
                    .iter()
                    .fold(s as u32, |a, &b| a + u32::from(weights(b)));
                assert_eq!(
                    normal,
                    Outcome {
                        count: total / 8,
                        state: (total % 8) as u8
                    }
                );
            }
        }
        // A single event-bit change preserves the type and every successor.
        for k in 0..2048 {
            let mut bad = bytes.clone();
            match layout {
                P32 => bad[k / 2] ^= 8 << (4 * (k % 2)),
                P64 => bad[k] ^= 64,
            }
            let p = check(layout, abi, code, &bad).unwrap();
            let w = Plan::derive(&p).unwrap_err();
            assert_eq!(w.byte, (k / 8) as u8);
            assert_eq!(w.seed.value(), (k % 8).max(1) as u8);
            assert_ne!(w.required, w.actual);
        }
    }
}

#[test]
fn full_radix_and_impossible_displacement() {
    let code = include_bytes!("../packed/p64-sysv.bin");
    let mut d = data(Layout::P64, |_| 8);
    let ok = check(Layout::P64, Abi::SystemV, code, &d).unwrap();
    let result = Plan::derive(&ok)
        .unwrap()
        .model(State::new(7).unwrap(), &[0; 512])
        .unwrap();
    assert_eq!(
        result,
        Outcome {
            count: 512,
            state: 7
        }
    );
    d[255 * 8] = 15 << 3;
    let changed = check(Layout::P64, Abi::SystemV, code, &d).unwrap();
    assert_eq!(
        Plan::derive(&changed).unwrap_err(),
        Mismatch {
            byte: 255,
            seed: State::new(1).unwrap(),
            required: 16,
            actual: 9
        }
    );
}
