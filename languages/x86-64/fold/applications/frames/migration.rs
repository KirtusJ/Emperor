//! Switch a replayed prefix to detailed state without consulting old bytes.
use super::{io, Abi, Entry, Read, Stream, Write};
use splendida::{
    cascade::{check, Inputs, Quotient},
    fold::stream::Transfer,
};
pub(crate) const INPUTS: Inputs<'static> = Inputs {
    left: include_bytes!("escape.ft01"),
    clear: include_bytes!("clear.ft01"),
    raised: include_bytes!("raised.ft01"),
};
pub(crate) fn policies() -> io::Result<(Quotient<'static>, Quotient<'static>)> {
    let compact = check(
        INPUTS,
        include_bytes!("spans.ft01"),
        include_bytes!("spans.fc01"),
    )
    .map_err(|_| io::Error::other("invalid compact representation"))?;
    let detailed = check(
        INPUTS,
        include_bytes!("detail/spans.ft01"),
        include_bytes!("detail/spans.fc01"),
    )
    .map_err(|_| io::Error::other("invalid detailed representation"))?;
    Ok((compact, detailed))
}

fn next(r: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    loop {
        match r.read(buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            x => return x,
        }
    }
}

fn scan(s: &mut Stream<'_>, e: &Entry, chunk: &[u8]) -> io::Result<()> {
    s.check(e.proof(), s.offset(), chunk, |r| e.report(r))
        .map_err(|_| io::Error::other("count or final state disagrees"))
}

/// Report the first byte boundary at which every compatible detailed
/// destination agrees. The accepted suffix is audited in the usual way.
pub(crate) fn describe(mut r: impl Read, mut w: impl Write, at: u64, abi: Abi) -> io::Result<()> {
    let compact = Entry::check(abi).ok_or_else(|| io::Error::other("compact binding"))?;
    let detail = Entry::detail(abi).ok_or_else(|| io::Error::other("detailed binding"))?;
    let (f, g) = policies()?;
    let target = g
        .bind(detail.proof())
        .map_err(|_| io::Error::other("destination policy"))?;
    let mut s = Stream::new(compact.proof()).map_err(|_| io::Error::other("initial table"))?;
    let mut buf = [0u8; 8191];
    while s.offset() < at {
        let room = (at - s.offset()).min(buf.len() as u64) as usize;
        let n = next(&mut r, &mut buf[..room])?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "requested offset is past end of input",
            ));
        }
        scan(&mut s, &compact, &buf[..n])?;
    }
    let mut moving = s
        .transfer(&f, &target)
        .map_err(|_| io::Error::other("source policy"))?;
    let mut tail = &[][..];
    let ready = loop {
        match moving {
            Transfer::Ready(x) => break x,
            Transfer::Pending(q) => {
                let n = next(&mut r, &mut buf)?;
                if n == 0 {
                    // Show the two possibilities without guessing a diagnostic.
                    let mut options = q.possible();
                    let (Some(a), Some(b), None) = (options.next(), options.next(), options.next())
                    else {
                        return Err(io::Error::other("unexpected candidate set"));
                    };
                    writeln!(w,"{{\"status\":\"pending\",\"bytes\":{},\"count\":{},\"candidates\":[{a},{b}]}}",q.offset(),q.events())?;
                    return w.flush();
                }
                (moving, tail) = q
                    .advance(q.offset(), &buf[..n])
                    .map_err(|_| io::Error::other("handoff failed"))?;
            }
        }
    };
    let mut d = ready
        .open()
        .map_err(|_| io::Error::other("destination table"))?;
    let when = d.offset();
    if !tail.is_empty() {
        scan(&mut d, &detail, tail)?
    }
    loop {
        let n = next(&mut r, &mut buf)?;
        if n == 0 {
            break;
        }
        scan(&mut d, &detail, &buf[..n])?;
    }
    let mut pairs = g.pairs(d.state());
    let (Some((pending, size)), None) = (pairs.next(), pairs.next()) else {
        return Err(io::Error::other("ambiguous final state"));
    };
    // Size 0 means no leading flag. Other codes store min(length,4)+1.
    let len = size
        .checked_sub(1)
        .map_or_else(|| "null".to_owned(), |n| n.to_string());
    writeln!(w,"{{\"status\":\"ready\",\"bytes\":{},\"count\":{},\"exact_at\":{when},\"escape_bit\":{},\"length_capped\":{len}}}",d.offset(),d.events(),pending!=0)?;
    w.flush()
}
