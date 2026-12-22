//! Count Unicode scalar values with replacement, including a leading BOM.
//! Input is standard input, output is one count after a successful EOF.
//! This evidence-first driver repeats the table, unlike the bare benchmark.
pub mod contract;
pub mod fixed;
use splendida::fold::{
    self,
    stream::{Request, Stream},
    Abi::{self, SystemV, Windows},
    Checked,
    Profile::Er01,
};
use std::io::{self, Read, Write};

const TABLE: &[u8] = include_bytes!("scalars.ft01");

fn verified(abi: Abi) -> Checked<'static> {
    let (a, raw, proof): (_, _, &[u8]) = match abi {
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
    emperor_fold::register::check(a, raw).expect("static profile");
    fold::check_profile(Er01, abi, raw, TABLE, proof).expect("full state agreement")
}

fn dispatch(req: Request<'_>) -> Option<u64> {
    if req.profile != Er01 || req.seed >= contract::STATES as u8 {
        return None;
    }
    match req.abi {
        Windows if core::ptr::eq(req.image, fixed::win::image()?) => {
            Some(fixed::windows(req.input, req.seed))
        }
        SystemV if core::ptr::eq(req.image, fixed::system::image()?) => {
            Some(fixed::sysv(req.input, req.seed))
        }
        _ => None,
    }
}

fn count(mut source: impl Read, mut sink: impl Write) -> io::Result<()> {
    assert_eq!(contract::table(), TABLE);
    let pair = [verified(Windows), verified(SystemV)];
    let mut cursor = Stream::new(&pair[0]).expect("read policy");
    let mut buffer = [0u8; 16384];
    let mut index = usize::from(!cfg!(windows));
    loop {
        let n = match source.read(&mut buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => other?,
        };
        if n == 0 {
            break;
        }
        cursor
            .check(&pair[index], cursor.offset(), &buffer[..n], dispatch)
            .map_err(|_| io::Error::other("static counter disagreed or stream is too long"))?;
        index ^= 1;
    }
    writeln!(sink, "{}", cursor.events())?;
    sink.flush()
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
    use splendida::fold::stream::Failure;

    #[test]
    fn dispatch_requires_the_linked_image() {
        for code in [verified(Windows), verified(SystemV)] {
            leaf_request::reject_copy(code, dispatch);
        }
    }

    fn expected(b: &[u8]) -> u64 {
        String::from_utf8_lossy(b).chars().count() as u64
    }

    #[test]
    fn all_unicode_scalars_including_prefixes() {
        let mut buf = [0; 4];
        let mut n = 0;
        for c in (0..=0x10ffff).filter_map(char::from_u32) {
            let bytes = c.encode_utf8(&mut buf).as_bytes();
            for end in 1..=bytes.len() {
                let prefix = &bytes[..end];
                let a = contract::scan(prefix, 0);
                assert_eq!(fixed::sysv(prefix, 0), a);
                assert_eq!(fixed::windows(prefix, 0), a);
                assert_eq!(u64::from(a as u32), 1);
            }
            n += 1;
        }
        assert_eq!(n, 1_112_064)
    }

    #[test]
    fn all_pairs_all_seeds() {
        for word in 0..=u16::MAX {
            let input = word.to_be_bytes();
            for s in 0..contract::STATES as u8 {
                let a = contract::scan(&input, s);
                assert_eq!(fixed::windows(&input, s), a);
                assert_eq!(fixed::sysv(&input, s), a);
                if s == 0 {
                    assert_eq!(u64::from(a as u32), expected(&input))
                }
            }
        }
    }

    #[test]
    fn two_continuations_separate_eight_live_states() {
        let first = [0x41, 0xc2, 0xe1, 0xf1, 0xe0, 0xed, 0xf0, 0xf4];
        let mut seen = [false; 16];
        for (s, x) in first.into_iter().enumerate() {
            assert_eq!(expected(&[x]), 1);
            assert_eq!(fixed::sysv(&[x], 0), 1 | (s as u64) << 32);
            let residual = |b| expected(&[x, b, 128, 128]) - 1;
            let i = (4 * residual(128) + residual(160)) as usize;
            assert!(!seen[i]);
            seen[i] = true;
        }
    }

    #[test]
    fn switch_at_every_cut() {
        let pair = [verified(Windows), verified(SystemV)];
        let data = &[
            0xef, 0xbb, 0xbf, 0xf0, 0x90, 0x80, 0x80, 0xf4, 0x90, 0xc2, 0xe0, 0x9f, 0xed, 0xa0,
            0xe1, 0x80,
        ];
        let want = expected(data);
        for parts in 0..(1u32 << (data.len() - 1)) {
            let mut stream = Stream::new(&pair[0]).unwrap();
            let mut j = 0;
            let mut start = 0;
            for end in 1..=data.len() {
                if end == data.len() || parts & (1 << (end - 1)) != 0 {
                    stream
                        .check(&pair[j], start as u64, &data[start..end], dispatch)
                        .unwrap();
                    start = end;
                    j ^= 1;
                }
            }
            assert_eq!(stream.offset(), data.len() as u64);
            assert_eq!(stream.events(), want);
            assert_eq!(stream.state(), 1);
        }
    }

    #[test]
    fn false_report_while_partial() {
        let pair = [verified(Windows), verified(SystemV)];
        let mut cursor = Stream::new(&pair[0]).unwrap();
        cursor.check(&pair[0], 0, &[0xf0], dispatch).unwrap();
        assert_eq!(
            cursor.check(&pair[1], 1, &[0x90], |_| Some(0)),
            Err(Failure::Disagreement)
        );
        assert_eq!(
            (cursor.state(), cursor.offset(), cursor.events()),
            (6, 1, 1)
        );
        cursor.check(&pair[1], 1, &[], dispatch).unwrap();
        cursor
            .check(&pair[0], 1, &[0x90, 0x80, 0x80], dispatch)
            .unwrap();
        assert_eq!(
            (cursor.state(), cursor.offset(), cursor.events()),
            (0, 4, 1)
        );
    }

    #[test]
    fn unfinished_read_publishes_nothing() {
        struct Interrupted(u8);
        impl Read for Interrupted {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => Err(io::ErrorKind::Interrupted.into()),
                    2 => {
                        b[0] = b'a';
                        Ok(1)
                    }
                    _ => Err(io::Error::other("disconnected")),
                }
            }
        }
        let mut sink = vec![];
        assert!(count(Interrupted(0), &mut sink).is_err());
        assert!(sink.is_empty());
        count(&b"\xef\xbb\xbf\xef\xff\xfe\xc3"[..], &mut sink).unwrap();
        assert_eq!(sink, b"5\n");
    }
}
