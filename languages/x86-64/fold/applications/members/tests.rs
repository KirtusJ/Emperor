use super::*;
use splendida::fold::{self, stream::Failure, Abi};

// Oracle tracks escape parity. Unmatched slashes outside strings are
// ordinary bytes under the transition contract.
fn progress(initial: u8, input: &[u8]) -> (u8, u32) {
    let mut quoted = initial != 0;
    let mut odd = initial == 2;
    let mut tally = 0;
    for &b in input {
        match b {
            b'\\' if quoted => {
                odd = !odd;
                continue;
            }
            b'"' if !odd => quoted = !quoted,
            b':' if !quoted => tally += 1,
            _ => {}
        }
        odd = false;
    }
    (u8::from(quoted) + u8::from(odd), tally)
}
#[test]
fn every_step_and_all_short_class_words() {
    for abi in [Abi::Windows, Abi::SystemV] {
        let e = Entry::bind(abi).unwrap();
        let mut w = [0u8; 8];
        for s in 0..3 {
            for b in 0..=255 {
                assert_eq!(e.resume(&[b], s), Some(progress(s, &[b])))
            }
            for k in 0..=8 {
                for mut rank in 0..4u32.pow(k) {
                    let data = &mut w[..k as usize];
                    for b in data.iter_mut() {
                        *b = b"x\\\":"[rank as usize % 4];
                        rank /= 4;
                    }
                    assert_eq!(e.resume(data, s), Some(progress(s, data)));
                }
            }
        }
    }
}

#[test]
fn all_cuts_and_reports() {
    let entry = Entry::native().unwrap();
    let p = entry.proof();
    let doc = br#"{"s:":[{"\\":3,"a":"x\\\"::\""}],"s:":{"\u001c":1}}"#;
    assert_eq!(progress(0, doc), (0, 5));
    for cut in 0..=doc.len() {
        let mut stream = Stream::new(p).unwrap();
        let (a, b) = doc.split_at(cut);
        stream.check(p, 0, a, |r| entry.report(r)).unwrap();
        let snapshot = (stream.offset(), stream.state(), stream.events());
        let mut view = stream.indexed().unwrap();
        assert_eq!(
            view.check(p, cut as u64, b, |r| Some(entry.report(r)? ^ 1)),
            Err(if b.is_empty() {
                Failure::ImpossibleCount
            } else {
                Failure::Disagreement
            })
        );
        assert_eq!((view.offset(), view.state(), view.events()), snapshot);
        view.check(p, cut as u64, b, |r| entry.report(r)).unwrap();
        assert_eq!(
            (view.offset(), view.state(), view.events()),
            (doc.len() as u64, 0, 5)
        );
    }
}
#[test]
fn binding_and_source_mismatch() {
    let a = Entry::bind(Abi::Windows).unwrap();
    let b = Entry::bind(Abi::SystemV).unwrap();
    let other = fold::check_profile(
        fold::Profile::Er01,
        Abi::Windows,
        include_bytes!("../frames/windows.bin"),
        include_bytes!("../frames/spans.ft01"),
        include_bytes!("../frames/windows.sf01"),
    )
    .unwrap();
    let mut s = Stream::new(a.proof()).unwrap();
    let mut q = s.indexed().unwrap();
    assert_eq!(
        q.check(&other, 0, b"a", |_| panic!()),
        Err(Failure::DifferentTable)
    );
    assert_eq!(
        q.check(a.proof(), 0, b"a", |r| b.report(r)),
        Err(Failure::Unavailable)
    );
    assert_eq!(q.offset(), 0);
    q.check(b.proof(), 0, b"a", |r| b.report(r)).unwrap();
    assert_eq!(q.offset(), 1);
}
#[test]
fn count_and_limits() {
    let entry = Entry::native().unwrap();
    for mode in [true, false] {
        let mut out = Vec::new();
        count(
            &entry,
            &br#"{"a":null,"a":"x:y","z":[{}]}"#[..],
            &mut out,
            mode,
        )
        .unwrap();
        assert_eq!(out, b"3\n");
        out.clear();
        let unfinished = &br#"{"x":"str\"#[..];
        assert!(count(&entry, unfinished, &mut out, mode).is_err());
        assert!(out.is_empty());
        count(&entry, &b":"[..], &mut out, mode).unwrap();
        assert_eq!(out, b"1\n");
    }
}
