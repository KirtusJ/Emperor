//! Whole numbers with names in them: `c + a·x + b·y`. All arithmetic is exact or refused.
use alloc::vec::Vec;

/// A constant and terms, sorted by name, none of them zero.
#[derive(Clone, PartialEq, Eq, Debug, Default, Hash, PartialOrd, Ord)]
pub struct Sum {
    pub c: i128,
    pub t: Vec<(u32, i128)>,
}
/// Numbers stay below this, so that no product or sum in [`Sum::plus`] can overflow.
const LIMIT: i128 = 1 << 100;
fn small(v: i128) -> Option<i128> {
    if -LIMIT < v && v < LIMIT { Some(v) } else { None }
}

impl Sum {
    pub fn number(c: i128) -> Sum { Sum { c, t: Vec::new() } }
    pub fn name(x: u32) -> Sum { Sum { c: 0, t: alloc::vec![(x, 1)] } }
    pub fn is_number(&self) -> bool { self.t.is_empty() }
    pub fn of(&self, x: u32) -> i128 { self.t.iter().find(|t| t.0 == x).map_or(0, |t| t.1) }
    /// self + k · other
    pub fn plus(&self, other: &Sum, k: i128) -> Option<Sum> {
        let add = |a: i128, b: i128| b.checked_mul(k).and_then(|b| a.checked_add(b)).and_then(small);
        let mut t = Vec::with_capacity(self.t.len() + other.t.len());
        let (mut i, mut j) = (0, 0);
        loop {
            let (x, v) = match (self.t.get(i), other.t.get(j)) {
                (None, None) => break,
                (Some(a), Some(b)) if a.0 == b.0 => { i += 1; j += 1; (a.0, add(a.1, b.1)?) }
                (Some(a), b) if b.is_none_or(|b| a.0 < b.0) => { i += 1; (a.0, a.1) }
                (_, Some(b)) => { j += 1; (b.0, add(0, b.1)?) }
                (Some(_), None) => unreachable!(),
            };
            if v != 0 { t.push((x, v)) }
        }
        Some(Sum { c: add(self.c, other.c)?, t })
    }
    pub fn add(&self, o: &Sum) -> Option<Sum> { self.plus(o, 1) }
    pub fn sub(&self, o: &Sum) -> Option<Sum> { self.plus(o, -1) }
    pub fn times(&self, k: i128) -> Option<Sum> { Sum::default().plus(self, k) }
    pub fn shift(&self, k: i128) -> Option<Sum> { self.plus(&Sum::number(k), 1) }
    /// Each name replaced by what `f` says.
    pub fn replace(&self, f: impl Fn(u32) -> Option<Sum>) -> Option<Sum> {
        let mut s = Sum::number(self.c);
        for &(x, a) in &self.t { s = s.plus(&f(x)?, a)?; }
        Some(s)
    }
    /// The same modulo 2^64.
    pub fn same_word(&self, o: &Sum) -> bool {
        self == o || self.sub(o).is_some_and(|d| d.c & 0xffff_ffff_ffff_ffff == 0 && d.t.iter().all(|t| t.1 & 0xffff_ffff_ffff_ffff == 0))
    }
    /// For "this is not negative": divided by what divides all terms, the constant rounded down. True of whole numbers.
    pub fn tight(mut self) -> Sum {
        let g = self.t.iter().fold(0, |g, t| gcd(g, t.1.unsigned_abs()));
        if g > 1 {
            for t in &mut self.t { t.1 /= g as i128 }
            self.c = self.c.div_euclid(g as i128);
        }
        self
    }
}
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 { (a, b) = (b, a % b) }
    a
}
