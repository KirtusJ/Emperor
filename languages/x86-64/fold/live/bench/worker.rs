//! Bounded local measurements. No executable path, assembly or native
//! payload can enter the worker. Input selects only two bytes and a variant.
mod proposals;

use emperor_live::{Candidate, Error, Profile, Slot, HOST};
use std::io::{self, Read, Write};
use std::time::Instant;

const LIMIT: usize = 1 << 20;
type Header = [u8; 7];

#[test]
fn concrete_windows_pair_agrees_with_lean_literals() {
    use emperor_fold::Abi::Windows;
    let lean = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../../../Splendida/proof/lean/tests/LivePairs.lean"
    ));
    let compare = |name: &str, data: &[u8]| {
        let prefix = format!("private def {name} : Bytes := [");
        let mut rows = lean.lines().filter_map(|s| s.strip_prefix(&prefix));
        let items = rows.next().unwrap().strip_suffix(']').unwrap();
        assert!(rows.next().is_none());
        let decoded: Vec<u8> = items
            .split(',')
            .map(|x| u8::from_str_radix(x.trim().strip_prefix("0x").unwrap(), 16).unwrap())
            .collect();
        assert_eq!(data, decoded, "{name}");
    };
    compare("generatedPolicy", &proposals::policy(13, 10));
    for (suffix, b, variant) in [("A", 10, 0), ("B", 10, 1), ("Wrong", 33, 1)] {
        let (image, map) = proposals::proposal(Windows, 13, b, variant);
        compare(&format!("generated{suffix}"), &image);
        let key = if suffix == "Wrong" {
            "generatedWrongMap".to_string()
        } else {
            format!("generatedMap{suffix}")
        };
        compare(&key, &map);
    }
    compare("beforeInput", b"record\r");
    compare("afterInput", b"\nnext\r\n");
}

fn read(r: &mut impl Read) -> io::Result<Option<Header>> {
    let mut header = [0u8; 7];
    if r.read(&mut header[..1])? == 0 {
        return Ok(None);
    }
    r.read_exact(&mut header[1..])?;
    Ok(Some(header))
}
fn acknowledgement(
    w: &mut impl Write,
    status: u8,
    generation: u64,
    start: Instant,
) -> io::Result<()> {
    w.write_all(&[status])?;
    w.write_all(&generation.to_le_bytes())?;
    w.write_all(&(start.elapsed().as_nanos() as u64).to_le_bytes())?;
    w.flush()
}
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

/// 2 opens a fresh policy. 3 requires an already open slot and attempts
/// a same-policy replacement. 0 and 1 match the Rust and C worker frames.
fn job(
    header: Header,
    r: &mut impl Read,
    w: &mut impl Write,
    buf: &mut [u8],
    replay: bool,
) -> io::Result<Option<Header>> {
    let [a, b, 2, x, y, v, 0] = header else {
        return Err(invalid());
    };
    if v > 1 {
        return Err(invalid());
    }
    let t = Instant::now();
    let policy = proposals::policy(a, b);
    let (image, certificate) = proposals::proposal(HOST, x, y, v);
    let initial = Candidate {
        profile: Profile::Er01,
        image: &image,
        certificate: &certificate,
    };
    // SAFETY: local public example domain only. No supplied code or file
    // is executed. The process must meet the platform contract in README.
    let slot = match unsafe { Slot::open(&policy, initial, 3) } {
        Ok(slot) => slot,
        Err(Error::Claim(_)) => {
            acknowledgement(w, 1, 0, t)?;
            return read(r);
        }
        Err(e) => return Err(io::Error::other(format!("open: {e:?}"))),
    };
    acknowledgement(w, 0, 0, t)?;
    loop {
        let Some(h) = read(r)? else { return Ok(None) };
        if h[2] == 2 {
            return Ok(Some(h));
        }
        if h[..2] != [a, b] {
            return Err(invalid());
        }
        if h[2] == 3 {
            if h[5] > 1 || h[6] != 0 {
                return Err(invalid());
            }
            let start = Instant::now();
            let ticket = slot.begin().map_err(|_| invalid())?;
            let (image, certificate) = proposals::proposal(HOST, h[3], h[4], h[5]);
            let candidate = Candidate {
                profile: Profile::Er01,
                image: &image,
                certificate: &certificate,
            };
            let status = match ticket.prepare(candidate) {
                Ok(next) => {
                    next.publish().map_err(|_| invalid())?;
                    0
                }
                Err(Error::Claim(_)) => 1,
                Err(e) => return Err(io::Error::other(format!("prepare: {e:?}"))),
            };
            if slot.release_failed() || slot.live_images() != 1 {
                return Err(invalid());
            }
            acknowledgement(w, status, slot.generation().map_err(|_| invalid())?, start)?;
            continue;
        }
        let initial = h[2];
        let n = u32::from_le_bytes(h[3..].try_into().unwrap()) as usize;
        if initial > 1 || n > buf.len() {
            return Err(invalid());
        }
        r.read_exact(&mut buf[..n])?;
        // State 1 is reached by consuming one byte from state 0. This
        // contributes no event, even for equal markers. No state import.
        let (count, state) = if replay {
            let mut cursor = slot.stream().map_err(|_| invalid())?;
            if initial == 1 {
                cursor.push(0, &[a]).map_err(|_| invalid())?;
            }
            let v = cursor
                .push(initial.into(), &buf[..n])
                .map_err(|_| invalid())?;
            (v.count, v.state)
        } else {
            let mut cursor = slot.reports().map_err(|_| invalid())?;
            if initial == 1 {
                cursor.push(0, &[a]).map_err(|_| invalid())?;
            }
            let v = cursor
                .push(initial.into(), &buf[..n])
                .map_err(|_| invalid())?
                .0;
            (v.count, v.state)
        };
        let mut response = [0u8; 5];
        response[..4].copy_from_slice(&u32::try_from(count).map_err(|_| invalid())?.to_le_bytes());
        response[4] = state;
        w.write_all(&response)?;
        w.flush()?;
    }
}

fn main() -> io::Result<()> {
    let replay = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [v] if v == "replay" => true,
        [v] if v == "reports" => false,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut buffer = vec![0u8; LIMIT];
    let mut next = read(&mut input)?;
    while let Some(h) = next {
        next = job(h, &mut input, &mut output, &mut buffer, replay)?
    }
    Ok(())
}
