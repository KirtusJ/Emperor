//! Hosted parallel composition of bound EW01 functions. The caller supplies
//! the input, scratch and destination buffers. Scratch is disposable, the output slice has a single commit point.
#![forbid(unsafe_code)]
use emperor_index::{Decision, Index, Outcome, Problem};
use splendida::fold::{
    seams::{Cuts, Error as CutError},
    Table, Transition,
};
use std::thread;

pub const MAX_WORKERS: usize = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Cut(CutError),
    Length,
    Workers,
    Scratch,
    Launch,
    Panicked,
    Native(Problem),
    Count,
    Position,
    State,
    Replay,
    Suffix,
}

/// The inexpensive checks always include count, state, monotonicity and
/// range. Replay also evaluates every policy step and checks the unused slots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Audit {
    Structural,
    Replay,
}

pub struct Parallel<'a> {
    index: &'a Index,
    cuts: Cuts<'a>,
    rows: Vec<[Transition; 256]>,
}

#[derive(Clone, Copy, Default)]
struct Piece {
    base: usize,
    len: usize,
    used: usize,
}

impl<'a> Parallel<'a> {
    /// Bind the particular retained table, immutable code and logical start.
    pub fn bind(index: &'a Index, start: u8) -> Result<Self, Error> {
        let policy = index.evidence().source().table();
        let cuts = Cuts::derive(policy, start).map_err(Error::Cut)?;
        let table = Table::parse(policy).map_err(|_| Error::State)?;
        // Do not search the run-length encoding on every replayed byte.
        // Decode once. Compare the complete cache against the distinct
        // partition-point lookup before exposing a reusable binding.
        let mut rows = Vec::new();
        rows.try_reserve_exact(table.states())
            .map_err(|_| Error::Launch)?;
        for i in 0..table.states() {
            let s = u8::try_from(i).map_err(|_| Error::State)?;
            let row = table.row(s).ok_or(Error::State)?;
            for (x, entry) in (0..=255u8).zip(&row) {
                if table.step(s, x).as_ref() != Some(entry) {
                    return Err(Error::State);
                }
            }
            rows.push(row);
        }
        Ok(Self { index, cuts, rows })
    }
    /// Needs input.len() u32 scratch elements. Even a dense input fits in one
    /// native pass. On return only the indicated scratch prefix is a result.
    pub fn collect(
        &self,
        input: &[u8],
        workers: usize,
        audit: Audit,
        scratch: &mut [u32],
    ) -> Result<Outcome, Error> {
        self.gather(input, workers, audit, scratch, |_, s, data, slots| {
            self.index.positions(s, data, slots).map_err(Error::Native)
        })
    }
    /// On shortage report the exact need. No writes to out precede a successful
    /// gather and capacity check. Scratch may change on any outcome.
    pub fn positions(
        &self,
        input: &[u8],
        workers: usize,
        audit: Audit,
        scratch: &mut [u32],
        out: &mut [u32],
    ) -> Result<Decision, Error> {
        let ready = self.collect(input, workers, audit, scratch);
        publish(ready, scratch, out)
    }
    fn gather<F>(
        &self,
        input: &[u8],
        workers: usize,
        audit: Audit,
        scratch: &mut [u32],
        invoke: F,
    ) -> Result<Outcome, Error>
    where
        F: Fn(usize, u8, &[u8], &mut [u32]) -> Result<Decision, Error> + Sync,
    {
        if !(1..=MAX_WORKERS).contains(&workers) {
            return Err(Error::Workers);
        }
        let n = input.len();
        u32::try_from(n).map_err(|_| Error::Length)?;
        let scratch = scratch.get_mut(..n).ok_or(Error::Scratch)?;
        if n == 0 {
            return Ok(Outcome {
                state: self.cuts.after(&[]),
                count: 0,
            });
        }
        let w = n.min(workers);
        let mut pieces = [Piece::default(); MAX_WORKERS];
        let (q, r) = (n / w, n % w);
        thread::scope(|scope| {
            let mut jobs = Vec::new();
            jobs.try_reserve_exact(w).map_err(|_| Error::Launch)?;
            let mut unused = &mut scratch[..];
            let mut status = Ok(());
            for (k, piece) in pieces[..w].iter_mut().enumerate() {
                // These two formulas divide [0,n) into consecutive intervals.
                // base+len = (k+1)*q + min(k+1,r) <= n.
                let base = k * q + k.min(r);
                let len = q + usize::from(k < r);
                let chunk = &input[base..base + len];
                let (slots, next) = unused.split_at_mut(len);
                unused = next;
                let first = self.cuts.after(&input[..base]);
                let last = self.cuts.after(&input[..base + len]);
                let f = &invoke;
                let worker = move || {
                    // No valid local position equals this marker for n <= u32::MAX.
                    slots.fill(u32::MAX);
                    let Decision::Written(answer) = f(k, first, chunk, slots)? else {
                        return Err(Error::Count);
                    };
                    if last != answer.state {
                        return Err(Error::State);
                    }
                    let used = answer.count as usize;
                    let (hits, tail) = slots.split_at_mut_checked(used).ok_or(Error::Count)?;
                    if audit == Audit::Replay {
                        if tail.iter().any(|x| *x != u32::MAX) {
                            return Err(Error::Suffix);
                        }
                        self.replay(chunk, first, hits, last)?;
                    }
                    let mut prior = None;
                    for x in hits {
                        if *x as usize >= len || prior.is_some_and(|prev| *x <= prev) {
                            return Err(Error::Position);
                        }
                        prior = Some(*x);
                        *x = x.checked_add(base as u32).ok_or(Error::Length)?;
                    }
                    *piece = Piece { base, len, used };
                    Ok(())
                };
                match thread::Builder::new()
                    .stack_size(1024 * 1024)
                    .spawn_scoped(scope, worker)
                {
                    Ok(h) => jobs.push(h),
                    Err(_) => {
                        status = Err(Error::Launch);
                        break;
                    }
                }
            }
            // Join in logical order, including successful spawns before an error.
            for h in jobs {
                let result = h.join().unwrap_or(Err(Error::Panicked));
                status = status.and(result);
            }
            status
        })?;
        let count = compact(&pieces[..w], scratch)?;
        Ok(Outcome {
            state: self.cuts.after(input),
            count,
        })
    }

    fn replay(&self, chunk: &[u8], mut state: u8, hits: &[u32], last: u8) -> Result<(), Error> {
        let mut n = 0;
        for (i, &x) in chunk.iter().enumerate() {
            let t = self.rows.get(usize::from(state)).ok_or(Error::State)?[usize::from(x)];
            if t.event {
                if hits.get(n) != Some(&(i as u32)) {
                    return Err(Error::Replay);
                }
                n += 1;
            }
            state = t.next;
        }
        if n != hits.len() || state != last {
            return Err(Error::Replay);
        }
        Ok(())
    }
}

fn compact(pieces: &[Piece], scratch: &mut [u32]) -> Result<u32, Error> {
    let (mut base, mut dest) = (0usize, 0usize);
    for p in pieces {
        if p.base != base || p.used > p.len || dest > base {
            return Err(Error::Count);
        }
        let end = base.checked_add(p.len).ok_or(Error::Count)?;
        if end > scratch.len() {
            return Err(Error::Count);
        }
        // dest <= base and dest+used <= end. copy_within handles self-overlap.
        // Increasing order means the next live source starts at or after end.
        if p.used != 0 && dest != base {
            scratch.copy_within(base..base + p.used, dest)
        }
        dest += p.used;
        base = end;
    }
    if base != scratch.len() {
        return Err(Error::Count);
    }
    u32::try_from(dest).map_err(|_| Error::Length)
}

fn publish(
    ready: Result<Outcome, Error>,
    scratch: &[u32],
    out: &mut [u32],
) -> Result<Decision, Error> {
    let answer = ready?;
    let n = answer.count as usize;
    let hits = scratch.get(..n).ok_or(Error::Count)?;
    let Some(live) = out.get_mut(..n) else {
        return Ok(Decision::Short {
            needed: answer.count,
        });
    };
    live.copy_from_slice(hits);
    Ok(Decision::Written(answer))
}

#[cfg(test)]
#[path = "parallel_tests.rs"]
mod tests;
