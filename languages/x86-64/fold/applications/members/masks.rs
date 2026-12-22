//! Three fixed byte classifiers. Bit 0 corresponds to the first input byte.
//! The scalar evaluator remains the reference even on AVX2 hosts.
#![deny(unsafe_op_in_unsafe_fn)]

pub const SPECIAL: [u8; 3] = [34, 58, 92];

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub struct Marks {
    pub quotes: u64,
    pub colons: u64,
    pub slashes: u64,
}
impl Marks {
    pub fn bits(self) -> u64 {
        self.quotes | self.colons | self.slashes
    }
    // Keep every special byte and the first byte of every nonempty gap.
    // The first byte is always retained. Starting a fresh block is valid.
    pub fn retain(self) -> u64 {
        let mask = self.bits();
        mask | (mask << 1) | 1
    }
}

pub fn basic(bytes: &[u8; 64]) -> Marks {
    let mut m = Marks::default();
    for (i, &b) in bytes.iter().enumerate() {
        let bit = 1u64 << i;
        match b {
            34 => m.quotes |= bit,
            58 => m.colons |= bit,
            92 => m.slashes |= bit,
            _ => (),
        }
    }
    m
}

#[derive(Copy, Clone)]
pub struct Wide(());
impl Wide {
    pub fn detect() -> Option<Self> {
        std::is_x86_feature_detected!("avx2").then_some(Self(()))
    }
    #[inline]
    pub fn marks(self, line: &[u8; 64]) -> Marks {
        // SAFETY: the private token exists only after runtime detection.
        unsafe { classify(line) }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn classify(line: &[u8; 64]) -> Marks {
    use std::arch::x86_64::*;
    // SAFETY: the two unaligned loads cover exactly [0,32) and [32,64).
    let (a, b) = unsafe {
        (
            _mm256_loadu_si256(line.as_ptr().cast()),
            _mm256_loadu_si256(line.as_ptr().add(32).cast()),
        )
    };
    macro_rules! mark {
        ($index:expr) => {{
            let c = _mm256_set1_epi8(SPECIAL[$index] as i8);
            let lo = _mm256_movemask_epi8(_mm256_cmpeq_epi8(a, c)) as u32;
            let hi = _mm256_movemask_epi8(_mm256_cmpeq_epi8(b, c)) as u32;
            u64::from(lo) | (u64::from(hi) << 32)
        }};
    }
    Marks {
        quotes: mark!(0),
        colons: mark!(1),
        slashes: mark!(2),
    }
}

// Each byte adds at most one event, so the length bounds every partial sum.
fn check_input(seed: u8, len: usize) {
    assert!(seed < 3, "invalid member state");
    assert!(u32::try_from(len).is_ok(), "member input exceeds u32");
}

/// A separate performance control. When there is no backslash in a full
/// block, each unescaped quote toggles inside/outside and prefix parity
/// gives the phase of each colon. With an incoming escape the first byte
/// is consumed as string data. All other cases use the scalar reference.
///
/// # Panics
/// Panics if the seed exceeds 2 or the input length exceeds `u32::MAX`.
pub fn hybrid(w: Wide, mut s: u8, input: &[u8]) -> (u8, u32) {
    check_input(s, input.len());
    let mut count = 0;
    let (lines, end) = input.as_chunks::<64>();
    for line in lines {
        let m = w.marks(line);
        if m.slashes != 0 {
            let (next, n) = scalar_valid(s, line);
            s = next;
            count += n;
            continue;
        }
        let use_bits = if s == 2 { u64::MAX - 1 } else { u64::MAX };
        let mut quotes = m.quotes & use_bits;
        quotes ^= quotes << 1;
        quotes ^= quotes << 2;
        quotes ^= quotes << 4;
        quotes ^= quotes << 8;
        quotes ^= quotes << 16;
        quotes ^= quotes << 32;
        let inside = quotes ^ if s != 0 { u64::MAX } else { 0 };
        count += (m.colons & use_bits & !inside).count_ones();
        s = (inside >> 63) as u8;
    }
    let (next, n) = scalar_valid(s, end);
    (next, count + n)
}

/// Reference scan for the performance controls.
///
/// # Panics
/// Panics if the seed exceeds 2 or the input length exceeds `u32::MAX`.
pub fn scalar(s: u8, input: &[u8]) -> (u8, u32) {
    check_input(s, input.len());
    scalar_valid(s, input)
}

// Both callers check the whole slice once, including empty input.
#[inline(never)]
fn scalar_valid(mut s: u8, input: &[u8]) -> (u8, u32) {
    let mut n = 0;
    for &b in input {
        match s {
            0 => {
                n += u32::from(b == 58);
                s = u8::from(b == 34)
            }
            1 => {
                s = match b {
                    34 => 0,
                    92 => 2,
                    _ => 1,
                }
            }
            2 => s = 1,
            _ => unreachable!(),
        }
    }
    (s, n)
}

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn invalid_state_before_scan() {
        for s in [3, u8::MAX] {
            assert!(std::panic::catch_unwind(|| scalar(s, &[])).is_err());
            if let Some(w) = Wide::detect() {
                assert!(std::panic::catch_unwind(|| hybrid(w, s, &[])).is_err());
                assert!(std::panic::catch_unwind(|| hybrid(w, s, &[58; 64])).is_err());
            }
        }
    }
    #[test]
    fn count_bound_without_allocating_the_slice() {
        let limit = u32::MAX as usize;
        check_input(2, limit);
        assert!(std::panic::catch_unwind(|| check_input(0, limit + 1)).is_err());
    }
    #[test]
    fn lanes_and_sign_bits() {
        let wide = Wide::detect();
        let mut row = [0; 64];
        for i in 0..64 {
            for x in 0..=255 {
                row[i] = x;
                let m = basic(&row);
                if let Some(w) = wide {
                    assert_eq!(w.marks(&row), m)
                }
                let bit = if SPECIAL.contains(&x) { 1 << i } else { 0 };
                assert_eq!(m.bits(), bit);
                assert_eq!(m.retain(), bit | (bit << 1) | 1);
            }
            row[i] = 0;
        }
    }
    #[test]
    fn boundaries() {
        fn check(data: &[u8], seed: u8, want: (u8, u32)) {
            assert_eq!(scalar(seed, data), want);
            if let Some(w) = Wide::detect() {
                assert_eq!(hybrid(w, seed, data), want)
            }
        }
        let mut edge = vec![b'x'; 62];
        edge.extend([34, 92]);
        check(&edge, 0, (2, 0));
        check(&[edge.as_slice(), &[34, 58]].concat(), 0, (1, 0));
        check(&[edge.as_slice(), &[92, 34, 58]].concat(), 0, (0, 1));
        check(&[34, 92], 0, (2, 0));
        check(&[58; 64], 0, (0, 64));
        check(&[58; 159], 0, (0, 159));
        check(&[58; 64], 1, (1, 0));
        check(&[58; 64], 2, (1, 0));
        check(&[92, 34, 58], 0, (1, 0));
        let mut run = vec![34];
        run.extend([92; 63]);
        run.extend([34, 58]);
        check(&run, 0, (1, 0));
        run[63] = b'x';
        check(&run, 0, (0, 1));
        for s in 0..=2 {
            check(&[92; 64], s, (s, 0));
        }
        run[1..63].fill(b'x');
        run[63] = 92;
        check(&run[..64], 0, (2, 0));
        check(&[b'x'; 64], 2, (1, 0));
        check(&[], 2, (2, 0));
        let mut first = [0; 64];
        first[0] = 34;
        first[1] = 58;
        check(&first, 2, (1, 0));
        check(&first, 1, (0, 1));
    }
}
