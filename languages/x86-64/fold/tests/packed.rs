use emperor_fold::{
    packed::{check, Fault, Layout, State, MAX_DATA},
    Abi, Outcome,
};
use Abi::*;
use Layout::*;

const LEAVES: [(Layout, Abi, &[u8]); 4] = [
    (P32, Windows, include_bytes!("../packed/p32-windows.bin")),
    (P64, Windows, include_bytes!("../packed/p64-windows.bin")),
    (P32, SystemV, include_bytes!("../packed/p32-sysv.bin")),
    (P64, SystemV, include_bytes!("../packed/p64-sysv.bin")),
];

#[test]
fn exact_shape_and_offset() {
    let mut changed = 0;
    for (m, a, raw) in LEAVES {
        let all = [0; MAX_DATA + 1];
        let d = &all[..m.bytes()];
        let obj = check(m, a, raw, d).unwrap();
        assert_eq!(
            (obj.layout(), obj.abi(), obj.image(), obj.data()),
            (m, a, raw, d)
        );
        for (other, b, _) in LEAVES {
            if (m, a) != (other, b) {
                assert!(check(other, b, raw, &all[..other.bytes()]).is_err());
            }
        }
        for n in 0..raw.len() {
            assert_eq!(check(m, a, &raw[..n], d).unwrap_err(), Fault::CodeLength)
        }
        let mut extra = raw.to_vec();
        extra.push(0);
        assert_eq!(check(m, a, &extra, d).unwrap_err(), Fault::CodeLength);
        for n in 0..m.bytes() {
            assert_eq!(check(m, a, raw, &all[..n]).unwrap_err(), Fault::DataLength)
        }
        assert_eq!(
            check(m, a, raw, &all[..m.bytes() + 1]).unwrap_err(),
            Fault::DataLength
        );
        let mut copy = raw.to_vec();
        for i in 0..raw.len() {
            for b in 1..=255 {
                copy[i] = raw[i] ^ b;
                assert_eq!(check(m, a, &copy, d).unwrap_err(), Fault::CodeByte(i));
                changed += 1;
            }
            copy[i] = raw[i];
        }
    }
    assert_eq!(changed, 65_280);
}

#[test]
fn static_roles_are_distinct() {
    for n in 0..=255 {
        assert_eq!(
            State::new(n).map(State::value),
            if n < 8 { Some(n) } else { None }
        );
    }
    let code = LEAVES[1].2;
    let mut data = [0; MAX_DATA];
    for i in 0..data.len() {
        for reserved in [128, 4, 2, 1] {
            data[i] = reserved;
            assert_eq!(
                check(P64, Windows, code, &data).unwrap_err(),
                Fault::Reserved(i)
            );
        }
        data[i] = 0x78;
    }
    let t = check(P64, Windows, code, &data).unwrap();
    assert_eq!(
        t.model(State::ZERO, &[0; 4096]).unwrap(),
        Outcome {
            state: 7,
            count: 4096
        }
    );
}

#[test]
fn all_fields_and_addresses() {
    for (m, a, code) in LEAVES {
        let width = m.bytes() / 256;
        let mut d = vec![0; m.bytes()];
        for x in 0..=255u8 {
            for state in 0..8 {
                let value = (state ^ x) & 15;
                let bit = usize::from(state) * width + if m == P32 { 0 } else { 3 };
                d[width * usize::from(x) + bit / 8] |= value << (bit % 8);
            }
        }
        let p = check(m, a, code, &d).unwrap();
        let mut pos = 0;
        for x in 0..=255u8 {
            assert_eq!(p.read(x), pos..pos + width);
            pos += width;
            for seed in 0..8 {
                let q = State::new(seed).unwrap();
                let (next, b) = p.step(q, x);
                assert_eq!((next.value(), b), ((seed ^ x) & 7, x & 8 != 0));
                assert_eq!(
                    p.model(q, &[]).unwrap(),
                    Outcome {
                        state: seed,
                        count: 0
                    }
                );
            }
        }
        assert_eq!(pos, d.len());
    }
}
