//! Cross-check complete static decisions and transition claims.
//! Every modified image stays data in both no_std libraries.
pub mod contract;
use emperor_fold::{register, Abi};
use splendida::fold::{self, Error, Profile::Er01};
const SPEC: &[u8] = include_bytes!("scalars.ft01");

fn compare(a: Abi, b: fold::Abi, raw: &[u8], map: &[u8]) -> u8 {
    let typed = register::check(a, raw);
    let claim = fold::check_profile(Er01, b, raw, SPEC, map);
    assert_eq!(
        typed.is_err(),
        matches!(claim, Err(Error::Code)),
        "static {raw:x?} {claim:?}"
    );
    let Ok(code) = typed else { return 0 };
    let mut same = true;
    'states: for state in 0..contract::STATES as u8 {
        for byte in 0..=255 {
            let (next, event) = code.step(state, byte);
            if (next, event) != contract::step(state, byte) {
                same = false;
                match &claim {
                    Err(Error::Step {
                        state: s,
                        byte: x,
                        expected,
                        actual,
                    }) => {
                        assert_eq!((*s, *x), (state, byte));
                        assert_eq!((expected.next, expected.event), contract::step(*s, *x));
                        assert_eq!((actual.next, actual.event), (next, event));
                    }
                    _ => panic!("missing first difference {claim:?}"),
                }
                break 'states;
            }
        }
    }
    assert_eq!(claim.is_ok(), same);
    1 + u8::from(same)
}

fn study(a: Abi, b: fold::Abi, raw: &[u8], map: &[u8]) {
    let checked = fold::check_profile(Er01, b, raw, SPEC, map).unwrap();
    assert_eq!(checked.profile(), Er01);
    assert_eq!(checked.abi(), b);
    assert_eq!(checked.image(), raw);
    assert_eq!(
        fold::prove_profile(Er01, b, raw, SPEC).unwrap().as_bytes(),
        map
    );
    assert!(fold::check(b, raw, SPEC, map).is_err());
    assert!(fold::prove(b, raw, SPEC).is_err());
    assert_eq!(compare(a, b, raw, map), 2);
    let mut trial = raw.to_vec();
    let mut stats = [0usize; 3];
    for (i, &v) in raw.iter().enumerate() {
        assert_eq!(compare(a, b, &raw[..i], map), 0);
        for value in 0..=255 {
            if value == v {
                continue;
            }
            trial[i] = value;
            let class = compare(a, b, &trial, map) as usize;
            if class == 2 {
                println!("{a:?} preserves table at offset {i} {v:02x}->{value:02x}");
            }
            stats[class] += 1;
        }
        trial[i] = v;
    }
    assert_eq!(stats.iter().sum::<usize>(), 255 * raw.len());
    assert!(stats.iter().all(|x| *x > 0));
    let mut proposals = map.to_vec();
    for (i, &v) in map.iter().enumerate() {
        for value in 0..=255 {
            if value == v {
                continue;
            }
            proposals[i] = value;
            assert!(fold::check_profile(Er01, b, raw, SPEC, &proposals).is_err());
        }
        proposals[i] = v;
    }
    println!(
        "{a:?} cuts {} changed nonprogram/different/equal {:?} invalid map changes {}",
        raw.len(),
        stats,
        255 * map.len()
    );
}

fn main() {
    assert_eq!(contract::table(), SPEC);
    study(
        Abi::Windows,
        fold::Abi::Windows,
        include_bytes!("windows.bin"),
        include_bytes!("windows.sf01"),
    );
    study(
        Abi::SystemV,
        fold::Abi::SystemV,
        include_bytes!("sysv.bin"),
        include_bytes!("sysv.sf01"),
    );
}
