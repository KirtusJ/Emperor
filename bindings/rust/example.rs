//! Trusted desktop integration test. Supply the local Splendida executable.
//! No source translation, executable memory, linking or calls into a proposal.
mod desktop;
use desktop::{Checker, Error};
use std::error::Error as StdError;

fn main() -> Result<(), Box<dyn StdError>> {
    let exe = std::env::args_os()
        .nth(1)
        .ok_or("pass a trusted absolute checker path")?;
    let checker = Checker::new(exe)?;
    let source = include_bytes!("../../languages/x86-64/borrow.bin");
    let mut editor = *source;
    let proof = checker.verify(10, &editor)?;
    editor[2] = 12;
    assert_eq!(proof.limit(), 10);
    assert_eq!(proof.native(), source);
    assert_ne!(proof.native(), editor);
    assert!(matches!(
        checker.verify(10, &editor),
        Err(Error::Mismatch {
            x: 11,
            actual: true,
            expected: false
        })
    ));
    assert!(matches!(
        checker.verify(11, source),
        Err(Error::Mismatch {
            x: 11,
            actual: false,
            expected: true
        })
    ));
    assert!(matches!(
        checker.verify(10, &[0; 10]),
        Err(Error::InvalidLength(10))
    ));
    assert!(matches!(checker.verify(10, &[0; 9]), Err(Error::Outside)));
    let special = [
        0x31, 0xc0, 0x81, 0xff, 0, 10, 13, 26, 0x0f, 0x96, 0xc0, 0xc3,
    ];
    assert_eq!(checker.verify(0x1a0d_0a00, &special)?.native(), special);
    println!(
        "SP01 snapshot, changed source, changed limit, length, grammar and binary pipe passed"
    );
    Ok(())
}
