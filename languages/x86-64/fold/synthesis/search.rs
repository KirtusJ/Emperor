//! Stochastic search over well-typed ER01 bodies and state representations.
//!
//! Metropolis steps on `errors on sampled inputs + estimated time`, as in
//! Schkufza, Sharma and Aiken (ASPLOS 2013). A candidate with no sampled error
//! runs on all states and bytes. Its first failing bytes join the sample.
use crate::{ir::*, policy::Policy};

fn body_size(p: &[Op]) -> usize {
    p.iter().map(Op::size).sum()
}

pub struct Random(pub u64);
impl Random {
    pub fn word(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let x = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        x ^ (x >> 32)
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.word() >> 16) % n as u64) as usize
    }
    fn unit(&mut self) -> f64 {
        (self.word() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.below(v.len())]
    }
}

const COLUMNS: usize = 64;
const CELLS: usize = 16 * COLUMNS;

/// One value per sampled (state, input) pair.
#[repr(align(64))]
#[derive(Clone)]
struct Lanes([[u8; CELLS]; 4]);

struct Sample {
    byte: [u8; COLUMNS],
    states: usize,
    next: [u8; CELLS],
    event: [u8; CELLS],
    /// Rare outcomes count for more. Otherwise a program that ignores its
    /// input scores well on a policy that mostly returns to one state.
    weight: [u8; CELLS],
    total: u32,
}

impl Sample {
    fn new(p: &Policy, r: &mut Random) -> Self {
        // Every class gets a share. Ends of runs are the likely mistakes.
        let mut pools: Vec<Vec<u8>> = vec![vec![]; p.classes];
        for x in 0..=255u8 {
            let c = p.class[x as usize];
            let edge =
                x == 0 || x == 255 || p.class[x as usize - 1] != c || p.class[x as usize + 1] != c;
            if edge {
                pools[c as usize].push(x);
            }
        }
        let mut s = Self {
            byte: [0; COLUMNS],
            states: p.states,
            next: [0; CELLS],
            event: [0; CELLS],
            weight: [1; CELLS],
            total: 0,
        };
        for i in 0..COLUMNS {
            let c = i % p.classes.min(COLUMNS);
            s.byte[i] = match pools[c].pop() {
                Some(x) => x,
                None => {
                    let all: Vec<u8> = (0..=255)
                        .filter(|&x| p.class[x as usize] == c as u8)
                        .collect();
                    r.pick(&all)
                }
            };
        }
        s.fill(p);
        s
    }
    fn fill(&mut self, p: &Policy) {
        for q in 0..p.states {
            for j in 0..COLUMNS {
                let (t, v) = p.cell[q][self.byte[j] as usize];
                self.next[q * COLUMNS + j] = t;
                self.event[q * COLUMNS + j] = u8::from(v);
            }
        }
        let n = p.states * COLUMNS;
        let mut count = [0usize; 32];
        let key = |s: &Self, i: usize| usize::from(s.next[i] & 15) * 2 + usize::from(s.event[i]);
        (0..n).for_each(|i| count[key(self, i)] += 1);
        let kinds = count.iter().filter(|&&c| c > 0).count();
        for i in 0..n {
            self.weight[i] = (n / (kinds * count[key(self, i)])).clamp(1, 21) as u8;
        }
        self.total = self.weight[..n].iter().map(|&w| u32::from(w)).sum();
    }
}

fn zip(a: &mut [u8], b: &[u8], f: impl Fn(u8, u8) -> u8) {
    for (a, b) in a.iter_mut().zip(b) {
        *a = f(*a, *b);
    }
}

impl Lanes {
    fn run(&mut self, p: &[Op], s: &Sample, code: &[u8; 16]) {
        let n = s.states * COLUMNS;
        for q in 0..s.states {
            self.0[X][q * COLUMNS..][..COLUMNS].copy_from_slice(&s.byte);
            self.0[Y][q * COLUMNS..][..COLUMNS].fill(code[q]);
        }
        let mut hold = [0u8; CELLS];
        let tmp = &mut hold;
        for op in p {
            match *op {
                Op::Copy(x, y) => self.0.copy_within(y..y + 1, x),
                Op::Neg(x) => self.0[x][..n]
                    .iter_mut()
                    .for_each(|v| *v = v.wrapping_neg()),
                Op::Logic(k, x, a) => {
                    match a {
                        Arg::Reg(y) => tmp[..n].copy_from_slice(&self.0[y][..n]),
                        Arg::Imm(v) => tmp[..n].fill(v),
                    }
                    let d = &mut self.0[x][..n];
                    match k {
                        0 => zip(d, &tmp[..n], |a, b| a & b),
                        1 => zip(d, &tmp[..n], |a, b| a | b),
                        _ => zip(d, &tmp[..n], |a, b| a ^ b),
                    }
                }
                Op::Set(x, a, cc, z) => {
                    match a {
                        Arg::Reg(y) => tmp[..n].copy_from_slice(&self.0[y][..n]),
                        Arg::Imm(v) => tmp[..n].fill(v),
                    }
                    self.0.copy_within(x..x + 1, z);
                    let d = &mut self.0[z][..n];
                    match cc {
                        0 => zip(d, &tmp[..n], |a, b| u8::from(a < b)),
                        1 => zip(d, &tmp[..n], |a, b| u8::from(a >= b)),
                        2 => zip(d, &tmp[..n], |a, b| u8::from(a == b)),
                        3 => zip(d, &tmp[..n], |a, b| u8::from(a != b)),
                        4 => zip(d, &tmp[..n], |a, b| u8::from(a <= b)),
                        _ => zip(d, &tmp[..n], |a, b| u8::from(a > b)),
                    }
                }
                Op::Emit(y) => self.0.copy_within(y..y + 1, 3),
                Op::Bank(ref f, _) => {
                    let row: [u8; COLUMNS] = core::array::from_fn(|j| f[s.byte[j] as usize]);
                    for z in self.0[Z][..n].chunks_mut(COLUMNS) {
                        z.copy_from_slice(&row);
                    }
                }
                Op::Window {
                    base,
                    shift,
                    mask,
                    miss,
                } => {
                    let mut row = [0u8; COLUMNS];
                    for j in 0..COLUMNS {
                        let d = u32::from(s.byte[j]).wrapping_sub(u32::from(base));
                        row[j] = if d < 4 << shift {
                            (mask >> (8 * (d >> shift))) as u8
                        } else {
                            0
                        };
                    }
                    let (x, rest) = self.0.split_at_mut(1);
                    for (x, y) in x[0][..n]
                        .chunks_mut(COLUMNS)
                        .zip(rest[0][..n].chunks(COLUMNS))
                    {
                        for j in 0..COLUMNS {
                            x[j] = (row[j] >> (y[j] & 7) & 1) ^ u8::from(miss);
                        }
                    }
                }
                Op::Replace(w) => {
                    for v in &mut self.0[Y][..n] {
                        *v = (w >> (4 * u32::from(*v & 7)) & 15) as u8;
                    }
                }
            }
        }
    }
    /// Wrong bits in the next state, and three for a wrong event. With `loose`,
    /// the right state in another lane is nearly right, as in STOKE.
    fn errors(&self, s: &Sample, want: &[u8; CELLS], loose: bool) -> u32 {
        if !loose {
            return self.errors_at(s, want, Y);
        }
        let away = s.total / 16;
        let other = self.errors_at(s, want, X).min(self.errors_at(s, want, Z));
        self.errors_at(s, want, Y).min(other + away)
    }
    fn errors_at(&self, s: &Sample, want: &[u8; CELLS], lane: usize) -> u32 {
        let n = s.states * COLUMNS;
        let mut total = 0;
        for q in (0..n).step_by(COLUMNS) {
            let (y, v) = (&self.0[lane][q..q + COLUMNS], &self.0[3][q..q + COLUMNS]);
            let (t, u) = (&want[q..q + COLUMNS], &s.event[q..q + COLUMNS]);
            let w = &s.weight[q..q + COLUMNS];
            let mut part = [0u8; COLUMNS];
            for j in 0..COLUMNS {
                let d = y[j] ^ t[j];
                part[j] = (d.count_ones() as u8 + u8::from(d != 0) + 3 * (v[j] ^ u[j])) * w[j];
            }
            total += part.iter().map(|&p| u32::from(p)).sum::<u32>();
        }
        total
    }
}

/// All states and bytes under one representation. Returns a failing byte.
pub(crate) fn failure(p: &[Op], policy: &Policy, code: &[u8; 16]) -> Option<u8> {
    let mut lanes = Lanes([[0; CELLS]; 4]);
    for part in 0..4u16 {
        let mut s = Sample {
            byte: core::array::from_fn(|j| (part * 64) as u8 + j as u8),
            states: policy.states,
            next: [0; CELLS],
            event: [0; CELLS],
            weight: [1; CELLS],
            total: 0,
        };
        s.fill(policy);
        lanes.run(p, &s, code);
        for i in 0..policy.states * COLUMNS {
            if lanes.0[Y][i] != code[s.next[i] as usize] || lanes.0[3][i] != s.event[i] {
                return Some(s.byte[i % COLUMNS]);
            }
        }
    }
    None
}

#[derive(Clone)]
pub struct Found {
    pub ops: Vec<Op>,
    pub code: [u8; 16],
}

#[derive(Clone, Copy)]
pub struct Settings {
    /// 4 for size, 0 for time.
    pub small: bool,
    pub steps: u64,
    pub max_ops: usize,
}

impl Settings {
    pub fn score(&self, p: &[Op]) -> i32 {
        let c = cost(p);
        if self.small {
            c.bytes * 4 + c.chain
        } else {
            (4 * c.chain).max(c.uops) * 8 + c.uops * 2 + c.bytes / 8
        }
    }
}

struct Mutator<'a> {
    policy: &'a Policy,
    imms: Vec<u8>,
}

impl Mutator<'_> {
    fn new(policy: &Policy) -> Mutator<'_> {
        let mut imms: Vec<u8> = vec![1, 2, 3, 4, 7, 8, 15, 16, 254, 255];
        for x in 1..=255u8 {
            if policy.class[x as usize] != policy.class[x as usize - 1] {
                imms.extend([x, x, x - 1, x ^ (x - 1)]);
            }
        }
        Mutator { policy, imms }
    }
    fn imm(&self, r: &mut Random, code: &[u8; 16]) -> u8 {
        let e = |r: &mut Random| code[r.below(self.policy.states)];
        match r.below(8) {
            0..=2 => r.pick(&self.imms),
            3 => e(r),
            4 => e(r) ^ e(r),
            5 => r.pick(&self.imms) ^ r.pick(&self.imms),
            6 => 1 << r.below(8),
            _ => r.word() as u8,
        }
    }
    fn arg(&self, r: &mut Random, code: &[u8; 16]) -> Arg {
        if r.below(2) == 0 {
            Arg::Reg(r.below(3))
        } else {
            Arg::Imm(self.imm(r, code))
        }
    }
    fn fresh(&self, r: &mut Random, code: &[u8; 16]) -> Op {
        let x = r.below(3);
        match r.below(20) {
            0..=3 => Op::Copy(x, r.below(3)),
            4 | 5 => Op::Neg(x),
            6..=12 => Op::Logic(r.below(3) as u8, x, self.arg(r, code)),
            13..=16 => Op::Set(x, self.arg(r, code), r.below(6) as u8, r.below(3)),
            17 => {
                let labels: Vec<u8> = (0..self.policy.classes)
                    .map(|_| r.pick(&[0, 0, 1, 2, 4, 7, 8, 15]))
                    .collect();
                let f: Box<[u8; 256]> = Box::new(core::array::from_fn(|x| {
                    labels[self.policy.class[x] as usize]
                }));
                let n = rows(&f).len();
                Op::Bank(f, n)
            }
            18 => {
                let shift = r.below(7) as u8;
                Op::Window {
                    base: (r.pick(&self.imms) as u32).min(256 - (4 << shift)) as u8,
                    shift,
                    mask: r.word() as u32,
                    miss: r.below(2) == 0,
                }
            }
            _ => Op::Replace(r.word() as u32),
        }
    }
    fn tweak(&self, op: &mut Op, r: &mut Random, code: &[u8; 16]) {
        let near = |v: u8, r: &mut Random| match r.below(4) {
            0 => v ^ 1 << r.below(8),
            1 => v.wrapping_add(1),
            2 => v.wrapping_sub(1),
            _ => self.imm(r, code),
        };
        match op {
            Op::Copy(x, y) => {
                if r.below(2) == 0 {
                    *x = r.below(3)
                } else {
                    *y = r.below(3)
                }
            }
            Op::Neg(x) | Op::Emit(x) => *x = r.below(3),
            Op::Logic(k, x, a) => match r.below(5) {
                0 => *k = r.below(3) as u8,
                1 => *x = r.below(3),
                2 => *a = self.arg(r, code),
                _ => {
                    if let Arg::Imm(v) = a {
                        *v = near(*v, r)
                    } else {
                        *a = Arg::Reg(r.below(3))
                    }
                }
            },
            Op::Set(x, a, k, z) => match r.below(6) {
                0 => *k = r.below(6) as u8,
                1 => *x = r.below(3),
                2 => *z = r.below(3),
                3 => *a = self.arg(r, code),
                _ => {
                    if let Arg::Imm(v) = a {
                        *v = near(*v, r)
                    } else {
                        *a = Arg::Reg(r.below(3))
                    }
                }
            },
            Op::Bank(f, n) => {
                // Relabel a class, or exchange two.
                let c = r.below(self.policy.classes) as u8;
                let find = |c: u8| self.policy.class.iter().position(|&k| k == c).unwrap();
                let old = f[find(c)];
                let new = match r.below(4) {
                    0 => 0,
                    1 => r.below(16) as u8,
                    2 => old ^ 1 << r.below(4),
                    _ => f[find(r.below(self.policy.classes) as u8)],
                };
                for x in 0..256 {
                    if self.policy.class[x] == c {
                        f[x] = new
                    }
                }
                *n = rows(f).len();
            }
            Op::Window {
                base,
                shift,
                mask,
                miss,
            } => {
                match r.below(6) {
                    0 => *base = self.imm(r, code),
                    1 => *shift = r.below(7) as u8,
                    2 => *miss = !*miss,
                    _ => *mask ^= 1 << r.below(32),
                }
                *base = u32::from(*base).min(256 - (4 << *shift)) as u8;
            }
            Op::Replace(w) => {
                let j = 4 * r.below(8);
                *w = *w & !(15 << j)
                    | (if r.below(2) == 0 {
                        r.below(16) as u32
                    } else {
                        u32::from(code[r.below(self.policy.states)] & 15)
                    }) << j;
            }
        }
    }
    /// Branch-free selection takes several rules that are useless apart.
    fn idiom(&self, f: &mut Found, r: &mut Random) {
        let a = r.below(3);
        let (b, c) = ((a + 1 + r.below(2)) % 3, r.below(3));
        let mut v = vec![];
        if r.below(2) == 0 {
            v.push(Op::Set(
                r.below(3),
                self.arg(r, &f.code),
                r.below(6) as u8,
                c,
            ));
        }
        v.push(Op::Neg(c));
        match r.below(3) {
            // a & mask, or b where the mask is clear and a where it is set
            0 => v.push(Op::Logic(r.below(2) as u8, a, Arg::Reg(c))),
            1 => v.extend([
                Op::Logic(2, a, Arg::Reg(b)),
                Op::Logic(0, a, Arg::Reg(c)),
                Op::Logic(2, b, Arg::Reg(a)),
            ]),
            _ => v.extend([
                Op::Logic(0, c, self.arg(r, &f.code)),
                Op::Logic(2, a, Arg::Reg(c)),
            ]),
        }
        if r.below(4) == 0 {
            v.insert(0, Op::Replace(r.word() as u32));
        }
        let i = r.below(f.ops.len() + 1);
        f.ops.splice(i..i, v);
    }
    fn step(&self, f: &mut Found, r: &mut Random, max_ops: usize) {
        let n = f.ops.len();
        if n + 5 < max_ops && r.below(24) == 0 {
            return self.idiom(f, r);
        }
        match r.below(16) {
            0..=1 if n < max_ops => {
                let op = self.fresh(r, &f.code);
                f.ops.insert(r.below(n + 1), op);
            }
            2..=3 => {
                let i = r.below(n);
                if !matches!(f.ops[i], Op::Emit(_)) {
                    f.ops.remove(i);
                }
            }
            4..=5 => {
                let i = r.below(n);
                if !matches!(f.ops[i], Op::Emit(_)) {
                    f.ops[i] = self.fresh(r, &f.code);
                }
            }
            6..=7 => f.ops.swap(r.below(n), {
                let k = r.below(n);
                k
            }),
            8 => {
                let i = r.below(n);
                let op = f.ops.remove(i);
                f.ops.insert(r.below(n), op);
            }
            9 => {
                // State zero is fixed at byte zero by the representation format.
                let k = self.policy.states;
                if k > 1 {
                    let a = 1 + r.below(k - 1);
                    let b = 1 + r.below(k - 1);
                    if r.below(3) == 0 {
                        f.code.swap(a, b);
                    } else {
                        let v = match r.below(4) {
                            0 => f.code[a] ^ 1 << r.below(8),
                            1 => r.below(16) as u8,
                            2 => self.imm(r, &f.code),
                            _ => f.code[a] ^ f.code[b],
                        };
                        if !f.code[..k].contains(&v) {
                            f.code[a] = v;
                        }
                    }
                }
            }
            _ => {
                let i = r.below(n);
                self.tweak(&mut f.ops[i], r, &f.code);
            }
        }
    }
}

/// Shorten or speed up a correct program. Never returns a worse one.
pub fn refine(policy: &Policy, start: &Found, set: &Settings, r: &mut Random) -> Found {
    let mut f = anneal(policy, Some(start), true, set, r).1;
    // Random deletion can miss a rule that does nothing.
    while let Some(g) = (0..f.ops.len()).find_map(|i| {
        let mut g = f.clone();
        g.ops.remove(i);
        (typed(&g.ops)
            && set.score(&g.ops) < set.score(&f.ops)
            && failure(&g.ops, policy, &g.code).is_none())
        .then_some(g)
    }) {
        f = g;
    }
    f
}

/// Look for a first correct program. Most attempts fail and success times vary
/// widely, so make many short ones and reheat those that came closest.
pub fn first(policy: &Policy, set: &Settings, attempts: usize, r: &mut Random) -> Option<Found> {
    if policy.states > 16 || policy.classes > COLUMNS {
        return None;
    }
    let mut pool: Vec<(u32, Found)> = vec![];
    for i in 0..attempts {
        let old = (i >= POOL && i % 4 != 0).then(|| r.below(pool.len()));
        let (err, f) = anneal(policy, old.map(|k| &pool[k].1), false, set, r);
        if err == 0 {
            return Some(f);
        }
        match old {
            Some(k) if err <= pool[k].0 => pool[k] = (err, f),
            Some(_) => {}
            None => pool.push((err, f)),
        }
        pool.sort_by_key(|p| p.0);
        pool.truncate(POOL);
    }
    None
}
const POOL: usize = 8;

/// One Metropolis run. From a `correct` start this minimizes the score. Otherwise time hardly
/// counts and the first program to pass the complete check ends the run.
/// Otherwise the result has the fewest sampled errors seen.
fn anneal(
    policy: &Policy,
    start: Option<&Found>,
    correct: bool,
    set: &Settings,
    r: &mut Random,
) -> (u32, Found) {
    let m = Mutator::new(policy);
    let mut s = Sample::new(policy, r);
    let mut now = start.cloned().unwrap_or_else(|| {
        let mut code = [0; 16];
        for q in 1..policy.states {
            code[q] = q as u8;
        }
        let mut f = Found {
            ops: vec![Op::Set(X, Arg::Imm(r.pick(&m.imms)), 2, X), Op::Emit(X)],
            code,
        };
        for _ in 0..200 {
            let old = f.clone();
            m.step(&mut f, r, 14);
            if !typed(&f.ops) || body_size(&f.ops) > MAX_BODY {
                f = old
            }
        }
        f
    });
    let mut lanes = Box::new(Lanes([[0; CELLS]; 4]));
    // The encoded target changes only with the representation or the sample.
    let mut want = Box::new([0u8; CELLS]);
    let mut current = None;
    let mut measure = |f: &Found, s: &Sample, version: usize| {
        if current != Some((f.code, version)) {
            for (w, t) in want[..policy.states * COLUMNS].iter_mut().zip(&s.next) {
                *w = f.code[*t as usize];
            }
            current = Some((f.code, version));
        }
        lanes.run(&f.ops, s, &f.code);
        lanes.errors(s, &want, !correct)
    };
    let (mut best, mut best_score) = (now.clone(), set.score(&now.ops));
    let mut err = measure(&now, &s, 0);
    let mut work = set.score(&now.ops);
    let mut replaced = 0;
    let mut low = err;
    let hot = if correct {
        r.pick(&[160.0, 500.0, 1500.0])
    } else {
        r.pick(&[60.0, 120.0, 300.0, 1000.0])
    };
    // One wrong cell in a hundred costs about as much as four cycles.
    let price = 12_000.0 / f64::from(s.total);
    let pressure = if correct { 1.0 } else { r.pick(&[0.03, 0.1]) };
    let total = |e: u32, w: i32| f64::from(e) * price + pressure * f64::from(w);
    for i in 0..set.steps {
        let progress = i as f64 / set.steps as f64;
        let heat = hot * (0.02f64).powf(progress);
        let mut next = now.clone();
        m.step(&mut next, r, set.max_ops);
        if r.below(4) == 0 {
            m.step(&mut next, r, set.max_ops)
        }
        if !typed(&next.ops) || body_size(&next.ops) > MAX_BODY {
            continue;
        }
        let w = set.score(&next.ops);
        // Skip the evaluation when no error count could be accepted.
        let bound = total(err, work) - heat * r.unit().max(1e-300).ln();
        if pressure * f64::from(w) > bound {
            continue;
        }
        let mut e = measure(&next, &s, replaced);
        if total(e, w) > bound {
            continue;
        }
        if e == 0 && (!correct || w < best_score) {
            match failure(&next.ops, policy, &next.code) {
                None if !correct => return (0, next),
                None => (best, best_score) = (next.clone(), w),
                Some(x) => {
                    // The other members of this class cover for the replaced column.
                    let c = policy.class[x as usize];
                    let same: Vec<usize> = (0..COLUMNS)
                        .filter(|&j| policy.class[s.byte[j] as usize] == c)
                        .collect();
                    s.byte[same[replaced % same.len()]] = x;
                    replaced += 1;
                    s.fill(policy);
                    e = measure(&next, &s, replaced);
                }
            }
        }
        (now, err, work) = (next, e, w);
        if !correct && err < low {
            (best, low) = (now.clone(), err);
        }
    }
    (low.max(1), best)
}

/// A representation implied by an accepted program, following Splendida's search.
pub fn represent(p: &[Op], policy: &Policy) -> Option<[u8; 16]> {
    if policy.states > 16 || policy.classes > COLUMNS {
        return None;
    }
    let mut code = [0; 16];
    let mut known = 1u32;
    let mut queue = vec![0];
    while let Some(q) = queue.pop() {
        for x in 0..=255u8 {
            let mut one = Lanes([[0; CELLS]; 4]);
            let s = Sample {
                byte: [x; COLUMNS],
                states: 1,
                next: [0; CELLS],
                event: [0; CELLS],
                weight: [1; CELLS],
                total: 0,
            };
            one.run(p, &s, &[code[q]; 16]);
            let t = policy.cell[q][x as usize].0 as usize;
            if known >> t & 1 == 0 {
                known |= 1 << t;
                code[t] = one.0[Y][0];
                queue.push(t);
            }
        }
    }
    (known.count_ones() as usize == policy.states && failure(p, policy, &code).is_none())
        .then_some(code)
}

#[cfg(test)]
pub fn step(p: &[Op], state: u8, byte: u8) -> (u8, bool) {
    let mut one = Lanes([[0; CELLS]; 4]);
    let s = Sample {
        byte: [byte; COLUMNS],
        states: 1,
        next: [0; CELLS],
        event: [0; CELLS],
        weight: [1; CELLS],
        total: 0,
    };
    one.run(p, &s, &[state; 16]);
    (one.0[Y][0], one.0[3][0] == 1)
}

#[cfg(test)]
pub fn wander(policy: &Policy, steps: usize, r: &mut Random) -> Vec<Op> {
    let m = Mutator::new(policy);
    let mut f = Found {
        ops: vec![Op::Set(X, Arg::Imm(9), 2, X), Op::Emit(X)],
        code: core::array::from_fn(|i| i as u8),
    };
    for _ in 0..steps {
        let mut g = f.clone();
        m.step(&mut g, r, 20);
        // Keep some ill-typed programs so that refusal is compared too.
        if typed(&g.ops) || r.below(300) == 0 {
            f = g
        }
    }
    f.ops
}
