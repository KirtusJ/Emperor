//! Resident benchmark for reviewed local recipes and public example data.
//! Command 1 gives a prefix byte, 512 receiver cells, a rule count and
//! four bytes per rule. Only an accepted trial permits a single command 2
//! with a little-endian u32 length and a suffix. A new trial discards the
//! previous subscription. No path, source, native bytes or address is input.
//! The host and process must satisfy Slot::open's platform contract.
use emperor_fold::Abi;
use emperor_live::{Candidate, Catalog, Error, Profile, Progress, Slot, HOST};
use std::io::{self, Read, Write};

#[allow(dead_code)]
#[path = "../../../synthesis/ir.rs"]
mod ir;
use ir::{Arg, Op, X, Y, Z};

const LIMIT: usize = 1 << 20;
const MAX_RULES: usize = 18;
const INITIAL: &[u8] = b"FT01\x01\xff\x01\0\xff\x01\0";
const MAP: &[u8] = match HOST {
    Abi::Windows => b"SF01\x02\x01\0\x01",
    Abi::SystemV => b"SF01\x01\x01\0\x01",
};

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
fn failed(e: Error) -> io::Error {
    io::Error::other(format!("{e:?}"))
}
fn send(w: &mut impl Write, data: &[u8]) -> io::Result<()> {
    w.write_all(data)?;
    w.flush()
}
fn command(r: &mut impl Read) -> io::Result<Option<u8>> {
    let mut byte = [0];
    Ok((r.read(&mut byte)? == 1).then_some(byte[0]))
}

fn policy(prefix: u8, cells: &[u8; 512]) -> Option<Vec<u8>> {
    // This extra benchmark condition fixes the logical carry as well
    // as the prefix event. History alone permits a many-to-one map.
    if cells[usize::from(prefix)] != 1 || cells.iter().any(|&c| c > 3) {
        return None;
    }
    let mut table = Vec::with_capacity(5 + 3 * cells.len());
    table.extend(*b"FT01\x01");
    for row in cells.as_chunks::<256>().0 {
        for (x, &cell) in row.iter().enumerate() {
            if row.get(x + 1) != Some(&cell) {
                table.extend([x as u8, cell & 1, cell >> 1]);
            }
        }
    }
    Some(table)
}

fn rule([op, dst, arg, k]: [u8; 4]) -> Option<Op> {
    let d = usize::from(dst);
    let a = usize::from(arg);
    if d > Z {
        return None;
    }
    Some(match op {
        0 if a <= Z && k == 0 => Op::Copy(d, a),
        1..=3 if a <= Z && k == 0 => Op::Logic(op - 1, d, Arg::Reg(a)),
        4..=6 if k == 0 => Op::Logic(op - 4, d, Arg::Imm(arg)),
        7..=12 if a <= Z => Op::Set(a, Arg::Imm(k), op - 7, d),
        13 if a == 0 && k == 0 => Op::Emit(d),
        _ => return None,
    })
}

fn recipe(records: &[[u8; 4]]) -> Option<Vec<Op>> {
    if !(1..=MAX_RULES).contains(&records.len()) {
        return None;
    }
    let mut ops = Vec::with_capacity(records.len() + 2);
    ops.extend([Op::Copy(Z, X), Op::Set(Y, Arg::Imm(0), 3, Y)]);
    for &record in records {
        ops.push(rule(record)?);
    }
    // At most 11 + 18 * 8 bytes. Reject missing, repeated or non-bit
    // emissions here. The host still checks the complete lowered image.
    ir::typed(&ops).then_some(ops)
}

struct Trial {
    prefix: u8,
    table: Vec<u8>,
    ops: Vec<Op>,
}

fn request(r: &mut impl Read) -> io::Result<Option<Trial>> {
    let mut prefix = [0];
    let mut cells = [0; 512];
    let mut count = [0];
    r.read_exact(&mut prefix)?;
    r.read_exact(&mut cells)?;
    r.read_exact(&mut count)?;
    // Consume the full declared frame even when its count is out of range.
    let mut buf = [0; 4 * u8::MAX as usize];
    let raw = &mut buf[..4 * usize::from(count[0])];
    r.read_exact(raw)?;
    let (Some(table), Some(ops)) = (policy(prefix[0], &cells), recipe(raw.as_chunks::<4>().0))
    else {
        return Ok(None);
    };
    Ok(Some(Trial {
        prefix: prefix[0],
        table,
        ops,
    }))
}

fn candidate(image: &[u8]) -> Candidate<'_> {
    Candidate {
        profile: Profile::Er01,
        image,
        certificate: MAP,
    }
}

enum Outcome {
    Refused,
    Scanned([u8; 5]),
    Next(Option<u8>),
}

fn trial<'p>(
    catalog: &Catalog<'p>,
    job: &'p Trial,
    r: &mut impl Read,
    w: &mut impl Write,
    buffer: &mut [u8],
) -> io::Result<Outcome> {
    let mut subscription = catalog.subscribe().map_err(failed)?;
    let old = subscription.push(0, &[job.prefix]).map_err(failed)?;
    if old
        != (Progress {
            generation: 0,
            offset: 1,
            count: 0,
            state: 1,
        })
    {
        return Err(invalid());
    }
    let ticket = catalog.begin(&job.table).map_err(failed)?;
    let image = ir::image(&job.ops, HOST == Abi::Windows);
    // prepare checks Emperor typing and Splendida's exact table claim
    // before the host requests a mapping. Only a bad claim is expected here.
    let prepared = match ticket.prepare(candidate(&image)) {
        Ok(p) => p,
        Err(Error::Claim(splendida::fold::Error::Step { .. })) => return Ok(Outcome::Refused),
        Err(e) => return Err(failed(e)),
    };
    let generation = prepared.publish().map_err(failed)?;
    let adopted = subscription.follow(generation).map_err(failed)?;
    if catalog.release_failed() {
        return Err(failed(Error::Release));
    }
    if catalog.live_images() != 1
        || adopted
            != (Progress {
                generation: 1,
                ..old
            })
    {
        return Err(invalid());
    }
    send(w, &[0])?;
    match command(r)? {
        Some(2) => {}
        next => return Ok(Outcome::Next(next)),
    }
    let mut size = [0; 4];
    r.read_exact(&mut size)?;
    let n = u32::from_le_bytes(size) as usize;
    let suffix = buffer.get_mut(..n).ok_or_else(invalid)?;
    r.read_exact(suffix)?;
    let end = subscription.push(1, suffix).map_err(failed)?;
    if end.generation != generation || end.offset != 1 + n as u64 || end.state > 1 {
        return Err(invalid());
    }
    let [a, b, c, d] = u32::try_from(end.count)
        .map_err(|_| invalid())?
        .to_le_bytes();
    Ok(Outcome::Scanned([a, b, c, d, end.state]))
}

fn serve(r: &mut impl Read, w: &mut impl Write) -> io::Result<()> {
    let mut buffer = vec![0u8; LIMIT];
    // Fresh installation per well-formed trial. The incumbent emits
    // zero and goes to logical state 1 on every byte in either state.
    let initial = ir::image(
        &[
            Op::Logic(2, X, Arg::Reg(X)),
            Op::Emit(X),
            Op::Set(Y, Arg::Imm(0), 1, Y),
        ],
        HOST == Abi::Windows,
    );
    let mut next = command(r)?;
    while let Some(cmd) = next {
        if cmd != 1 {
            return Err(invalid());
        }
        let Some(job) = request(r)? else {
            send(w, &[1])?;
            next = command(r)?;
            continue;
        };
        // SAFETY: opt-in local benchmark on reviewed recipes and public
        // data. The caller must provide the documented trusted process.
        let slot = unsafe { Slot::open(INITIAL, candidate(&initial), 2) }.map_err(failed)?;
        let catalog = Catalog::from(slot);
        let result = trial(&catalog, &job, r, w, &mut buffer);
        // All subscription pins have gone away, including on I/O errors.
        // A failed final release is fatal even for a refused proposal.
        catalog.close().map_err(failed)?;
        match result? {
            Outcome::Refused => send(w, &[1])?,
            Outcome::Scanned(bytes) => send(w, &bytes)?,
            Outcome::Next(cmd) => {
                next = cmd;
                continue;
            }
        }
        next = command(r)?;
    }
    Ok(())
}

fn main() -> io::Result<()> {
    serve(&mut io::stdin().lock(), &mut io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;
    use splendida::fold::{check_profile, Abi as Target};

    fn frame(prefix: u8, cells: &[u8; 512], rules: &[[u8; 4]]) -> Vec<u8> {
        let mut data = vec![1, prefix];
        data.extend(cells);
        data.push(u8::try_from(rules.len()).unwrap());
        data.extend_from_slice(rules.as_flattened());
        data
    }

    fn pair(a: u8, b: u8) -> Vec<u8> {
        let cells = std::array::from_fn(|i| {
            u8::from(i as u8 == a) + 2 * u8::from(i >= 256 && i as u8 == b)
        });
        frame(
            a,
            &cells,
            &[[9, 2, 0, b], [1, 2, 1, 0], [13, 2, 0, 0], [9, 1, 0, a]],
        )
    }

    fn scan(data: &[u8]) -> Vec<u8> {
        let mut out = vec![2];
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    fn run(mut data: &[u8]) -> (io::Result<()>, Vec<u8>) {
        let mut response = Vec::new();
        (serve(&mut data, &mut response), response)
    }

    fn check_models(ops: &[Op], cells: &[u8; 512]) {
        let table = policy(0, cells).unwrap();
        for (abi, target) in [
            (Abi::Windows, Target::Windows),
            (Abi::SystemV, Target::SystemV),
        ] {
            let image = ir::image(ops, abi == Abi::Windows);
            let mut cert = MAP.to_vec();
            cert[4] = target as u8;
            check_profile(Profile::Er01, target, &image, &table, &cert).unwrap();
            let model = emperor_fold::register::check(abi, &image).unwrap();
            for (i, &cell) in cells.iter().enumerate() {
                assert_eq!(model.step((i / 256) as u8, i as u8), (cell & 1, cell > 1));
            }
        }
    }

    #[test]
    fn strict_fields_and_rule_budget() {
        for op in 0..=u8::MAX {
            assert_eq!(rule([op, 2, 0, 0]).is_some(), op <= 13);
            assert!(rule([op, 3, 0, 0]).is_none());
            assert_eq!(rule([op, 0, 255, 0]).is_some(), (4..=6).contains(&op));
            assert_eq!(rule([op, 0, 0, 255]).is_some(), (7..=12).contains(&op));
        }
        assert!(rule([13, 1, 1, 0]).is_none());
        let emit = [13, 1, 0, 0];
        assert!(recipe(&[emit]).is_some()); // fixed prefix narrows Y
        assert!(recipe(&[emit, emit]).is_none());
        assert!(recipe(&[[13, 2, 0, 0]]).is_none()); // Z starts as a byte
        let mut full = [[9, 0, 2, 255]; MAX_RULES];
        full[MAX_RULES - 1] = emit;
        assert!(recipe(&full).is_some());
        assert!(recipe(&full[..MAX_RULES - 1]).is_none());
    }

    #[test]
    fn both_models_check_unsigned_relations_and_register_order() {
        // Inert data only. Each rule sets Z from X, masks by the old bit Y,
        // emits once and sets Y to one. Include both extremes of the byte.
        for op in 7..=12 {
            for k in [0, 1, 127, 128, 255] {
                let ops =
                    recipe(&[[op, 2, 0, k], [1, 2, 1, 0], [13, 2, 0, 0], [8, 1, 0, 0]]).unwrap();
                let cells = std::array::from_fn(|i| {
                    let x = i as u8;
                    let hit = [x < k, x >= k, x == k, x != k, x <= k, x > k][usize::from(op - 7)];
                    1 + 2 * u8::from(i >= 256 && hit)
                });
                check_models(&ops, &cells);
            }
        }
    }

    #[test]
    fn both_models_check_copy_logic_and_fixed_scratch_initialization() {
        for op in 0..=6 {
            let operand = if op < 4 { 1 } else { 0xa5 };
            let ops = recipe(&[
                [op, 2, operand, 0],
                [9, 2, 2, 1],
                [1, 2, 1, 0],
                [13, 2, 0, 0],
                [8, 1, 0, 0],
            ])
            .unwrap();
            let cells = std::array::from_fn(|i| {
                let x = i as u8;
                let y = (i / 256) as u8;
                let z = [y, x & y, x | y, x ^ y, x & 0xa5, x | 0xa5, x ^ 0xa5][usize::from(op)];
                1 + 2 * u8::from(y == 1 && z == 1)
            });
            check_models(&ops, &cells);
        }
    }

    #[test]
    fn malformed_frames_drain_and_wrong_policy_is_refused() {
        let mut data = Vec::new();
        for count in [0, 19, 255] {
            data.extend(frame(0, &[1; 512], &vec![[0; 4]; count]));
        }
        let valid = pair(13, 10);
        for (at, value) in [
            (1, 10),           // prefix would land in state 0
            (2 + 13, 3),       // prefix would emit
            (2 + 511, 4),      // outside the cell alphabet
            (2 + 256 + 10, 0), // valid shape, wrong event
            (2 + 511, 1),      // valid shape, wrong carry
            (515, 14),         // unknown opcode
        ] {
            let mut changed = valid.clone();
            changed[at] = value;
            data.extend(changed);
        }
        data.extend(valid);
        data.extend(scan(b"\n"));
        let (result, out) = run(&data);
        result.unwrap();
        assert_eq!(&out[..9], &[1; 9]);
        assert_eq!(&out[9..], &[0, 1, 0, 0, 0, 0]);
    }

    #[test]
    fn reviewed_pair_prefix_empty_suffix_and_maximum_overlap() {
        let mut data = pair(13, 10);
        data.extend(scan(b"\n\r\n"));
        data.extend(pair(0, 0));
        data.extend(scan(b""));
        data.extend(pair(255, 255));
        data.extend(scan(&vec![255; LIMIT]));
        let (result, out) = run(&data);
        result.unwrap();
        assert_eq!(&out[..6], &[0, 2, 0, 0, 0, 0]);
        assert_eq!(&out[6..12], &[0, 0, 0, 0, 0, 1]);
        assert_eq!(&out[12..], &[0, 0, 0, 16, 0, 1]);
    }

    #[test]
    fn scans_are_single_use_and_invalid_or_truncated_frames_are_fatal() {
        let good = pair(13, 10);
        let bad = frame(0, &[1; 512], &[]);
        let empty = scan(b"");
        for (data, expected) in [
            (empty.clone(), vec![]),
            (vec![1, 13], vec![]),
            (good[..good.len() - 1].to_vec(), vec![]),
            ([&good[..], &[3]].concat(), vec![0]),
            ([&good[..], &[2, 0, 0]].concat(), vec![0]),
            ([&good[..], &[2, 1, 0, 0, 0]].concat(), vec![0]),
            ([&good[..], &[2, 1, 0, 16, 0]].concat(), vec![0]),
            ([&good[..], &bad, &empty].concat(), vec![0, 1]),
            ([&good[..], &empty, &empty].concat(), vec![0, 0, 0, 0, 0, 1]),
        ] {
            let (result, out) = run(&data);
            assert!(result.is_err());
            assert_eq!(out, expected);
        }
    }
}
