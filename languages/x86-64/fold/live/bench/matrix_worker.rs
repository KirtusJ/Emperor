//! Immutable check-on-install host for the matrix experiment. No input
//! chooses an address, path, instruction or executable permission.
mod matrix;
use emperor_live::{Candidate, Error, Profile, Slot, HOST};
use std::io::{self, Read, Write};
use std::sync::OnceLock;
const MAX: usize = 1 << 20;
type Table = [u8; 16];
type Entry = OnceLock<(Table, Vec<u8>)>;
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
fn failed(e: Error) -> io::Error {
    io::Error::other(format!("{e:?}"))
}

// Stable borrowed storage. At most 128 different receiver policies per
// experiment process. The library itself uses no such table registry.
fn policy<'p>(bank: &'p [Entry], target: &Table) -> io::Result<&'p [u8]> {
    for item in bank {
        let (name, data) = item.get_or_init(|| (*target, matrix::policy(target)));
        if name == target {
            return Ok(data);
        }
    }
    Err(invalid())
}

fn main() -> io::Result<()> {
    let mut r = io::stdin().lock();
    let mut w = io::stdout().lock();
    let mut buf = vec![0u8; MAX];
    let bank: [Entry; 128] = std::array::from_fn(|_| OnceLock::new());
    let mut current: Option<(Table, Slot<'_>)> = None;
    let mut command = [0u8];
    while r.read(&mut command)? == 1 {
        match command[0] {
            1 => {
                let mut target = [0; 16];
                let mut proposal = [0; 16];
                r.read_exact(&mut target)?;
                r.read_exact(&mut proposal)?;
                if target.iter().chain(&proposal).any(|&x| x > 4) {
                    w.write_all(&[1])?;
                    w.flush()?;
                    continue;
                }
                let result = if let Some((_, slot)) = current.as_ref().filter(|(t, _)| *t == target)
                {
                    let ticket = slot.begin().map_err(failed)?;
                    let (image, certificate) =
                        matrix::proposal(HOST, &proposal, (ticket.base() & 1) as u8 ^ 1);
                    ticket
                        .prepare(Candidate {
                            profile: Profile::Er01,
                            image: &image,
                            certificate: &certificate,
                        })
                        .and_then(|p| p.publish().map(|_| ()))
                } else {
                    let table = policy(&bank, &target)?;
                    let (image, certificate) = matrix::proposal(HOST, &proposal, 0);
                    let src = Candidate {
                        profile: Profile::Er01,
                        image: &image,
                        certificate: &certificate,
                    };
                    // SAFETY: the opt-in local experiment uses the bounded
                    // producer with validated inputs and public test data.
                    unsafe { Slot::open(table, src, 3) }
                        .map(|fresh| current = Some((target, fresh)))
                };
                let status = match result {
                    Ok(()) => 0,
                    Err(Error::Claim(_)) => 1,
                    Err(e) => return Err(failed(e)),
                };
                if current
                    .as_ref()
                    .is_some_and(|(_, s)| s.release_failed() || s.live_images() != 1)
                {
                    return Err(invalid());
                }
                w.write_all(&[status])?;
            }
            2 => {
                let (_, slot) = current.as_ref().ok_or_else(invalid)?;
                let mut args = [0u8; 5];
                r.read_exact(&mut args)?;
                let n = u32::from_le_bytes(args[1..].try_into().unwrap()) as usize;
                if n > MAX || args[0] > 4 {
                    return Err(invalid());
                }
                r.read_exact(&mut buf[..n])?;
                let v = slot.evaluate(args[0], &buf[..n]).map_err(failed)?;
                let mut reply = [0; 5];
                reply[..4]
                    .copy_from_slice(&u32::try_from(v.count).map_err(|_| invalid())?.to_le_bytes());
                reply[4] = v.state;
                w.write_all(&reply)?;
            }
            _ => return Err(invalid()),
        }
        w.flush()?;
    }
    Ok(())
}
