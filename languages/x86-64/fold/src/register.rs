//! ER01. A distinct envelope reserves ECX for shifts and packed constants.
//! No indexed constant arrays, vector state, calls or stack spills.
//! Ordinary byte rules share the EF01 transfer and model.
use crate::{body, Abi, Error, Fact, Lane, Outcome, Reason, TooLong, Type};

pub const MAX_BODY: usize = 192;
pub const MAX_IMAGE: usize = 42 + MAX_BODY;
const SLOTS: usize = MAX_BODY / 3;

#[derive(Debug, Clone, Copy)]
enum Rule<'a> {
    Core(body::Op),
    Bank(&'a [[u8; 18]]),
    Window {
        base: u8,
        shift: u8,
        mask: u32,
        invert: bool,
    },
    Replace(u32),
}

/// Borrowed instruction bodies and their static facts. The processor
/// profile is part of the type, never inferred by retrying another checker.
#[derive(Debug)]
pub struct Typed<'a> {
    abi: Abi,
    image: &'a [u8],
    rules: [Rule<'a>; SLOTS],
    facts: [Fact; SLOTS],
    used: usize,
}

fn envelope(abi: Abi, image: &[u8]) -> Result<(&[u8], usize), Error> {
    let prefix: &[u8] = match abi {
        Abi::Windows => &[0x49, 0x89, 0xc9, 0x45, 0x0f, 0xb6, 0xd0],
        Abi::SystemV => &[0x49, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2],
    };
    let fail = |offset, reason| Error { offset, reason };
    let b = image
        .len()
        .checked_sub(prefix.len() + 33)
        .filter(|n| (6..=MAX_BODY).contains(n))
        .ok_or_else(|| fail(0, Reason::Length))?;
    let v = image
        .strip_prefix(prefix)
        .ok_or_else(|| fail(0, Reason::Entry))?;
    let forward = (15 + b) as i32;
    if v[..6] != [0x31, 0xc0, 0x85, 0xd2, 0x0f, 0x84] || v[10..14] != [0x45, 0x0f, 0xb6, 0x01] {
        return Err(fail(prefix.len(), Reason::Control));
    }
    if v[6..10] != forward.to_le_bytes() {
        return Err(fail(prefix.len() + 6, Reason::Displacement));
    }
    let tail = &v[14 + b..];
    if tail[..7] != [0x49, 0xff, 0xc1, 0xff, 0xca, 0x0f, 0x85] {
        return Err(fail(prefix.len() + 14 + b, Reason::Control));
    }
    if tail[7..11] != (-forward).to_le_bytes() {
        return Err(fail(prefix.len() + 21 + b, Reason::Displacement));
    }
    if tail[11..] != [0x49, 0xc1, 0xe2, 0x20, 0x4c, 0x09, 0xd0, 0xc3] {
        return Err(fail(image.len() - 8, Reason::Exit));
    }
    Ok((&v[14..14 + b], prefix.len() + 14))
}

const BAD: Reason = Reason::Instruction;
fn bank(code: &[u8]) -> Result<(Rule<'_>, usize), Reason> {
    // Always define the whole register before the first conditional move.
    let data = code.strip_prefix(&[0x41, 0xbb, 0, 0, 0, 0]).ok_or(BAD)?;
    let mut rest = data;
    let mut cut = None;
    let mut n = 0;
    while let Some((row, tail)) = rest.split_first_chunk::<18>() {
        if row[..3] != [0x41, 0x80, 0xf8] {
            break;
        }
        if n == 8
            || row[4..6] != [0x48, 0xb9]
            || row[14..18] != [0x4c, 0x0f, 0x43, 0xd9]
            || cut.is_some_and(|prev| row[3] <= prev)
        {
            return Err(BAD);
        }
        n += 1;
        cut = Some(row[3]);
        rest = tail;
    }
    if n == 0
        || !rest.starts_with(&[
            0x44, 0x89, 0xc1, 0xc1, 0xe1, 2, 0x49, 0xd3, 0xeb, 0x41, 0x83, 0xe3, 15,
        ])
    {
        return Err(BAD);
    }
    Ok((Rule::Bank(&data.as_chunks::<18>().0[..n]), 19 + 18 * n))
}

fn window(code: &[u8]) -> Result<(Rule<'_>, usize), Reason> {
    let [0x44, 0x89, 0xc1, 0x81, 0xe9, base, 0, 0, 0, 0x81, 0xf9, lo, hi, 0, 0, 0x45, 0x19, 0xc0, 0x41, 0x81, 0xe0, a, b, c, d, 0xc1, 0xe9, shift @ 0..=6, 0xc1, 0xe1, 3, 0x41, 0xd3, 0xe8, 0x44, 0x89, 0xd1, 0x83, 0xe1, 7, 0x41, 0x0f, 0xa3, 0xc8, 0x41, 0x0f, cc @ (0x92 | 0x93), 0xc0, 0x45, 0x0f, 0xb6, 0xc0, tail @ ..] =
        code
    else {
        return Err(BAD);
    };
    let span = 4u16 << shift;
    if u16::from_le_bytes([*lo, *hi]) != span || u16::from(*base) + span > 256 {
        return Err(BAD);
    }
    Ok((
        Rule::Window {
            base: *base,
            shift: *shift,
            mask: u32::from_le_bytes([*a, *b, *c, *d]),
            invert: *cc == 0x93,
        },
        code.len() - tail.len(),
    ))
}

fn decode(code: &[u8]) -> Result<(Rule<'_>, usize), Reason> {
    match code {
        [0x41, 0xbb, ..] => bank(code),
        [0x44, 0x89, 0xc1, ..] => window(code),
        [0x44, 0x89, 0xd1, 0xc1, 0xe1, 2, 0x41, 0xba, a, b, c, d, 0x41, 0xd3, 0xea, 0x41, 0x83, 0xe2, 15, tail @ ..] => {
            Ok((
                Rule::Replace(u32::from_le_bytes([*a, *b, *c, *d])),
                code.len() - tail.len(),
            ))
        }
        _ => body::decode(code).map(|(op, size)| (Rule::Core(op), size)),
    }
}

fn transfer(f: &mut Fact, rule: Rule<'_>) -> Result<(), Reason> {
    // R8 and R10 always live. No extended rule reads incoming R11 or flags.
    match rule {
        Rule::Core(op) => return body::transfer(f, op),
        Rule::Window { .. } => f.lanes[Lane::Input as usize] = Type::Bit,
        Rule::Replace(_) => f.lanes[Lane::State as usize] = Type::Byte,
        Rule::Bank(_) => f.lanes[Lane::Scratch as usize] = Type::Byte,
    }
    Ok(())
}

pub fn check(abi: Abi, image: &[u8]) -> Result<Typed<'_>, Error> {
    let (mut rest, mut offset) = envelope(abi, image)?;
    let mut out = Typed {
        abi,
        image,
        rules: [Rule::Replace(0); SLOTS],
        facts: [Fact::START; SLOTS],
        used: 0,
    };
    let mut f = Fact::START;
    while !rest.is_empty() {
        let fail = |reason| Error { offset, reason };
        let (rule, size) = decode(rest).map_err(fail)?;
        transfer(&mut f, rule).map_err(fail)?;
        f.offset = offset as u8;
        f.size = size as u8;
        // Each decoded block consumes at least three bytes. No rule starts
        // beyond byte 233 and the largest single block is 163 bytes.
        out.rules[out.used] = rule;
        out.facts[out.used] = f;
        out.used += 1;
        offset += size;
        rest = &rest[size..];
    }
    if !f.emitted {
        return Err(Error {
            offset,
            reason: Reason::MissingEmission,
        });
    }
    Ok(out)
}

impl<'a> Typed<'a> {
    pub fn image(&self) -> &'a [u8] {
        self.image
    }
    pub fn abi(&self) -> Abi {
        self.abi
    }
    pub fn facts(&self) -> &[Fact] {
        &self.facts[..self.used]
    }

    pub fn step(&self, state: u8, byte: u8) -> (u8, bool) {
        let mut r = [byte, state, 0];
        let mut event = false;
        for &rule in &self.rules[..self.used] {
            match rule {
                Rule::Core(op) => body::apply(op, &mut r, &mut event),
                Rule::Bank(rows) => {
                    let x = r[0];
                    let j = rows.partition_point(|row| row[3] <= x);
                    r[2] = if j == 0 {
                        0
                    } else {
                        let packed = rows[j - 1][6 + usize::from(x % 16) / 2];
                        (packed >> (4 * (x % 2))) & 15
                    };
                }
                Rule::Window {
                    base,
                    shift,
                    mask,
                    invert,
                } => {
                    let bucket = u16::from(r[0].wrapping_sub(base)) >> shift;
                    let hit = r[0] >= base
                        && bucket < 4
                        && ((mask >> (8 * bucket + u16::from(r[1] & 7))) & 1) == 1;
                    r[0] = u8::from(hit ^ invert);
                }
                Rule::Replace(n) => r[1] = ((n >> (4 * (r[1] & 7))) & 15) as u8,
            }
        }
        (r[1], event)
    }
    pub fn model(&self, input: &[u8], seed: u8) -> Result<Outcome, TooLong> {
        u32::try_from(input.len()).map_err(|_| TooLong)?;
        let mut state = seed;
        let mut count = 0;
        for &b in input {
            let (s, event) = self.step(state, b);
            state = s;
            count += u32::from(event);
        }
        Ok(Outcome { state, count })
    }
}
