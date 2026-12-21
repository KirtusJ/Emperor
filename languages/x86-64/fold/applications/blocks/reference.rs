/// Reference. Low 32 bits count completed `/*...*/` spans.
/// Bits 32..39 give the final abstract state.
#[inline(never)]
pub fn plain(input: &[u8], seed: u8) -> u64 {
    assert!(input.len() <= u32::MAX as usize);
    assert!(seed < 4, "seed must be 0..=3");
    let mut state = seed;
    let mut count: u32 = 0;
    for &b in input {
        state = match (state, b) {
            (0 | 1, b'/') => 1,
            (1, b'*') => 2,
            (0 | 1, _) => 0,
            (3, b'/') => {
                count += 1;
                0
            }
            (_, b'*') => 3,
            _ => 2,
        };
    }
    (u64::from(state) << 32) | u64::from(count)
}

/// First index >= `from` where `a, b` occur adjacently.
fn find_pair(h: &[u8], from: usize, a: u8, b: u8) -> Option<usize> {
    h[from..]
        .windows(2)
        .position(|w| w[0] == a && w[1] == b)
        .map(|i| i + from)
}

/// Alternate semantics using alternating leftmost-delimiter search, no per-byte
/// state table. The seed is resolved against the first byte only; the final
/// state is derived from the unconsumed tail.
pub fn check(input: &[u8], seed: u8) -> u64 {
    assert!(input.len() <= u32::MAX as usize);
    assert!(seed < 4, "seed must be 0..=3");
    let n = input.len();
    if n == 0 {
        return u64::from(seed) << 32;
    }
    let mut count: u32 = 0;
    let mut pos = 0usize; // first index available for a new delimiter
    let mut inside = match seed {
        0 => false,
        1 if input[0] == b'*' => {
            pos = 1; // pending '/' + '*' opens
            true
        }
        1 => false,
        2 => true,
        _ if input[0] == b'/' => {
            count = 1; // pending '*' + '/' closes
            pos = 1;
            false
        }
        _ => true,
    };
    loop {
        let (a, b) = if inside { (b'*', b'/') } else { (b'/', b'*') };
        match find_pair(input, pos, a, b) {
            Some(i) => {
                if inside {
                    count += 1;
                }
                pos = i + 2;
                inside = !inside;
            }
            None => {
                // A trailing half-delimiter counts only if it lies in the
                // tail, i.e. was not already used by a delimiter.
                let half = pos < n && input[n - 1] == a;
                let state = match (inside, half) {
                    (false, false) => 0u64,
                    (false, true) => 1,
                    (true, false) => 2,
                    (true, true) => 3,
                };
                return (state << 32) | u64::from(count);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn r(state: u64, count: u64) -> u64 {
        (state << 32) | count
    }

    #[test]
    fn examples() {
        assert_eq!(plain(b"/*/", 0), r(2, 0));
        assert_eq!(plain(b"/**/", 0), r(0, 1));
        assert_eq!(plain(b"//*/*/", 0), r(0, 1));
        for s in 0..4u8 {
            assert_eq!(plain(b"", s), r(u64::from(s), 0));
        }
    }

    /// All strings over {'/', '*', 'x'} up to length 11, all four seeds.
    #[test]
    fn exhaustive_small() {
        const A: [u8; 3] = [b'/', b'*', b'x'];
        let mut buf = [0u8; 11];
        for len in 0..=buf.len() {
            for mut k in 0..3usize.pow(len as u32) {
                for slot in &mut buf[..len] {
                    *slot = A[k % 3];
                    k /= 3;
                }
                for s in 0..4u8 {
                    assert_eq!(
                        plain(&buf[..len], s),
                        check(&buf[..len], s),
                        "{:?} seed {s}",
                        &buf[..len]
                    );
                }
            }
        }
    }
}
