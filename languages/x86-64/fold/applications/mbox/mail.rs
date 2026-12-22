//! Candidate mbox separators on binary stdin. No mailbox parsing.
//! No loading or dispatching of executable bytes from files.
mod fixed;
use splendida::fold::{
    self,
    stream::{Request, Stream},
    Abi::{SystemV, Windows},
    Checked,
    Profile::Er01,
};
use std::io::{self, Read, Write};

const POLICY: &[u8] = include_bytes!("starts.ft01");

fn pair() -> [Checked<'static>; 2] {
    [Windows, SystemV].map(|abi| {
        let (a, raw, map): (_, _, &[u8]) = match abi {
            Windows => (
                emperor_fold::Abi::Windows,
                fixed::win::image().expect("linked Windows counter"),
                include_bytes!("windows.sf01"),
            ),
            SystemV => (
                emperor_fold::Abi::SystemV,
                fixed::system::image().expect("linked System V counter"),
                include_bytes!("sysv.sf01"),
            ),
        };
        emperor_fold::register::check(a, raw).expect("static types");
        let checked = fold::check_profile(Er01, abi, raw, POLICY, map).expect("receiver table");
        for (s, x) in fixed::SEEDS.into_iter().enumerate() {
            assert_eq!(checked.encode(s as u8), Some(x));
        }
        checked
    })
}

fn dispatch(r: Request<'_>) -> Option<u64> {
    if r.profile != Er01 {
        return None;
    }
    match r.abi {
        Windows if core::ptr::eq(r.image, fixed::win::image()?) => {
            fixed::call(true, r.input, r.seed)
        }
        SystemV if core::ptr::eq(r.image, fixed::system::image()?) => {
            fixed::call(false, r.input, r.seed)
        }
        _ => None,
    }
}

fn count(mut input: impl Read, mut output: impl Write) -> io::Result<()> {
    let impls = pair();
    let mut stream = Stream::new(&impls[0]).expect("policy");
    let mut data = [0; 8191];
    let local = &impls[usize::from(!cfg!(windows))];
    loop {
        let n = match input.read(&mut data) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            x => x?,
        };
        if n == 0 {
            break;
        }
        stream
            .check(local, stream.offset(), &data[..n], dispatch)
            .map_err(|_| io::Error::other("inconsistent result or offset"))?;
    }
    writeln!(output, "{}", stream.events())?;
    output.flush()
}

#[cfg(not(test))]
fn main() -> io::Result<()> {
    if std::env::args_os().len() != 1 {
        return Err(io::Error::other("expected standard input"));
    }
    count(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
#[path = "../leaf_request.rs"]
mod leaf_request;

#[cfg(test)]
mod tests {
    use super::*;
    use fixed::SEEDS;

    #[test]
    fn dispatch_requires_the_linked_image() {
        for code in pair() {
            leaf_request::reject_copy(code, dispatch);
        }
    }

    const TAG: &[u8] = b"From ";

    fn step(n: usize, x: u8) -> (usize, bool) {
        if x == b'\n' {
            (0, false)
        } else if TAG.get(n) == Some(&x) {
            (n + 1, n == 4)
        } else {
            (5, false)
        }
    }
    fn expected(data: &[u8]) -> u64 {
        data.split(|&x| x == b'\n')
            .filter(|line| line.starts_with(TAG))
            .count() as u64
    }
    #[test]
    fn table_and_steps() {
        let mut t = b"FT01\x05".to_vec();
        let _ = pair();
        for (n, seed) in SEEDS.into_iter().enumerate() {
            for x in 0..=255 {
                let (next, bit) = step(n, x);
                if x == 255 || step(n, x + 1) != (next, bit) {
                    t.extend_from_slice(&[x, next as u8, bit as u8]);
                }
                for win in [false, true] {
                    assert_eq!(
                        fixed::call(win, &[x], seed),
                        Some((u64::from(SEEDS[next]) << 32) | u64::from(bit))
                    )
                }
            }
        }
        assert_eq!(t, POLICY);
    }

    #[test]
    fn first_candidate_bad_nibbles() {
        // Restore the first failed draft, as inert data only.
        for (abi, a, good, map) in [
            (
                Windows,
                emperor_fold::Abi::Windows,
                fixed::win::image().expect("linked Windows counter"),
                include_bytes!("windows.sf01"),
            ),
            (
                SystemV,
                emperor_fold::Abi::SystemV,
                fixed::system::image().expect("linked System V counter"),
                include_bytes!("sysv.sf01"),
            ),
        ] {
            let mut raw = good.to_vec();
            let pos = raw
                .windows(4)
                .position(|w| w == [0x37, 0x52, 0x74, 0])
                .unwrap();
            raw[pos + 1] = 0x25;
            let bad = emperor_fold::register::check(a, &raw).unwrap();
            let mut y = 0;
            let mut n = 0;
            for &x in b"Frm " {
                let (next, bit) = bad.step(y, x);
                y = next;
                n += u8::from(bit);
            }
            assert_eq!(n, 1);
            assert_eq!(expected(b"Frm "), 0);
            assert!(matches!(
                fold::check_profile(Er01, abi, &raw, POLICY, map),
                Err(fold::Error::Step {
                    state: 1,
                    byte: b'r',
                    expected: fold::Transition {
                        next: 2,
                        event: false
                    },
                    actual: fold::Transition {
                        next: 5,
                        event: false
                    }
                })
            ));
            // Search first allows a different encoding for the state after Fr.
            assert!(matches!(
                fold::prove_profile(Er01, abi, &raw, POLICY),
                Err(fold::Error::Step {
                    state: 2,
                    byte: b'm',
                    ..
                })
            ));
        }
    }
    #[test]
    fn all_splits() {
        let pair = pair();
        for data in [
            b"note\nFrom sender\n".as_slice(),
            b"not\neFrom sender\n",
            b"",
            b"From \nFrom ",
            b"From\n From \n>From \nFrom\t",
            b"\rFrom \nFrom \0\r\nFrom",
            b"From \nFrom \nFrom \nFr\nFrom \0\n\xef\xbb\xbfFrom x",
            b"\nFrm ",
        ] {
            let want = expected(data);
            for i in 0..=data.len() {
                for j in i..=data.len() {
                    for mask in 0..8 {
                        let mut stream = Stream::new(&pair[0]).unwrap();
                        for (k, p) in [&data[..i], &data[i..j], &data[j..]]
                            .into_iter()
                            .enumerate()
                        {
                            stream
                                .check(&pair[(mask >> k) & 1], stream.offset(), p, dispatch)
                                .unwrap();
                        }
                        assert_eq!(stream.events(), want)
                    }
                }
            }
        }
    }
    #[test]
    fn long_partial_lines() {
        let mut input = b"From ".to_vec();
        input.extend(vec![0; 8191 * 9 - 9]);
        input.extend_from_slice(b"\nFrom \r\n");
        input.extend(b"From \n>From \n".repeat(16384));
        let mut result = vec![];
        count(input.as_slice(), &mut result).unwrap();
        assert_eq!(result, format!("{}\n", expected(&input)).as_bytes());
    }
}
