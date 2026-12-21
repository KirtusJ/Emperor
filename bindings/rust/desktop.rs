//! SP01 desktop consumer. Compile with `rustc --edition=2021 --test desktop.rs`.
//! The receiver supplies both the trusted checker and its own inclusive u32 limit.
//! Only the checker runs. The proposal is data for the SysV AMD64 EDI/EAX profile.
//! A matching echo binds the reply to the request. An impostor can echo anything,
//! so keep the executable, its libraries and the launch environment trusted.
#![forbid(unsafe_code)]

use std::fmt;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

pub struct Checker(PathBuf);

/// Owns the exact request submitted on this call. Pass this value downstream
/// instead of a success flag paired with a mutable editor buffer or a filename.
#[derive(Debug)]
pub struct Verified(Box<[u8]>);

impl Verified {
    pub fn limit(&self) -> u32 {
        u32::from_le_bytes(self.0[4..8].try_into().unwrap())
    }

    pub fn native(&self) -> &[u8] {
        &self.0[8..]
    }
}

#[derive(Debug)]
pub enum Error {
    InvalidChecker,
    InvalidLength(usize),
    Io(io::Error),
    TimedOut,
    Mismatch {
        x: u32,
        actual: bool,
        expected: bool,
    },
    Outside,
    NotVerified(Option<i32>),
    WrongReply,
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChecker => {
                write!(f, "expected an absolute path to the checker executable")
            }
            Self::InvalidLength(n) => {
                write!(f, "expected 8, 9, 11 or 12 native bytes, received {n}")
            }
            Self::Io(e) => write!(f, "checker I/O failed ({e})"),
            Self::TimedOut => write!(f, "checker timed out"),
            Self::Mismatch {
                x,
                actual,
                expected,
            } => write!(
                f,
                "at input {x} the result is {actual}, expected {expected}"
            ),
            Self::Outside => write!(f, "unsupported encoding"),
            Self::NotVerified(code) => write!(f, "checker failed (exit code {code:?})"),
            Self::WrongReply => write!(f, "checker did not return the exact request"),
        }
    }
}

impl std::error::Error for Error {}

impl Checker {
    /// Configure once from the trusted installation, never from a proposal.
    pub fn new(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        if !path.is_absolute() {
            return Err(Error::InvalidChecker);
        }
        let exe = path.canonicalize()?;
        #[cfg(windows)]
        if !exe
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            return Err(Error::InvalidChecker);
        }
        if !exe.is_file() {
            return Err(Error::InvalidChecker);
        }
        Ok(Self(exe))
    }

    /// Synchronous. Call on a worker thread and display the returned snapshot.
    pub fn verify(&self, limit: u32, native: &[u8]) -> Result<Verified, Error> {
        let request = frame(limit, native)?;
        let mut cmd = Command::new(&self.0);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd
            .current_dir(self.0.parent().unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let status = match submit(&mut child, &request) {
            Ok(status) => status,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        bind(request, status.code(), child.stdout.take().unwrap())
    }
}

fn frame(limit: u32, native: &[u8]) -> Result<Box<[u8]>, Error> {
    if !matches!(native.len(), 8 | 9 | 11 | 12) {
        return Err(Error::InvalidLength(native.len()));
    }
    Ok([&b"SP01"[..], &limit.to_le_bytes(), native]
        .concat()
        .into_boxed_slice())
}

// Both directions fit in 20 bytes. Close stdin to signal EOF before waiting.
// The trusted single-process checker must never pass its pipes to descendants.
fn submit(child: &mut Child, request: &[u8]) -> Result<ExitStatus, Error> {
    child.stdin.take().unwrap().write_all(request)?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if start.elapsed() >= Duration::from_secs(10) {
            return Err(Error::TimedOut);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn bind(request: Box<[u8]>, code: Option<i32>, stdout: impl Read) -> Result<Verified, Error> {
    if !matches!(code, Some(0..=2)) {
        return Err(Error::NotVerified(code));
    }
    // Require EOF. A single surplus byte is enough to reject a valid prefix.
    let mut reply = Vec::new();
    stdout
        .take(request.len() as u64 + 1)
        .read_to_end(&mut reply)?;
    match (code, reply.as_slice()) {
        (Some(0), bytes) if bytes == &*request => Ok(Verified(request)),
        (Some(1), &[a, b, c, d, actual, expected]) => {
            let x = u32::from_le_bytes([a, b, c, d]);
            let limit = u32::from_le_bytes(request[4..8].try_into().unwrap());
            let required = x <= limit;
            if expected != u8::from(required) || actual != u8::from(!required) {
                return Err(Error::WrongReply);
            }
            Err(Error::Mismatch {
                x,
                actual: !required,
                expected: required,
            })
        }
        (Some(2), []) => Err(Error::Outside),
        _ => Err(Error::WrongReply),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BORROW: [u8; 8] = [0x83, 0xff, 11, 0x19, 0xc0, 0xf7, 0xd8, 0xc3];

    #[test]
    fn snapshot_survives_editor_changes() {
        let mut editor = BORROW;
        let request = frame(10, &editor).unwrap();
        let reply = [b"SP01\x0a\x00\x00\x00".as_slice(), &BORROW].concat();
        let verified = bind(request, Some(0), &reply[..]).unwrap();
        editor.fill(0);
        assert_eq!(verified.limit(), 10);
        assert_eq!(verified.native(), BORROW);
        assert_ne!(verified.native(), editor);
    }

    #[test]
    fn binary_framing_and_configuration() {
        assert!(matches!(
            Checker::new("checker.exe"),
            Err(Error::InvalidChecker)
        ));
        for n in 0..=21 {
            assert_eq!(
                frame(10, &[0; 21][..n]).is_ok(),
                matches!(n, 8 | 9 | 11 | 12)
            );
        }
        let raw = [
            0x31, 0xc0, 0x81, 0xff, 0, 10, 13, 26, 0x0f, 0x96, 0xc0, 0xc3,
        ];
        let f = frame(0x1a0d_0a00, &raw).unwrap();
        assert_eq!(&f[..8], b"SP01\x00\x0a\x0d\x1a");
        assert_eq!(bind(f.clone(), Some(0), &f[..]).unwrap().native(), raw);
    }

    #[test]
    fn success_requires_exit_zero_and_exact_reply() {
        let f = frame(10, &BORROW).unwrap();
        for code in [None, Some(3), Some(-1)] {
            assert!(matches!(
                bind(f.clone(), code, &f[..]),
                Err(Error::NotVerified(_))
            ));
        }
        for i in 0..f.len() {
            assert!(matches!(
                bind(f.clone(), Some(0), &f[..i]),
                Err(Error::WrongReply)
            ));
            let mut changed = f.clone();
            changed[i] ^= 1;
            assert!(matches!(
                bind(f.clone(), Some(0), &changed[..]),
                Err(Error::WrongReply)
            ));
        }
        let mut surplus = (&f[..]).chain(io::repeat(0));
        assert!(matches!(
            bind(f.clone(), Some(0), &mut surplus),
            Err(Error::WrongReply)
        ));
    }

    #[test]
    fn semantic_errors_need_an_exact_witness() {
        let f = frame(10, &BORROW).unwrap();
        for status in [1, 2] {
            assert!(matches!(
                bind(f.clone(), Some(status), &f[..]),
                Err(Error::WrongReply)
            ));
        }
        for bad in [
            vec![],
            vec![10, 0, 0, 0, 0],
            vec![10, 0, 0, 0, 1, 0],
            vec![10, 0, 0, 0, 1, 1],
            vec![10, 0, 0, 0, 2, 1],
            vec![10, 0, 0, 0, 0, 1, 0],
        ] {
            assert!(matches!(
                bind(f.clone(), Some(1), &bad[..]),
                Err(Error::WrongReply)
            ));
        }
    }

    #[test]
    fn read_error_after_valid_prefix_rejects() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("test read error"))
            }
        }
        let f = frame(10, &BORROW).unwrap();
        assert!(matches!(
            bind(f.clone(), Some(0), (&f[..]).chain(Broken)),
            Err(Error::Io(_))
        ));
    }
}
