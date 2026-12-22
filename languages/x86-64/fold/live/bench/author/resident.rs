//! Data-only control for the authoring trial. Use the same Splendida
//! replay, historical edge check, state transport, and publication point.
//! Exactly one update per experiment. No executable pages or code evidence.
#![forbid(unsafe_code)]
use splendida::fold::stream::{History, Resident};
use std::io::{self, Read, Write};
use std::sync::{Arc, RwLock};

const INITIAL: &[u8] = b"FT01\x01\xff\x01\0\xff\x01\0";
const IDLE: [u16; 512] = [256; 512];
struct Revision<'p> {
    n: u64,
    policy: Resident<'p>,
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn requirement(cells: &[u8; 512]) -> Vec<u8> {
    let mut table = b"FT01\x01".to_vec();
    for row in cells.as_chunks::<256>().0 {
        for (i, &v) in row.iter().enumerate() {
            if row.get(i + 1) != Some(&v) {
                table.extend([i as u8, v & 1, v >> 1]);
            }
        }
    }
    table
}

fn cmd(r: &mut impl Read) -> io::Result<Option<u8>> {
    let mut tag = [0];
    if r.read(&mut tag)? == 0 {
        return Ok(None);
    }
    Ok(Some(tag[0]))
}

fn trial(r: &mut impl Read, w: &mut impl Write, data: &mut [u8]) -> io::Result<Option<u8>> {
    let mut prefix = [0];
    let mut goal = [0; 512];
    let mut proposal = [0; 512];
    r.read_exact(&mut prefix)?;
    r.read_exact(&mut goal)?;
    r.read_exact(&mut proposal)?;
    let refuse = |r: &mut _, w: &mut _| -> io::Result<Option<u8>> {
        Write::write_all(w, &[1])?;
        Write::flush(w)?;
        cmd(r)
    };
    if goal[usize::from(prefix[0])] != 1 || goal.iter().chain(&proposal).any(|x| *x > 3) {
        return refuse(r, w);
    }
    let target = requirement(&goal);
    let dense = proposal.map(|v| u16::from(v & 1) << 8 | u16::from(v >> 1));
    let policy = Resident::check(INITIAL, &IDLE).map_err(|_| invalid())?;
    let current = RwLock::new(Arc::new(Revision { n: 0, policy }));
    let pin = || -> io::Result<_> {
        let guard = current.read().map_err(|_| invalid())?;
        Ok(Arc::clone(&guard))
    };
    let old = pin()?;
    let mut history = History::from_resident(&old.policy).map_err(|_| invalid())?;
    history
        .check_resident(&old.policy, 0, &prefix)
        .map_err(|_| invalid())?;
    if (history.offset(), history.state(), history.events()) != (1, 1, 0) {
        return Err(invalid());
    }
    let base = current.read().map_err(|_| invalid())?.n;
    let policy = match Resident::check(&target, &dense) {
        Ok(policy) => policy,
        Err(_) => return refuse(r, w),
    };
    let next = base.checked_add(1).ok_or_else(invalid)?;
    let ready = Arc::new(Revision { n: next, policy });
    let retired = {
        let mut guard = current.write().map_err(|_| invalid())?;
        if guard.n != base {
            return Err(invalid());
        }
        std::mem::replace(&mut *guard, ready)
    };
    drop(retired);
    let adopted = pin()?;
    if adopted.n != next {
        return Err(invalid());
    }
    let mut switched = history
        .retarget_resident(&adopted.policy)
        .map_err(|_| invalid())?;
    if (switched.offset(), switched.state(), switched.events()) != (1, 1, 0) {
        return Err(invalid());
    }
    drop(old);
    w.write_all(&[0])?;
    w.flush()?;
    match cmd(r)? {
        Some(2) => (),
        other => return Ok(other),
    }
    let mut size = [0; 4];
    r.read_exact(&mut size)?;
    let n = u32::from_le_bytes(size) as usize;
    let buf = data.get_mut(..n).ok_or_else(invalid)?;
    r.read_exact(buf)?;
    switched
        .check_resident(&adopted.policy, 1, buf)
        .map_err(|_| invalid())?;
    if switched.offset() != 1 + n as u64 || switched.state() > 1 {
        return Err(invalid());
    }
    let count = u32::try_from(switched.events()).map_err(|_| invalid())?;
    let state = switched.state();
    drop(adopted);
    drop(current);
    w.write_all(&count.to_le_bytes())?;
    w.write_all(&[state])?;
    w.flush()?;
    cmd(r)
}

fn serve(r: &mut impl Read, w: &mut impl Write) -> io::Result<()> {
    let mut data = vec![0; 1 << 20];
    let mut tag = cmd(r)?;
    while let Some(first) = tag {
        if first != 1 {
            return Err(invalid());
        }
        tag = trial(r, w, &mut data)?;
    }
    Ok(())
}

fn main() -> io::Result<()> {
    serve(&mut io::stdin().lock(), &mut io::stdout().lock())
}

#[test]
fn published_data_requires_exact_policy_and_retains_prefix() {
    let table: [u8; 512] =
        std::array::from_fn(|i| u8::from(i % 256 == 13) + 2 * u8::from(i == 256 + 10));
    let mut request = vec![1, 13];
    request.extend(table);
    request.extend(table);
    let mut bad = request.clone();
    bad[1025] ^= 1;
    let mut input = bad;
    input.extend(request);
    input.extend([2, 3, 0, 0, 0, 10, 13, 10]);
    let mut out = Vec::new();
    serve(&mut input.as_slice(), &mut out).unwrap();
    assert_eq!(out, [1, 0, 2, 0, 0, 0, 0]);
}
