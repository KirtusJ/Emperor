//! Stream a fixed, reviewed EF01 counter from a Rust application.
//! No request files, executable mappings or calls through user data.
//! The Windows and System V bodies below are literal test fixtures.

#[cfg(not(all(
    target_arch = "x86_64",
    any(target_os = "windows", target_os = "linux")
)))]
compile_error!("this binding is for Windows x64 and System V AMD64 Linux");

#[cfg(target_os = "windows")]
core::arch::global_asm!(
    ".text",
    ".globl ef01_fixed_pair",
    "ef01_fixed_pair:",
    ".byte 0x45,0x0f,0xb6,0xd0",
    ".byte 0x31,0xc0,0x45,0x31,0xc9,0x41,0x39,0xd1,0x73,0x26",
    ".byte 0x46,0x0f,0xb6,0x04,0x09",
    ".byte 0x45,0x89,0xc3,0x41,0x80,0xfb,0x0a,0x41,0x0f,0x94,0xc3",
    ".byte 0x45,0x21,0xd3,0x44,0x01,0xd8,0x41,0x80,0xf8,0x0d,0x41,0x0f,0x94,0xc2",
    ".byte 0x41,0xff,0xc1,0x41,0x39,0xd1,0x72,0xda",
    ".byte 0x49,0xc1,0xe2,0x20,0x4c,0x09,0xd0,0xc3",
);
#[cfg(target_os = "linux")]
core::arch::global_asm!(
    ".text",
    ".globl ef01_fixed_pair",
    ".hidden ef01_fixed_pair",
    ".type ef01_fixed_pair,@function",
    "ef01_fixed_pair:",
    ".byte 0x48,0x89,0xf9,0x44,0x0f,0xb6,0xd2,0x89,0xf2",
    ".byte 0x31,0xc0,0x45,0x31,0xc9,0x41,0x39,0xd1,0x73,0x26",
    ".byte 0x46,0x0f,0xb6,0x04,0x09",
    ".byte 0x45,0x89,0xc3,0x41,0x80,0xfb,0x0a,0x41,0x0f,0x94,0xc3",
    ".byte 0x45,0x21,0xd3,0x44,0x01,0xd8,0x41,0x80,0xf8,0x0d,0x41,0x0f,0x94,0xc2",
    ".byte 0x41,0xff,0xc1,0x41,0x39,0xd1,0x72,0xda",
    ".byte 0x49,0xc1,0xe2,0x20,0x4c,0x09,0xd0,0xc3",
    ".size ef01_fixed_pair,.-ef01_fixed_pair",
);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Idle = 0,
    AfterCr = 1,
} // only seeds 0/1 are representable

mod ffi {
    unsafe extern "C" {
        pub fn ef01_fixed_pair(p: *const u8, n: u32, initial: u8) -> u64;
    }
}

pub const MAX_CHUNK: usize = u32::MAX as usize;

/// Lengths of successive chunks; pure arithmetic, shared by production and tests.
fn chunk_lens(mut rem: usize, max: usize) -> impl Iterator<Item = usize> {
    assert!(max > 0);
    std::iter::from_fn(move || {
        if rem == 0 {
            return None;
        }
        let n = rem.min(max);
        rem -= n;
        Some(n)
    })
}

/// Decode and check one return value against what the caller can verify cheaply.
fn decode(r: u64, chunk: &[u8], seed: Phase) -> (u32, Phase) {
    let (count, ph) = (r as u32, (r >> 32) as u8);
    let last_cr = (chunk.last() == Some(&b'\r')) as u8;
    let bound = (chunk.len() as u64 + seed as u64) / 2;
    assert!(
        r >> 40 == 0 && ph == last_cr && count as u64 <= bound,
        "ef01_fixed_pair contract violated"
    );
    (count, if ph == 1 { Phase::AfterCr } else { Phase::Idle })
}

fn call_fixed(chunk: &[u8], seed: Phase) -> (u32, Phase) {
    assert!(!chunk.is_empty() && chunk.len() <= MAX_CHUNK);
    // SAFETY: pointer/length come from a live &[u8]; n fits u32; seed is 0 or 1;
    // the immutable, reviewed leaf above reads only p[0..n] and the
    // return address, preserves the required registers and never stores.
    let r = unsafe { ffi::ef01_fixed_pair(chunk.as_ptr(), chunk.len() as u32, seed as u8) };
    decode(r, chunk, seed)
}

fn drive<K>(mut data: &[u8], max: usize, mut phase: Phase, mut kernel: K) -> (u64, Phase)
where
    K: FnMut(&[u8], Phase) -> (u32, Phase),
{
    let mut total = 0u64;
    for n in chunk_lens(data.len(), max) {
        let (head, tail) = data.split_at(n);
        let (c, p) = kernel(head, phase);
        total += c as u64; // cannot overflow: at most len/2 + 1 pairs
        phase = p;
        data = tail;
    }
    (total, phase) // empty input: zero calls, phase preserved
}

pub fn count_crlf_from(data: &[u8], phase: Phase) -> (u64, Phase) {
    drive(data, MAX_CHUNK, phase, call_fixed)
}

#[derive(Default, Debug, Clone, Copy)]
pub struct CrlfCounter {
    total: u64,
    phase: Phase,
}
impl CrlfCounter {
    pub fn update(&mut self, data: &[u8]) -> Option<()> {
        let (c, p) = count_crlf_from(data, self.phase);
        self.total = self.total.checked_add(c)?;
        self.phase = p;
        Some(())
    }
    pub fn finish(self) -> (u64, Phase) {
        (self.total, self.phase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(data: &[u8], seed: Phase) -> (u32, Phase) {
        let (mut prev_cr, mut c) = (seed == Phase::AfterCr, 0u32);
        for &b in data {
            c += (prev_cr && b == b'\n') as u32;
            prev_cr = b == b'\r';
        }
        (c, if prev_cr { Phase::AfterCr } else { Phase::Idle })
    }

    #[test]
    fn total_overflow_preserves_both_fields() {
        let mut counter = CrlfCounter {
            total: u64::MAX,
            phase: Phase::AfterCr,
        };
        assert_eq!(counter.update(b"\n"), None);
        assert_eq!(counter.finish(), (u64::MAX, Phase::AfterCr));
    }

    #[test]
    fn every_pair_at_a_chunk_boundary() {
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                let mut c = CrlfCounter::default();
                c.update(&[a]).unwrap();
                c.update(&[]).unwrap();
                c.update(&[b]).unwrap();
                let (n, ph) = reference(&[a, b], Phase::Idle);
                assert_eq!(c.finish(), (u64::from(n), ph));
            }
        }
    }

    const TRICKY: &[u8] = b"\n\r\n\r\r\n\n\rx\r\n\r";

    #[test] // split logic, no FFI: every chunk size, both seeds
    fn splitting_matches_unsplit() {
        for seed in [Phase::Idle, Phase::AfterCr] {
            let (c, p) = reference(TRICKY, seed);
            for max in 1..=TRICKY.len() + 1 {
                assert_eq!(
                    drive(TRICKY, max, seed, reference),
                    (c as u64, p),
                    "max={max}"
                );
            }
            assert_eq!(drive(&[], 4, seed, reference), (0, seed));
        }
    }

    #[test] // >u32::MAX plan with the production constant, no allocation
    fn plan_beyond_u32() {
        let total = 5 * (1usize << 32) + 7;
        let lens: Vec<usize> = chunk_lens(total, MAX_CHUNK).collect();
        assert_eq!(lens.len(), 6);
        assert!(lens.iter().all(|&n| n > 0 && n <= MAX_CHUNK));
        assert_eq!(lens.iter().sum::<usize>(), total);
        assert_eq!(lens[5], 12); // 5*2^32 + 7 - 5*(2^32 - 1)
        assert_eq!(chunk_lens(MAX_CHUNK, MAX_CHUNK).count(), 1);
        assert_eq!(
            chunk_lens(MAX_CHUNK + 1, MAX_CHUNK).collect::<Vec<_>>(),
            [MAX_CHUNK, 1]
        );
    }

    #[test] // real symbol, forced small chunks so boundary pairs hit the carry
    fn fixed_matches_reference_when_split() {
        for seed in [Phase::Idle, Phase::AfterCr] {
            let (c, p) = reference(TRICKY, seed);
            for max in 1..=TRICKY.len() {
                assert_eq!(drive(TRICKY, max, seed, call_fixed), (c as u64, p));
            }
            assert_eq!(count_crlf_from(TRICKY, seed), (c as u64, p));
        }
    }
}
