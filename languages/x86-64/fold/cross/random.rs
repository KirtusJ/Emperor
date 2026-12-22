//! Test-only deterministic EF01/ER01 samples for random_replay.py.
//! Adapted from the contributed random-program test. No image is called,
//! linked, installed, or accepted as input by this program.
#![forbid(unsafe_code)]

use emperor_fold::{check, register, Abi, Typed};
use splendida::fold::{self, Profile};
use std::{collections::BTreeSet, io::Write};

const SEED: u64 = 20_261_221;
const PROGRAMS: usize = 8;
const LENGTHS: [usize; 13] = [0, 1, 2, 3, 5, 7, 17, 64, 255, 1000, 4096, 4097, 8192];

struct Draw(u64);

impl Draw {
    fn word(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let x = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        x ^ (x >> 32)
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.word() >> 16) % n as u64) as usize
    }
    fn byte(&mut self) -> u8 {
        self.word() as u8
    }
    fn lane(&mut self) -> u8 {
        [0, 2, 3][self.below(3)]
    }
    fn core(&mut self, v: &mut Vec<u8>) {
        let (x, y, z) = (self.lane(), self.lane(), self.lane());
        let m = 0xc0 + 8 * y + x;
        let k = match self.below(4) {
            0 => self.below(3) as u8,
            1 => 255,
            _ => self.byte(),
        };
        match self.below(9) {
            i @ 0..=3 => v.extend([0x45, [0x89, 0x21, 0x09, 0x31][i], m]),
            4 => v.extend([0x41, 0x80, [0xc8, 0xe0, 0xf0][self.below(3)] + x, k]),
            5 => v.extend([0x41, 0xf6, 0xd8 + x]),
            i => {
                if i == 8 {
                    v.extend([0x45, 0x39, m]);
                } else {
                    v.extend([0x41, 0x80, 0xf8 + x, k]);
                }
                v.extend([0x41, 0x0f, 0x92 + self.below(6) as u8, 0xc0 + z]);
            }
        }
    }

    // Cycle the first compound rule, so all three ER01 families occur.
    fn compound(&mut self, index: usize, v: &mut Vec<u8>) {
        match index % 3 {
            0 => {
                let mut cuts: Vec<u8> = (0..=self.below(3)).map(|_| self.byte()).collect();
                cuts.sort_unstable();
                cuts.dedup();
                v.extend([0x41, 0xbb, 0, 0, 0, 0]);
                for k in cuts {
                    v.extend([0x41, 0x80, 0xf8, k, 0x48, 0xb9]);
                    v.extend(self.word().to_le_bytes());
                    v.extend([0x4c, 0x0f, 0x43, 0xd9]);
                }
                v.extend([
                    0x44, 0x89, 0xc1, 0xc1, 0xe1, 2, 0x49, 0xd3, 0xeb, 0x41, 0x83, 0xe3, 15,
                ]);
                v.extend([0x45, 0x89, 0xda]); // Feed the selected nibble into Y.
            }
            1 => {
                let shift = self.below(7) as u8;
                let span = 4u32 << shift;
                let base = self.below(257 - span as usize) as u32;
                v.extend([0x44, 0x89, 0xc1, 0x81, 0xe9]);
                v.extend(base.to_le_bytes());
                v.extend([0x81, 0xf9]);
                v.extend(span.to_le_bytes());
                v.extend([0x45, 0x19, 0xc0, 0x41, 0x81, 0xe0]);
                v.extend((self.word() as u32).to_le_bytes());
                v.extend([0xc1, 0xe9, shift, 0xc1, 0xe1, 3, 0x41, 0xd3, 0xe8]);
                v.extend([0x44, 0x89, 0xd1, 0x83, 0xe1, 7, 0x41, 0x0f, 0xa3, 0xc8]);
                v.extend([
                    0x41,
                    0x0f,
                    0x92 + self.below(2) as u8,
                    0xc0,
                    0x45,
                    0x0f,
                    0xb6,
                    0xc0,
                ]);
            }
            _ => {
                v.extend([0x44, 0x89, 0xd1, 0xc1, 0xe1, 2, 0x41, 0xba]);
                v.extend((self.word() as u32).to_le_bytes());
                v.extend([0x41, 0xd3, 0xea, 0x41, 0x83, 0xe2, 15]);
            }
        }
    }

    fn body(&mut self, profile: Profile, index: usize) -> Vec<u8> {
        let mut v = Vec::new();
        if profile == Profile::Er01 {
            self.compound(index, &mut v);
        }
        let rules = 1 + self.below(12);
        let event = self.below(rules);
        for i in 0..rules {
            if profile == Profile::Er01 && self.below(8) == 0 {
                let kind = self.below(3);
                self.compound(kind, &mut v);
            } else {
                self.core(&mut v);
            }
            if i == event {
                let (x, z) = (self.lane(), self.lane());
                if self.below(8) != 0 {
                    v.extend([0x41, 0x80, 0xf8 + x, self.byte()]);
                    v.extend([0x41, 0x0f, 0x92 + self.below(6) as u8, 0xc0 + z]);
                }
                v.extend([0x44, 1, 0xc0 + 8 * z]);
            }
        }
        v
    }
}

fn frame(profile: Profile, abi: Abi, body: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = match (profile, abi) {
        (Profile::Ef01, Abi::SystemV) => vec![0x48, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2],
        (Profile::Ef01, Abi::Windows) => vec![0x45, 0x0f, 0xb6, 0xd0],
        (Profile::Er01, Abi::SystemV) => vec![0x49, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2],
        (Profile::Er01, Abi::Windows) => vec![0x49, 0x89, 0xc9, 0x45, 0x0f, 0xb6, 0xd0],
    };
    match profile {
        Profile::Ef01 => {
            let d = u8::try_from(13 + body.len()).unwrap();
            v.extend([0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73, d]);
            v.extend([0x46, 0x0f, 0xb6, 0x04, 0x09]);
            v.extend(body);
            v.extend([0x41, 0xff, 0xc1, 0x41, 0x39, 0xd1, 0x72, d.wrapping_neg()]);
        }
        Profile::Er01 => {
            let d = i32::try_from(15 + body.len()).unwrap();
            v.extend([0x31, 0xc0, 0x85, 0xd2, 0x0f, 0x84]);
            v.extend(d.to_le_bytes());
            v.extend([0x45, 0x0f, 0xb6, 0x01]);
            v.extend(body);
            v.extend([0x49, 0xff, 0xc1, 0xff, 0xca, 0x0f, 0x85]);
            v.extend((-d).to_le_bytes());
        }
    }
    v.extend([0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09, 0xd0, 0xc3]);
    v
}

enum Program<'a> {
    Ef(Typed<'a>),
    Er(register::Typed<'a>),
}

impl Program<'_> {
    fn step(&self, q: u8, b: u8) -> (u8, bool) {
        match self {
            Self::Ef(p) => p.step(q, b),
            Self::Er(p) => p.step(q, b),
        }
    }

    fn model(&self, data: &[u8], seed: u8) -> u64 {
        match self {
            Self::Ef(p) => p.model(data, seed),
            Self::Er(p) => p.model(data, seed),
        }
        .unwrap()
        .packed()
    }
}

// For a refusal, demand an actual code error under a valid singleton policy.
// For acceptance, export all 256 x 256 steps under the identity representation.
fn agree(profile: Profile, abi: Abi, image: &[u8]) -> Option<Program<'_>> {
    let peer = match abi {
        Abi::SystemV => fold::Abi::SystemV,
        Abi::Windows => fold::Abi::Windows,
    };
    let typed = match profile {
        Profile::Ef01 => check(abi, image).ok().map(Program::Ef),
        Profile::Er01 => register::check(abi, image).ok().map(Program::Er),
    };
    let Some(program) = typed else {
        let map = [b'S', b'F', b'0', b'1', peer as u8, 0, 0];
        assert!(
            matches!(
                fold::check_profile(profile, peer, image, b"FT01\0\xff\0\0", &map),
                Err(fold::Error::Code)
            ),
            "{profile:?} {abi:?} refusal mismatch {image:02x?}"
        );
        return None;
    };
    let mut map = b"SF01".to_vec();
    map.extend([peer as u8, 255]);
    let mut table = b"FT01\xff".to_vec();
    for q in 0..=255 {
        map.push(q);
        let mut last = program.step(q, 0);
        for b in 1..=255 {
            let next = program.step(q, b);
            if last != next {
                table.extend([b - 1, last.0, u8::from(last.1)]);
                last = next;
            }
        }
        table.extend([255, last.0, u8::from(last.1)]);
    }
    if let Err(err) = fold::check_profile(profile, peer, image, &table, &map) {
        panic!("{profile:?} {abi:?} {err:?} {image:02x?}");
    }
    Some(program)
}

fn main() {
    assert_eq!(std::env::args_os().len(), 1);
    let mut rng = Draw(SEED);
    let mut out = vec![];
    let samples = LENGTHS.map(|n| {
        let seed = rng.byte();
        let mut data: Vec<u8> = (0..n).map(|_| rng.byte()).collect();
        if n == 1 {
            data[0] = 127; // unsigned equality distinguishes SETBE and SETA
        }
        out.push(seed);
        out.extend_from_slice(&data);
        (seed, data)
    });

    for profile in [Profile::Ef01, Profile::Er01] {
        for abi in [Abi::SystemV, Abi::Windows] {
            let mut seen = BTreeSet::new();
            let mut rejected = 0;
            // Two matched controls, followed by PROGRAMS different generated images.
            for _ in 0..1024 {
                let i = seen.len();
                if i == PROGRAMS + 2 {
                    break;
                }
                let body = if i < 2 {
                    vec![
                        0x41,
                        0x80,
                        0xf8,
                        127,
                        0x41,
                        0x0f,
                        0x96 + i as u8,
                        0xc0,
                        0x44,
                        1,
                        0xc0,
                    ]
                } else {
                    rng.body(profile, i - 2)
                };
                let image = frame(profile, abi, &body);
                let Some(p) = agree(profile, abi, &image) else {
                    assert!(i >= 2, "fixed control refused");
                    rejected += 1;
                    continue;
                };
                if !seen.insert(image.clone()) {
                    continue;
                }
                // A changed back edge must be refused and never reach the guest.
                let mut wrong = image.clone();
                wrong[image.len() - 9] ^= 1;
                assert!(agree(profile, abi, &wrong).is_none());

                let tag = if profile == Profile::Ef01 { 1 } else { 2 };
                let convention = if abi == Abi::SystemV { 1 } else { 2 };
                out.extend([
                    tag,
                    convention,
                    rng.byte() & 63,
                    u8::try_from(image.len()).unwrap(),
                ]);
                out.extend(&image);
                for (seed, data) in &samples {
                    out.extend(p.model(data, *seed).to_le_bytes());
                }
            }
            assert_eq!(seen.len(), PROGRAMS + 2, "candidate budget exhausted");
            eprintln!(
                "{profile:?} {abi:?}: {} agreed, {rejected} random refusals, {} bad edges refused",
                seen.len(),
                seen.len()
            );
        }
    }
    // A private pipe to the test reader, written only after all checks pass.
    std::io::stdout().lock().write_all(&out).unwrap();
}
