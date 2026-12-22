//! Runtime admission of two structurally different implementations per
//! policy. The checked-in images are read-only data, never linked leaves.
use emperor_fold::Abi;
use emperor_live::{
    Candidate, Error,
    Profile::{Ef01, Er01},
    Slot, HOST,
};
use splendida::fold::Table;

macro_rules! image {
    ($folder:literal,$profile:expr) => {{
        let (image, certificate): (&[u8], &[u8]) = match HOST {
            Abi::Windows => (
                include_bytes!(concat!($folder, "/windows.bin")),
                include_bytes!(concat!($folder, "/windows.sf01")),
            ),
            Abi::SystemV => (
                include_bytes!(concat!($folder, "/sysv.bin")),
                include_bytes!(concat!($folder, "/sysv.sf01")),
            ),
        };
        Candidate {
            profile: $profile,
            image,
            certificate,
        }
    }};
}

fn check(policy: &[u8], pair: [Candidate<'_>; 2], data: &[u8], expected: &[usize]) {
    assert_ne!(pair[0].image, pair[1].image);
    let table = Table::parse(policy).unwrap();
    let mut truth = vec![(0u64, 0u8)];
    let mut positions = Vec::new();
    for (i, &b) in data.iter().enumerate() {
        let &(count, state) = truth.last().unwrap();
        let tr = table.step(state, b).unwrap();
        if tr.event {
            positions.push(i + 1)
        }
        truth.push((count + u64::from(tr.event), tr.next));
    }
    assert_eq!(
        positions, expected,
        "policy vs. independent one-based event positions"
    );
    // SAFETY: only preselected, reviewed repository fixtures with public input.
    let slot = unsafe { Slot::open(policy, pair[0], 3) }.unwrap();
    let mut g = 0;
    for pass in 0..2 {
        for cut in 0..=data.len() {
            let mut r = slot.stream().unwrap();
            let a = r.push(0, &data[..cut]).unwrap();
            assert_eq!(
                (a.generation, a.count, a.state),
                (g, truth[cut].0, truth[cut].1)
            );
            g += 1;
            let change = slot.begin().unwrap().prepare(pair[g as usize % 2]).unwrap();
            assert_eq!(change.publish(), Ok(g));
            let e = r.push(cut as u64, b"").unwrap();
            assert_eq!((e.generation, e.count, e.state), (g, a.count, a.state));
            let b = r.push(cut as u64, &data[cut..]).unwrap();
            assert_eq!((b.count, b.state), truth[data.len()]);
            assert_eq!((b.generation, b.offset), (g, data.len() as u64));
        }
        // Shift the parity of passes so every cut runs in both directions.
        if pass == 0 && g % 2 == 0 {
            g += 1;
            assert_eq!(
                slot.begin().unwrap().prepare(pair[1]).unwrap().publish(),
                Ok(g)
            );
        }
    }
    let mut r = slot.stream().unwrap();
    let mut native = slot.reports().unwrap();
    for (i, b) in data.iter().enumerate() {
        g += 1;
        assert_eq!(
            slot.begin()
                .unwrap()
                .prepare(pair[g as usize % 2])
                .unwrap()
                .publish(),
            Ok(g)
        );
        let p = r.push(i as u64, std::slice::from_ref(b)).unwrap();
        let q = native.push(i as u64, std::slice::from_ref(b)).unwrap().0;
        assert_eq!(p, q);
        assert_eq!((p.count, p.state), truth[i + 1]);
    }
    assert_eq!(slot.live_images(), 1);
    assert!(!slot.release_failed());
    // A different contract cannot change a live slot, even if its own
    // program is well typed and has the same terminal total on some inputs.
    let other = image!("../../synthesis/programs/words", Er01);
    assert!(matches!(
        slot.begin().unwrap().prepare(other),
        Err(Error::Claim(_))
    ));
    assert_eq!(slot.generation(), Ok(g));
}

#[test]
fn escaped_json_members() {
    // Every unquoted colon in a valid object or nested array. A quoted
    // colon can move an event without changing the final total.
    let data = br#"{"a":"x:\"y","b":[{"c":"\\"}],"d":0}"#;
    check(
        include_bytes!("../../applications/members/members.ft01"),
        [
            image!("../../applications/members", Er01),
            image!("../../synthesis/programs/members", Er01),
        ],
        data,
        &[5, 17, 23, 34],
    );
}
#[test]
fn frames() {
    // Flag closes each candidate. Third candidate ends in a pending escape.
    let data = b"~abc~abcd~}^123~abcd}~WXYZ~";
    check(
        include_bytes!("../../applications/frames/spans.ft01"),
        [
            image!("../../applications/frames", Er01),
            image!("../../synthesis/programs/frames", Er01),
        ],
        data,
        &[10, 16, 27],
    );
}
#[test]
fn mailbox() {
    let data = b"From ann\n>From b\nFrom \nFrom";
    check(
        include_bytes!("../../applications/mbox/starts.ft01"),
        [
            image!("../../applications/mbox", Er01),
            image!("../../synthesis/programs/mbox", Er01),
        ],
        data,
        &[5, 22],
    );
}
#[test]
fn mixed_profiles() {
    let data = b"/*abc*/ //**/ x /*unfinished";
    check(
        include_bytes!("../../applications/blocks/blocks.ft01"),
        [
            image!("../../applications/blocks", Ef01),
            image!("../../synthesis/programs/blocks", Er01),
        ],
        data,
        &[7, 13],
    );
}
