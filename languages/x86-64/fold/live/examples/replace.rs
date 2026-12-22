//! A running consumer with an independently chosen CRLF contract.
//! This host accepts no code from arguments, stdin or the network.
use emperor_live::{Candidate, Profile, Slot, HOST};

#[allow(dead_code)]
#[path = "../bench/proposals.rs"]
mod proposals;

fn main() {
    let policy = proposals::policy(b'\r', b'\n');
    let (first, map) = proposals::proposal(HOST, b'\r', b'\n', 0);
    let initial = Candidate {
        profile: Profile::Er01,
        image: &first,
        certificate: &map,
    };
    // SAFETY: opt in for this isolated demonstration on public bytes. Only
    // our local ER01 producer supplies candidates. Host assumptions in README.
    let slot = unsafe { Slot::open(&policy, initial, 3) }.unwrap();
    let mut lines = slot.stream().unwrap();
    println!("initial {} bytes, state 1 as {:02x}", first.len(), map[7]);
    let p = lines.push(0, b"record\r").unwrap();
    println!("before {p:?}");
    let bad = slot.begin().unwrap();
    let (wrong, wrong_map) = proposals::proposal(HOST, b'\r', b'!', 1);
    let refusal = bad
        .prepare(Candidate {
            profile: Profile::Er01,
            image: &wrong,
            certificate: &wrong_map,
        })
        .unwrap_err();
    println!("refusal {refusal:?}");
    assert_eq!(slot.generation(), Ok(0));
    let ticket = slot.begin().unwrap();
    let (second, map) = proposals::proposal(HOST, b'\r', b'\n', 1);
    println!("new {} bytes, state 1 as {:02x}", second.len(), map[7]);
    let pending = ticket
        .prepare(Candidate {
            profile: Profile::Er01,
            image: &second,
            certificate: &map,
        })
        .unwrap();
    assert_eq!(pending.publish(), Ok(1));
    let p = lines.push(p.offset, b"\nnext\r\n").unwrap();
    println!("after  {p:?}");
    assert_eq!((p.generation, p.offset, p.count, p.state), (1, 14, 2, 0));
    assert!(!slot.release_failed());
}

#[test]
fn carries_across_a_refusal_and_a_new_generation() {
    main();
}
