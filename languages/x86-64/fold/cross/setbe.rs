//! Live equality boundary. No externally supplied bytes are executed.
//! Every literal compares the zero-extended input and seed, applies SETBE
//! to the input register, adds that bit and leaves the seed unchanged.
#![deny(unsafe_op_in_unsafe_fn)]
use emperor_fold::{check, register, Abi};
use splendida::fold::{self, Profile};
include!("../applications/frames/slots.rs");

const EF_SYS: &[u8] = &[
    0x48, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2, 0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39,
    0xd1, 0x73, 0x17, 0x46, 0x0f, 0xb6, 0x04, 0x09, 0x45, 0x39, 0xd0, 0x41, 0x0f, 0x96, 0xc0, 0x44,
    0x01, 0xc0, 0x41, 0xff, 0xc1, 0x41, 0x39, 0xd1, 0x72, 0xe9, 0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09,
    0xd0, 0xc3,
];
leaf!(setbe_ef_sys, TEXT_EF_SYS, "sysv64", EF_SYS);
const EF_WIN: &[u8] = &[
    0x45, 0x0f, 0xb6, 0xd0, 0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73, 0x17, 0x46, 0x0f,
    0xb6, 0x04, 0x09, 0x45, 0x39, 0xd0, 0x41, 0x0f, 0x96, 0xc0, 0x44, 0x01, 0xc0, 0x41, 0xff, 0xc1,
    0x41, 0x39, 0xd1, 0x72, 0xe9, 0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09, 0xd0, 0xc3,
];
leaf!(setbe_ef_win, TEXT_EF_WIN, "win64", EF_WIN);
const ER_SYS: &[u8] = &[
    0x49, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2, 0x31, 0xc0, 0x85, 0xd2, 0x0f, 0x84, 0x19,
    0x00, 0x00, 0x00, 0x45, 0x0f, 0xb6, 0x01, 0x45, 0x39, 0xd0, 0x41, 0x0f, 0x96, 0xc0, 0x44, 0x01,
    0xc0, 0x49, 0xff, 0xc1, 0xff, 0xca, 0x0f, 0x85, 0xe7, 0xff, 0xff, 0xff, 0x49, 0xc1, 0xe2, 0x20,
    0x4c, 0x09, 0xd0, 0xc3,
];
leaf!(setbe_er_sys, TEXT_ER_SYS, "sysv64", ER_SYS);
const ER_WIN: &[u8] = &[
    0x49, 0x89, 0xc9, 0x45, 0x0f, 0xb6, 0xd0, 0x31, 0xc0, 0x85, 0xd2, 0x0f, 0x84, 0x19, 0x00, 0x00,
    0x00, 0x45, 0x0f, 0xb6, 0x01, 0x45, 0x39, 0xd0, 0x41, 0x0f, 0x96, 0xc0, 0x44, 0x01, 0xc0, 0x49,
    0xff, 0xc1, 0xff, 0xca, 0x0f, 0x85, 0xe7, 0xff, 0xff, 0xff, 0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09,
    0xd0, 0xc3,
];
leaf!(setbe_er_win, TEXT_ER_WIN, "win64", ER_WIN);

// Ask Emperor to predict all transitions, then require Splendida to
// accept this exact policy and identity state map before any call.
fn agree<F: Fn(u8, u8) -> (u8, bool)>(profile: Profile, a: fold::Abi, code: &[u8], step: &F) {
    let mut policy = b"FT01\xff".to_vec();
    for seed in 0..=255u8 {
        let mut previous = None;
        for x in 0..=255u8 {
            let cell = step(seed, x);
            if previous == Some(cell) {
                let i = policy.len() - 3;
                policy[i] = x;
            } else {
                policy.extend([x, cell.0, u8::from(cell.1)]);
                previous = Some(cell);
            }
        }
    }
    let mut map = b"SF01".to_vec();
    map.extend([a as u8, 255]);
    map.extend(0..=255u8);
    fold::check_profile(profile, a, code, &policy, &map).unwrap();
}

fn trials(step: &dyn Fn(u8, u8) -> (u8, bool), invoke: impl Fn(u8, &u8) -> u64) -> u32 {
    let mut errors = 0;
    let mut strict = 0;
    let mut signed = 0;
    for s in 0..=255u8 {
        for x in 0..=255u8 {
            let got = invoke(s, &x);
            let (next, emit) = step(s, x);
            let predicted = (u64::from(next) << 32) | u64::from(emit);
            let observed = got & 1 != 0;
            // Independent unsigned order and complete return packing.
            assert_eq!(got, (u64::from(s) << 32) | u64::from(x <= s));
            strict += u32::from(observed != (x < s));
            signed += u32::from(observed != ((x as i8) <= (s as i8)));
            if got != predicted {
                if errors == 0 {
                    eprintln!(
                        "joint model mismatch, seed={s} input={x} prediction={predicted} cpu={got}"
                    )
                }
                errors += 1;
            }
        }
    }
    assert_eq!((strict, signed), (256, 32768));
    errors
}

macro_rules! run {
    ($func:ident,$label:ident,$raw:ident,$abi:ident,$grammar:ident,$reader:path) => {{
        // SAFETY: immutable text alias defined with the corresponding
        // function in this executable. Check the complete slot.
        let text = unsafe { &$label };
        assert!(core::ptr::eq(
            $func as *const () as *const u8,
            text.as_ptr()
        ));
        let (image, tail) = text.split_at($raw.len());
        assert_eq!(image, $raw);
        assert!(tail.iter().all(|b| *b == PAD));
        let program = $reader(Abi::$abi, image).unwrap();
        let step = |q, x| program.step(q, x);
        agree(Profile::$grammar, fold::Abi::$abi, image, &step);
        // SAFETY: calls the exact linked leaf with one readable byte,
        // a legal seed and the declared ABI. No untrusted code source.
        trials(&step, |seed, byte| unsafe { $func(byte, 1, seed) })
    }};
}
fn main() {
    let failures = [
        run!(setbe_ef_sys, TEXT_EF_SYS, EF_SYS, SystemV, Ef01, check),
        run!(setbe_ef_win, TEXT_EF_WIN, EF_WIN, Windows, Ef01, check),
        run!(
            setbe_er_sys,
            TEXT_ER_SYS,
            ER_SYS,
            SystemV,
            Er01,
            register::check
        ),
        run!(
            setbe_er_win,
            TEXT_ER_WIN,
            ER_WIN,
            Windows,
            Er01,
            register::check
        ),
    ];
    println!("SETBE: 4 x 65536 calls. Disagreements {failures:?}");
    assert_eq!(failures, [0; 4]);
}
