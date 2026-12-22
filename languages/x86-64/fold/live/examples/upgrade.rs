//! Change when a demonstration log viewer flags its first incident.
//! The upstream adapter emits 0 unplug, 1 plug in, 2 low, 3 recovered.
//! Invalid symbols are also faults. No device is controlled by this example.
use emperor_live::{Candidate, Catalog, Error, Profile, Slot, HOST};
use splendida::fold::stream::ChangeError;

#[path = "../bench/matrix.rs"]
mod matrix;

// Old state = unplugged + 2*low. Alarm only on entering low while unplugged.
// New state = 2*unplugged + low. Also alarm on unplugging while already low.
const OLD: [u8; 16] = [1, 0, 2, 0, 1, 0, 4, 1, 3, 2, 2, 0, 3, 2, 3, 1];
const NEW: [u8; 16] = [2, 0, 1, 0, 4, 1, 1, 0, 2, 0, 4, 2, 3, 1, 3, 2];

fn code(pair: &(Vec<u8>, Vec<u8>)) -> Candidate<'_> {
    Candidate {
        profile: Profile::Er01,
        image: &pair.0,
        certificate: &pair.1,
    }
}

fn main() {
    let before = matrix::policy(&OLD);
    let after = matrix::policy(&NEW);
    let first = matrix::proposal(HOST, &OLD, 0);
    // SAFETY: isolated opt-in use with local bounded examples on public data.
    let slot = unsafe { Slot::open(&before, code(&first), 3) }.unwrap();
    let catalog = Catalog::from(slot);
    let mut a = catalog.subscribe().unwrap();
    let mut b = catalog.subscribe().unwrap();
    let mut unchanged = catalog.subscribe().unwrap();
    let state = a.push(0, &[2]).unwrap();
    assert_eq!((state.count, state.state), (0, 2));
    let prior = b.push(0, &[2, 0]).unwrap();
    unchanged.push(0, &[2]).unwrap();
    let edit = catalog.begin(&after).unwrap();
    let second = matrix::proposal(HOST, &NEW, 1);
    assert_ne!(first.0, second.0);
    let revision = edit.prepare(code(&second)).unwrap().publish().unwrap();
    let accepted = a.follow(revision).unwrap();
    assert_eq!((accepted.count, accepted.state, accepted.offset), (0, 1, 1));
    let incident = a.push(1, &[0]).unwrap();
    assert_eq!(
        (incident.generation, incident.count, incident.state),
        (1, 1, 4)
    );
    assert_eq!(unchanged.push(1, &[0]).unwrap().count, 0);
    let refusal = b.follow(revision).unwrap_err();
    assert_eq!(
        refusal,
        Error::History(ChangeError::Event {
            state: 2,
            byte: 0,
            before: false,
            after: true,
        })
    );
    assert_eq!(b.progress(), prior);
    assert_eq!(b.push(2, &[3, 2]).unwrap().count, 1);
    assert_eq!(catalog.live_images(), 2);
    drop(b);
    drop(unchanged);
    assert_eq!(catalog.live_images(), 1);
    assert!(!catalog.release_failed());
    println!("after low on external power {state:?}");
    println!("agreed history, changed state {accepted:?}");
    println!("unplug after adoption {incident:?}");
    println!("unplug before adoption {refusal:?}");
}

#[test]
fn accepted_before_but_refused_after_unplug() {
    main();
}

#[test]
fn switch_with_two_different_histories_and_a_late_writer() {
    let before = matrix::policy(&OLD);
    let after = matrix::policy(&NEW);
    let first = matrix::proposal(HOST, &OLD, 0);
    let second = matrix::proposal(HOST, &NEW, 1);
    // SAFETY: same host and reviewed sources as the example.
    let c = Catalog::from(unsafe { Slot::open(&before, code(&first), 2) }.unwrap());
    let mut staying = c.subscribe().unwrap();
    let mut moving = c.subscribe().unwrap();
    let stale = c.begin(&before).unwrap();
    staying.push(0, &[2, 0]).unwrap();
    moving.push(0, &[2]).unwrap();
    assert!(matches!(
        c.begin(&after).unwrap().prepare(code(&first)),
        Err(Error::Claim(_))
    ));
    assert_eq!(c.generation(), Ok(0));
    assert_eq!(
        c.begin(&after)
            .unwrap()
            .prepare(code(&second))
            .unwrap()
            .publish(),
        Ok(1)
    );
    assert_eq!(
        stale.prepare(code(&first)).unwrap_err(),
        Error::Stale {
            expected: 0,
            current: 1
        }
    );
    assert_eq!(
        moving.follow(0).unwrap_err(),
        Error::Stale {
            expected: 0,
            current: 1
        }
    );
    assert_eq!(moving.progress().state, 2);
    assert_eq!(moving.follow(1).unwrap().state, 1);
    assert!(matches!(staying.follow(1), Err(Error::History(_))));
    assert_eq!(
        c.begin(&before).unwrap().prepare(code(&first)).unwrap_err(),
        Error::Capacity
    );
    let mut latest = c.subscribe().unwrap();
    assert_eq!(latest.push(0, &[2, 0]).unwrap().count, 1);
    assert_eq!(staying.progress().count, 0);
    drop(staying);
    assert_eq!(c.live_images(), 1);
    // Counter 0 remained compatible with both versions. Another subscriber
    // already saw a new-policy event which the old rule would erase.
    assert_eq!(
        c.begin(&before)
            .unwrap()
            .prepare(code(&first))
            .unwrap()
            .publish(),
        Ok(2)
    );
    assert_eq!(moving.follow(2).unwrap().state, 2);
    assert_eq!(moving.push(1, &[0]).unwrap().count, 0);
    assert!(matches!(
        latest.follow(2),
        Err(Error::History(ChangeError::Event { .. }))
    ));
    assert_eq!(latest.push(2, &[0]).unwrap().generation, 1);
}
