//! Recheck reductions before invoking an immutable ER01 leaf.
//! Each call preserves the entire logical state and consumes the entire input.
use crate::{
    linked::Entry,
    masks::{self, Wide, SPECIAL},
};
use splendida::fold::runs::Triplet;

pub const CAP: usize = 16 * 1024;

pub struct Reader {
    leaf: Entry,
    guard: Triplet<'static>,
    producer: Option<Wide>,
}

impl Reader {
    pub fn new() -> Option<Self> {
        let leaf = Entry::native()?;
        let guard = Triplet::derive(leaf.proof().table(), SPECIAL).ok()?;
        Some(Self {
            leaf,
            guard,
            producer: Wide::detect(),
        })
    }
    pub fn direct(&self, seed: u8, input: &[u8]) -> Option<(u8, u32)> {
        let (s, n) = self.leaf.resume(input, seed)?;
        (n as usize <= input.len()).then_some((s, n))
    }
    pub fn count(&self, seed: u8, input: &[u8], scratch: &mut [u8; CAP]) -> Option<(u8, u32)> {
        self.run::<true>(seed, input, scratch)
    }
    /// Both methods use the same producer. Each verifier reclassifies
    /// from the source and sees the actual bytes that will be consumed.
    pub fn run<const WORD: bool>(
        &self,
        seed: u8,
        input: &[u8],
        scratch: &mut [u8; CAP],
    ) -> Option<(u8, u32)> {
        self.run_with::<WORD>(seed, input, scratch, propose)
    }

    // Private seam for refusal tests. A producer can only see the current
    // block and one unused output window, never earlier approved bytes.
    fn run_with<const WORD: bool>(
        &self,
        mut seed: u8,
        input: &[u8],
        scratch: &mut [u8; CAP],
        mut producer: impl FnMut(Option<Wide>, &[u8; 64], &mut [u8; 64]) -> Option<usize>,
    ) -> Option<(u8, u32)> {
        u32::try_from(input.len()).ok()?;
        self.leaf.proof().encode(seed)?;
        let mut count = 0u32;
        for chunk in input.chunks(CAP) {
            let (blocks, tail) = chunk.as_chunks::<64>();
            let mut pos = 0;
            for block in blocks {
                let window = scratch.get_mut(pos..)?.first_chunk_mut::<64>()?;
                let length = producer(self.producer, block, window)?;
                let candidate = window.get(..length)?;
                if !self.approve::<WORD>(block, candidate) {
                    return None;
                }
                pos += length;
            }
            // The untouched tail is a separate, identity segment.
            let n = pos + tail.len();
            scratch[pos..n].copy_from_slice(tail);
            let (next, delta) = self.direct(seed, &scratch[..n])?;
            count = count.checked_add(delta)?;
            seed = next;
        }
        Some((seed, count))
    }

    #[inline]
    fn approve<const WORD: bool>(&self, original: &[u8; 64], candidate: &[u8]) -> bool {
        if WORD {
            self.guard.check(original, candidate)
        } else {
            self.guard.law().check(original, candidate)
        }
    }
}

// This writes exclusively into the unused suffix of the scratch space.
// Length comes from actual stores. No classifier result is given to the checker.
#[inline(never)]
fn propose(wide: Option<Wide>, block: &[u8; 64], out: &mut [u8; 64]) -> Option<usize> {
    let mut bits = match wide {
        Some(w) => w.marks(block),
        None => masks::basic(block),
    }
    .retain();
    if bits.count_ones() > 32 {
        *out = *block;
        return Some(64);
    }
    let mut n = 0;
    while bits != 0 {
        out[n] = block[bits.trailing_zeros() as usize];
        bits &= bits - 1;
        n += 1;
    }
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuse_wrong_candidate_before_publishing_any_count() {
        let r = Reader::new().unwrap();
        let mut scratch = [0u8; CAP];
        let mut data = vec![b'a'; 2 * CAP + 64];
        for x in data.chunks_exact_mut(64) {
            x[61..].copy_from_slice(&[34, 92, 34]);
        }
        for seed in 0..=2 {
            let expected = masks::scalar(seed, &data);
            for at in [0, CAP / 64 - 1, CAP / 64, 2 * CAP / 64] {
                for mode in 0..5 {
                    let mut visits = 0;
                    let mut run = |w, block: &[u8; 64], out: &mut [u8; 64]| {
                        let n = propose(w, block, out)?;
                        visits += 1;
                        if visits - 1 == at {
                            assert_eq!(n, 4);
                            match mode {
                                0 => {}
                                1 => out.swap(1, 2), // Same length, multiset and local count.
                                2 => return Some(usize::MAX),
                                3 => return Some(n - 1),
                                _ => out[0] ^= 1, // Both bytes ordinary. Still not the exact reduction.
                            }
                        }
                        Some(n)
                    };
                    let got = r.run_with::<true>(seed, &data, &mut scratch, &mut run);
                    if mode == 0 {
                        assert_eq!(got, Some(expected));
                        assert_eq!(visits, data.len() / 64);
                    } else {
                        assert_eq!(got, None);
                        assert_eq!(visits, at + 1);
                    }
                }
            }
        }
    }

    #[test]
    fn proposal_rejection_and_carry() {
        let mut r = Reader::new().unwrap();
        let mut a = [b'.'; 64];
        a[0] = b'a';
        a[7] = 34;
        a[8] = b'b';
        a[63] = 58;
        for detector in [r.producer, None] {
            r.producer = detector;
            let mut tmp = [0; CAP];
            let used = propose(detector, &a, tmp.first_chunk_mut::<64>().unwrap()).unwrap();
            assert_eq!(used, 4);
            assert!(r.approve::<true>(&a, &tmp[..used]));
            for i in 0..used {
                tmp[i] ^= 1;
                assert!(!r.approve::<true>(&a, &tmp[..used]));
                tmp[i] ^= 1;
            }
            assert!(!r.approve::<true>(&a, b"a\":"));
            assert!(r.count(3, &[], &mut tmp).is_none());
            assert!(r.count(255, &a, &mut tmp).is_none());
            let mut data = vec![b'x'; CAP * 2 + 65];
            data[CAP - 2] = 34;
            data[CAP - 1] = 92;
            data[CAP] = 34;
            data[CAP + 1] = 58;
            data[2 * CAP] = 34;
            data[2 * CAP + 1] = 58;
            for state in 0..=2 {
                for len in [
                    0,
                    1,
                    63,
                    64,
                    65,
                    CAP - 1,
                    CAP,
                    CAP + 1,
                    2 * CAP + 2,
                    data.len(),
                ] {
                    let input = &data[..len];
                    let want = masks::scalar(state, input);
                    assert_eq!(r.count(state, input, &mut tmp), Some(want));
                    assert_eq!(r.run::<false>(state, input, &mut tmp), Some(want));
                }
            }
        }
    }
}
