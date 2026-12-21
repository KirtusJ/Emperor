use crate::{Fact, Lane, Reason, Type};

#[derive(Clone, Copy, Debug)]
pub(super) enum Arg {
    Register(Lane),
    Literal(u8),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Logic {
    And,
    Or,
    Xor,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Relation {
    Below,
    AtLeast,
    Equal,
    Unequal,
    AtMost,
    Above,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Op {
    Copy(Lane, Lane),
    Neg(Lane),
    Combine(Logic, Lane, Arg),
    Test(Lane, Arg, Relation, Lane),
    Emit(Lane),
}

fn lane(bits: u8) -> Result<Lane, Reason> {
    match bits {
        0 => Ok(Lane::Input),
        2 => Ok(Lane::State),
        3 => Ok(Lane::Scratch),
        _ => Err(Reason::Instruction),
    }
}

// Consume the comparison and flag consumer as a unit. No other
// instruction can intervene or reuse a flag produced here.
fn pair(reg: Lane, arg: Arg, tail: &[u8], size: usize) -> Result<(Op, usize), Reason> {
    let [0x41, 0x0f, cc, m, ..] = tail else {
        return Err(Reason::Condition);
    };
    if m & 0xf8 != 0xc0 {
        return Err(Reason::Condition);
    }
    let rel = match *cc {
        0x92 => Relation::Below,
        0x93 => Relation::AtLeast,
        0x94 => Relation::Equal,
        0x95 => Relation::Unequal,
        0x96 => Relation::AtMost,
        0x97 => Relation::Above,
        _ => return Err(Reason::Condition),
    };
    Ok((Op::Test(reg, arg, rel, lane(m & 7)?), size + 4))
}

pub(super) fn decode(data: &[u8]) -> Result<(Op, usize), Reason> {
    use Arg::{Literal, Register};
    let &[rex, opcode, m, ref tail @ ..] = data else {
        return Err(Reason::Instruction);
    };
    if m & 0xc0 != 0xc0 {
        return Err(Reason::Instruction);
    }
    let x = lane(m & 7)?;
    let digit = (m >> 3) & 7;
    match (rex, opcode) {
        (0x45, op) => {
            let y = lane(digit)?;
            let insn = match op {
                0x89 => Op::Copy(x, y),
                0x21 => Op::Combine(Logic::And, x, Register(y)),
                0x09 => Op::Combine(Logic::Or, x, Register(y)),
                0x31 => Op::Combine(Logic::Xor, x, Register(y)),
                0x39 => return pair(x, Register(y), tail, 3),
                _ => return Err(Reason::Instruction),
            };
            Ok((insn, 3))
        }
        (0x41, 0x80) => {
            let (&k, after) = tail.split_first().ok_or(Reason::Instruction)?;
            let logic = match digit {
                1 => Logic::Or,
                4 => Logic::And,
                6 => Logic::Xor,
                7 => return pair(x, Literal(k), after, 4),
                _ => return Err(Reason::Instruction),
            };
            Ok((Op::Combine(logic, x, Literal(k)), 4))
        }
        (0x41, 0xf6) if digit == 3 => Ok((Op::Neg(x), 3)),
        (0x44, 0x01) if m & 7 == 0 => Ok((Op::Emit(lane(digit)?), 3)),
        _ => Err(Reason::Instruction),
    }
}

fn narrow(is_bit: bool) -> Type {
    if is_bit {
        Type::Bit
    } else {
        Type::Byte
    }
}

pub(super) fn transfer(f: &mut Fact, op: Op) -> Result<(), Reason> {
    let read = |x: Lane| match f.lanes[x as usize] {
        Type::Dead => Err(Reason::Uninitialized(x)),
        ty => Ok(ty),
    };
    let rhs = |a: Arg| match a {
        Arg::Register(y) => read(y),
        Arg::Literal(k) => Ok(narrow(k <= 1)),
    };
    let (to, result) = match op {
        Op::Copy(x, y) => (x, read(y)?),
        Op::Neg(x) => {
            read(x)?;
            (x, Type::Byte)
        }
        Op::Combine(logic, x, a) => {
            let left = read(x)? == Type::Bit;
            let right = rhs(a)? == Type::Bit;
            let bit = match logic {
                Logic::And => left || right,
                Logic::Or => left && right,
                Logic::Xor => (left && right) || matches!(a,Arg::Register(y) if x == y),
            };
            (x, narrow(bit))
        }
        Op::Test(x, a, _, z) => {
            read(x)?;
            rhs(a)?;
            read(z)?; // SETcc only writes the low byte.
            (z, Type::Bit)
        }
        Op::Emit(y) => {
            if read(y)? != Type::Bit {
                return Err(Reason::ExpectedBit(y));
            }
            if f.emitted {
                return Err(Reason::SecondEmission);
            }
            f.emitted = true;
            return Ok(());
        }
    };
    f.lanes[to as usize] = result;
    Ok(())
}

fn value(r: &[u8; 3], arg: Arg) -> u8 {
    match arg {
        Arg::Literal(k) => k,
        Arg::Register(y) => r[y as usize],
    }
}

pub(super) fn execute(rules: &[Op], state: u8, input: u8) -> (u8, bool) {
    // Scratch is unobservable until a complete definition.
    let mut r = [input, state, 0];
    let mut bit = false;
    for &op in rules {
        match op {
            Op::Copy(x, y) => r[x as usize] = r[y as usize],
            Op::Neg(x) => r[x as usize] = r[x as usize].wrapping_neg(),
            Op::Combine(logic, x, a) => {
                let (left, right) = (r[x as usize], value(&r, a));
                r[x as usize] = match logic {
                    Logic::And => left & right,
                    Logic::Or => left | right,
                    Logic::Xor => left ^ right,
                };
            }
            Op::Test(x, a, rel, z) => {
                let (left, right) = (r[x as usize], value(&r, a));
                r[z as usize] = u8::from(match rel {
                    Relation::Below => left < right,
                    Relation::AtLeast => left >= right,
                    Relation::Equal => left == right,
                    Relation::Unequal => left != right,
                    Relation::AtMost => left <= right,
                    Relation::Above => left > right,
                });
            }
            Op::Emit(y) => {
                debug_assert!(r[y as usize] <= 1);
                bit = r[y as usize] == 1;
            }
        }
    }
    (r[Lane::State as usize], bit)
}
