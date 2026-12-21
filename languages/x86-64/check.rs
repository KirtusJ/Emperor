//! Complete native encodings of one SysV AMD64 predicate. No executable mapping.
use std::env;
use std::io::{self, Read};
use std::process::ExitCode;

const MAX: usize = 12;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Form {
    SetBelow,
    SetInclusive,
    BorrowNegate,
}

/// The result is 1 exactly for unsigned arguments strictly less than cutoff.
/// 0 denotes the empty set and 2^32 denotes every input.
fn classify(code: &[u8]) -> Option<(Form, u64)> {
    let (cleared, rest) = match code {
        [0x31, 0xc0, tail @ ..] => (true, tail),
        _ => (false, code),
    };
    let (constant, tail) = match rest {
        [0x83, 0xff, byte, tail @ ..] => (*byte as i8 as i32 as u32, tail),
        [0x81, 0xff, a, b, c, d, tail @ ..] => (u32::from_le_bytes([*a, *b, *c, *d]), tail),
        _ => return None,
    };
    let c = u64::from(constant);
    match (cleared, tail) {
        (true, [0x0f, 0x92, 0xc0, 0xc3]) => Some((Form::SetBelow, c)),
        (true, [0x0f, 0x96, 0xc0, 0xc3]) => Some((Form::SetInclusive, c + 1)),
        (false, [0x19, 0xc0, 0xf7, 0xd8, 0xc3]) => Some((Form::BorrowNegate, c)),
        _ => None,
    }
}

/// Compare the exact in-memory object with a receiver-supplied inclusive limit.
pub fn matches(code: &[u8], limit: u32) -> bool {
    matches!(classify(code), Some((_, c)) if c == u64::from(limit) + 1)
}

fn receive(input: impl Read, limit: u32) -> io::Result<bool> {
    let mut data = Vec::with_capacity(MAX + 1);
    input.take((MAX + 1) as u64).read_to_end(&mut data)?;
    Ok(matches(&data, limit))
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let limit = args.next().and_then(|s| {
        let arg = s.to_str()?;
        if arg.len() > 10 || !arg.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        arg.parse::<u32>().ok()
    });
    match (limit, args.next()) {
        (Some(k), None) => match receive(io::stdin().lock(), k) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(e) => {
                eprintln!("input read failed: {e}");
                ExitCode::from(2)
            }
        },
        _ => {
            eprintln!("usage: check DECIMAL_U32 < complete.bin");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    // Independent inverse baseline. Start with a policy and enumerate its
    // permissible encodings instead of decoding a proposed string.
    fn references(k: u32) -> BTreeSet<Vec<u8>> {
        let mut all = BTreeSet::new();
        for inclusive in [true, false] {
            let Some(n) = (if inclusive { Some(k) } else { k.checked_add(1) }) else {
                continue;
            };
            let mut comparisons = vec![[&[0x81, 0xff][..], &n.to_le_bytes()].concat()];
            if n <= 127 || n >= 0xffff_ff80 {
                comparisons.push(vec![0x83, 0xff, n as u8]);
            }
            for cmp in comparisons {
                let op = if inclusive { 0x96 } else { 0x92 };
                all.insert([&[0x31, 0xc0][..], &cmp, &[0x0f, op, 0xc0, 0xc3]].concat());
                if !inclusive {
                    all.insert([&cmp[..], &[0x19, 0xc0, 0xf7, 0xd8, 0xc3]].concat());
                }
            }
        }
        all
    }

    #[test]
    fn new_spelling_and_widths() {
        let raw = include_bytes!("borrow.bin");
        assert_eq!(classify(raw), Some((Form::BorrowNegate, 11)));
        assert!(matches(raw, 10));
        assert_eq!(references(10).len(), 6);
        assert_eq!(references(127).len(), 4);
        assert_eq!(references(128).len(), 3);
        assert_eq!(references(0xffff_ff7f).len(), 5);
        assert_eq!(references(u32::MAX).len(), 2);
        let mut s = *raw;
        for c in 0..=255 {
            s[2] = c;
            let n = if c < 128 {
                c as u64
            } else {
                0xffff_ff00 + c as u64
            };
            assert_eq!(classify(&s), Some((Form::BorrowNegate, n)));
            assert!(!matches(&s, u32::MAX));
            if n > 0 {
                assert!(matches(&s, (n - 1) as u32));
            }
        }
    }

    #[test]
    fn boundary_and_instruction_controls() {
        let mut seq = [0x31, 0xc0, 0x83, 0xff, 10, 0x0f, 0x96, 0xc0, 0xc3];
        for c in [10, 11] {
            for op in [0x92, 0x96, 0x9e] {
                seq[4] = c;
                seq[6] = op;
                assert_eq!(
                    matches(&seq, 10),
                    (c, op) == (10, 0x96) || (c, op) == (11, 0x92)
                );
            }
        }
        for code in [
            &[0x48, 0x83, 0xff, 11, 0x19, 0xc0, 0xf7, 0xd8, 0xc3][..], // RDI
            &[0x83, 0xff, 11, 0x19, 0xc8, 0xf7, 0xd8, 0xc3],           // subtract ECX
            &[0x83, 0xff, 11, 0x31, 0xc0, 0x0f, 0x92, 0xc0, 0xc3],     // flags
            &[0x83, 0xff, 11, 0x0f, 0x92, 0xc0, 0xc3],                 // high EAX
            &[0x83, 0xff, 0, 0x19, 0xc0, 0xf7, 0xd8, 0xc3],            // never true
        ] {
            assert!(!matches(code, 10));
            assert!(!matches(code, u32::MAX));
        }
    }

    #[test]
    fn compare_with_direct_enumeration() {
        let mut counts = [0usize; 3];
        for k in [
            0,
            1,
            10,
            126,
            127,
            128,
            255,
            256,
            0x8000_0000,
            0xff12_c300,
            0xffff_ff7e,
            0xffff_ff7f,
            0xffff_ff80,
            u32::MAX - 1,
            u32::MAX,
        ] {
            let valid = references(k);
            for v in &valid {
                counts[0] += 1;
                assert!(matches(v, k));
                assert!(!matches(v, k ^ 1));
                let mut data = v.clone();
                for (i, &old) in v.iter().enumerate() {
                    assert!(!matches(&data[..i], k));
                    for byte in 0..=255 {
                        if byte == old {
                            continue;
                        }
                        data[i] = byte;
                        assert_eq!(matches(&data, k), valid.contains(&data));
                        counts[1] += 1;
                    }
                    data[i] = old;
                }
                for byte in 0..=255 {
                    data.push(byte);
                    assert!(!matches(&data, k));
                    counts[2] += 1;
                    data.pop();
                }
            }
        }
        eprintln!("references, substitutions, extensions: {counts:?}");
    }

    #[test]
    fn stream_boundaries() {
        use std::io::Cursor;
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("fixture error"))
            }
        }
        let good = include_bytes!("borrow.bin");
        assert!(receive(&good[..], 10).unwrap());
        assert!(receive((&good[..]).chain(Broken), 10).is_err());
        let mut too_long = Cursor::new([0; 500]);
        assert!(!receive(&mut too_long, 10).unwrap());
        assert_eq!(too_long.position(), (MAX + 1) as u64);
    }
}
