//! Receiver policy, expressed without the native encoding or its classifier.
pub const STATES: usize = 8;

/// State 0 is neutral. 1..3 need that many ordinary continuation bytes.
/// 4..7 constrain the first continuation after E0, ED, F0 or F4 respectively.
pub fn step(state: u8, byte: u8) -> (u8, bool) {
    match (state, byte) {
        (1..=3, 0x80..=0xbf) => (state - 1, false),
        (4, 0xa0..=0xbf) | (5, 0x80..=0x9f) => (1, false),
        (6, 0x90..=0xbf) | (7, 0x80..=0x8f) => (2, false),
        (0..=7, _) => (
            match byte {
                0xc2..=0xdf => 1,
                0xe0 => 4,
                0xed => 5,
                0xe1..=0xec | 0xee..=0xef => 2,
                0xf0 => 6,
                0xf4 => 7,
                0xf1..=0xf3 => 3,
                _ => 0,
            },
            true,
        ),
        _ => panic!("not a receiver state"),
    }
}

pub fn table() -> Vec<u8> {
    let mut t = b"FT01".to_vec();
    t.push((STATES - 1) as u8);
    for s in 0..STATES as u8 {
        for b in 0..=255 {
            let (next, event) = step(s, b);
            if b == 255 || step(s, b + 1) != (next, event) {
                t.extend_from_slice(&[b, next, u8::from(event)]);
            }
        }
    }
    t
}

#[inline(never)]
pub fn scan(input: &[u8], seed: u8) -> u64 {
    assert!(seed < STATES as u8 && input.len() <= u32::MAX as usize);
    let mut n = 0u32;
    let mut state = seed;
    for &b in input {
        let (next, event) = step(state, b);
        state = next;
        n += u32::from(event);
    }
    u64::from(n) | (u64::from(state) << 32)
}
