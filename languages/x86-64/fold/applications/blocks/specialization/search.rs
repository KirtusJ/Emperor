//! Offline finite search. Score expressions on twelve abstract transitions.
//! Takes no input, builds no code and executes no proposals.
#![forbid(unsafe_code)]

// For each state: other, slash, star. The sole event is at index 10.
const NEXT: [usize; 12] = [0, 1, 0, 0, 1, 2, 2, 2, 3, 2, 0, 3];

fn mask_bytes(x: u8) -> usize {
    match x {
        1 => 0,
        255 => 3,
        _ => 7,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Transform {
    Key,
    Neg,
    And(u8),
    Xor(u8),
    NegAnd(u8),
    NegXor(u8),
    AndNeg(u8),
    XorNeg(u8),
}
impl Transform {
    fn eval(self, k: u8) -> u8 {
        use Transform::*;
        match self {
            Key => k,
            Neg => k.wrapping_neg(),
            And(m) => k & m,
            Xor(m) => k ^ m,
            NegAnd(m) => k.wrapping_neg() & m,
            NegXor(m) => k.wrapping_neg() ^ m,
            AndNeg(m) => (k & m).wrapping_neg(),
            XorNeg(m) => (k ^ m).wrapping_neg(),
        }
    }
    fn bytes(self) -> usize {
        use Transform::*;
        match self {
            Key => 0,
            Neg => 3,
            And(_) | Xor(_) => 4,
            _ => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Select {
    Keep,
    Mask,
    Less(u8),
    AtLeast(u8),
    Equal(u8),
    Different(u8),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Bit {
    cost: usize,
    transform: Transform,
    select: Select,
    bit: u8,
}

fn best(key: &[u8; 12], result: &[u8; 12], bit: u8, ops: &[Transform]) -> Option<Bit> {
    let mut best = None;
    for &transform in ops {
        if best.is_some_and(|b: Bit| b.cost < transform.bytes()) {
            continue;
        }
        let data = key.map(|k| transform.eval(k));
        let mut lo = [255; 2];
        let mut hi = [0; 2];
        let mut keep = true;
        let mut mask = true;
        for i in 0..12 {
            let v = data[i];
            let goal = result[i] & bit;
            let side = usize::from(goal != 0);
            lo[side] = lo[side].min(v);
            hi[side] = hi[side].max(v);
            keep &= v == goal;
            mask &= v & bit == goal;
        }
        let choose = if keep {
            Select::Keep
        } else if mask {
            Select::Mask
        } else if hi[1] < lo[0] {
            Select::Less(lo[0])
        } else if hi[0] < lo[1] {
            Select::AtLeast(lo[1])
        } else if lo[1] == hi[1] && (0..12).all(|i| (data[i] == lo[1]) == (result[i] & bit != 0)) {
            Select::Equal(lo[1])
        } else if lo[0] == hi[0] && (0..12).all(|i| (data[i] != lo[0]) == (result[i] & bit != 0)) {
            Select::Different(lo[0])
        } else {
            continue;
        };
        let cost = transform.bytes()
            + match choose {
                Select::Keep => 0,
                Select::Mask => 4,
                _ => 8 + mask_bytes(bit),
            };
        let candidate = Bit {
            cost,
            transform,
            select: choose,
            bit,
        };
        if best.is_none_or(|b| candidate < b) {
            best = Some(candidate)
        }
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Candidate {
    bytes: usize,
    states: [u8; 4],
    slash: u8,
    star: u8,
    inversion: u8,
    hit: u8,
    first: Bit,
    second: Bit,
}

fn main() {
    use Transform::*;
    let mut ops = vec![Key, Neg];
    for m in 1..=31 {
        ops.extend([And(m), Xor(m), NegAnd(m), NegXor(m), AndNeg(m), XorNeg(m)])
    }
    let scale: Vec<u8> = (1..=31).chain([255]).collect();
    let mut smallest = None;
    let mut examined = 0;
    let mut distinct = 0;
    let mut fitting = 0;
    let mut ties = 0;
    let mut both = 0;
    for a in [1, 2, 4, 8] {
        for b in [2, 4, 8, 16] {
            if b <= a {
                continue;
            }
            for first in [a, b, a | b] {
                for second in [a, b, a | b] {
                    if first == second {
                        continue;
                    }
                    let states = [0, first, second, first ^ second];
                    let result = NEXT.map(|j| states[j]);
                    for &slash in &scale {
                        for &star in &scale {
                            for inversion in 0..4 {
                                examined += 1;
                                let key: [u8; 12] = std::array::from_fn(|i| {
                                    let l = if (i % 3 == 1) ^ (inversion & 1 != 0) {
                                        slash
                                    } else {
                                        0
                                    };
                                    let r = if (i % 3 == 2) ^ (inversion & 2 != 0) {
                                        star
                                    } else {
                                        0
                                    };
                                    states[i / 3] ^ l ^ r
                                });
                                if (0..12).any(|i| {
                                    (0..i).any(|j| {
                                        key[i] == key[j]
                                            && (result[i] != result[j] || i == 10 || j == 10)
                                    })
                                }) {
                                    continue;
                                }
                                distinct += 1;
                                let Some(low) = best(&key, &result, a, &ops) else {
                                    continue;
                                };
                                let Some(high) = best(&key, &result, b, &ops) else {
                                    continue;
                                };
                                both += 1;
                                // Fixed template: copy the input; test two classes and scale;
                                // XOR twice; test for hit and add; copy the key, process each
                                // part in place, then OR. No compaction across these boundaries.
                                let bytes = 3
                                    + 16
                                    + mask_bytes(slash)
                                    + mask_bytes(star)
                                    + 6
                                    + 11
                                    + 3
                                    + low.cost
                                    + high.cost
                                    + 3;
                                if bytes > 114 {
                                    continue;
                                }
                                fitting += 1;
                                let c = Candidate {
                                    bytes,
                                    states,
                                    slash,
                                    star,
                                    inversion,
                                    hit: key[10],
                                    first: low,
                                    second: high,
                                };
                                if smallest.is_none_or(|v: Candidate| bytes < v.bytes) {
                                    ties = 0
                                }
                                if smallest.is_none_or(|v| bytes <= v.bytes) {
                                    ties += 1
                                }
                                if smallest.is_none_or(|v| c < v) {
                                    smallest = Some(c)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{examined} examined, {distinct} unambiguous, {both} two selectors, {fitting} fit, {ties} tied keys");
    println!(
        "{:#?}",
        smallest.expect("no candidate in the declared family")
    );
}
