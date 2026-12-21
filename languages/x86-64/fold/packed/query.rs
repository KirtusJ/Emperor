//! Locate one stream event. Per chunk, count once and descend only if
//! the requested event occurs here. Both cursor and offset commit together.
use super::{Binding, Cursor, Failure};

#[test]
fn counters_at_limits() {
    use super::{claims, Abi, Aligned, Layout, Report};
    let stops = b"FT01\0\0\0\x01\xff\0\0";
    let mut raw = Aligned([0; 1024]);
    raw.0.copy_from_slice(
        claims::derive(claims::Layout::P32, stops)
            .unwrap()
            .as_bytes(),
    );
    let b = Binding::check(Layout::P32, Abi::SystemV, stops, &raw.0).unwrap();
    let mut query = b.query(u64::MAX - 1);
    query.prefix.view = Report {
        length: u64::MAX - 1,
        count: u64::MAX - 1,
        state: 0,
    };
    let before = query.report();
    assert_eq!(query.push(&[0, 0]), Err(Failure::Overflow));
    assert_eq!(query.report(), before);
    let last = query.push(&[0]).unwrap();
    assert_eq!(last.offset, Some(u64::MAX - 1));
    assert_eq!(query.push(&[0]), Err(Failure::Overflow));
    assert_eq!(query.report(), last);
    assert_eq!(query.prefix.select(&[0], 0), Ok(Some(0)));
}
pub use splendida::events::Observation;

#[derive(Debug)]
pub struct Query<'a> {
    prefix: Cursor<'a>,
    ordinal: u64,
    found: Option<u64>,
}

impl<'a> Binding<'a> {
    /// Begin a new zero-based query over the stream, starting in state zero.
    pub fn query(self, ordinal: u64) -> Query<'a> {
        Query {
            prefix: self.start(),
            ordinal,
            found: None,
        }
    }
}

impl<'a> Query<'a> {
    pub fn report(&self) -> Observation {
        let r = self.prefix.report();
        Observation {
            length: r.length,
            count: r.count,
            state: r.state,
            offset: self.found,
        }
    }

    pub fn switch(&mut self, binding: Binding<'a>) -> Result<(), Failure> {
        self.prefix.switch(binding)
    }

    /// Offsets are absolute within this query, even across a switch.
    pub fn push(&mut self, input: &[u8]) -> Result<Observation, Failure> {
        let before = self.prefix.report();
        let mut pending = Cursor {
            active: self.prefix.active,
            view: before,
        };
        let after = pending.push(input)?;
        let found = if before.count <= self.ordinal && self.ordinal < after.count {
            let i = self
                .prefix
                .select(input, self.ordinal - before.count)?
                .ok_or(Failure::Report)?;
            if i >= input.len() {
                return Err(Failure::Report);
            }
            Some(
                before
                    .length
                    .checked_add(i as u64)
                    .ok_or(Failure::Overflow)?,
            )
        } else {
            self.found
        };
        self.prefix = pending;
        self.found = found;
        Ok(self.report())
    }
}
