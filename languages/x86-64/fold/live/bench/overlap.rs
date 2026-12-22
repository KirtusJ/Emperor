//! Paired data/native updates and pinned, concurrently active generations.
//! Only reviewed local counters over generated, public bytes are exercised.
mod proposals;
use emperor_live::{
    exchange::{Exchange, Kind, Reader, Staged},
    Candidate, Error, Profile, Progress, HOST,
};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const A: [u8; 2] = *b"aa";
const B: [u8; 2] = *b"ab";
const C: [u8; 2] = *b"ba";
const PREFIX: &[u8; 5] = b"aaaab";
const SIZES: [usize; 8] = [0, 64, 1024, 4096, 65536, 262144, 1 << 20, 16 << 20];
const DEADLOCK: Duration = Duration::from_secs(30);

fn data([a, b]: [u8; 2]) -> [u16; 512] {
    std::array::from_fn(|i| 256 * u16::from(i as u8 == a) + u16::from(i >= 256 && i as u8 == b))
}

fn policy([a, b]: [u8; 2]) -> Vec<u8> {
    proposals::policy(a, b)
}

fn open(kind: Kind) -> Exchange {
    let mut slot = Exchange::new(&policy(A), &data(A), 3).unwrap();
    if kind == Kind::Native {
        // SAFETY: reviewed local pair emitters on private pages for known,
        // public inputs. Requires the platform contract of Slot::open.
        unsafe { slot.allow_native() };
    }
    slot
}

// The receiver supplies the requirement independently of the proposal.
fn stage<'a>(
    slot: &'a Exchange,
    request: &[u8],
    kind: Kind,
    pair: [u8; 2],
    variant: u8,
) -> Result<Staged<'a>, Error> {
    let edit = slot.begin(request)?;
    match kind {
        Kind::Data => edit.data(&data(pair)),
        Kind::Native => {
            let (image, certificate) = proposals::proposal(HOST, pair[0], pair[1], variant);
            edit.native(Candidate {
                profile: Profile::Er01,
                image: &image,
                certificate: &certificate,
            })
        }
    }
}

fn oracle(input: &[u8], pair: [u8; 2], generation: u64) -> Progress {
    Progress {
        generation,
        state: u8::from(input.last() == Some(&pair[0])),
        count: input.windows(2).filter(|x| *x == pair).count() as u64,
        offset: input.len() as u64,
    }
}

fn install(slot: &Exchange, kind: Kind, p: [u8; 2], n: u64) {
    let chosen = stage(slot, &policy(p), kind, p, (n & 1) as u8).unwrap();
    assert_eq!(chosen.publish(), Ok(n));
    assert!(!slot.release_failed());
}

fn cap(slot: &Exchange, kind: Kind, count: usize) {
    assert_eq!(slot.used(), count);
    assert_eq!(slot.images(), if kind == Kind::Native { count } else { 0 });
    assert!(!slot.release_failed());
}

// One writer and three subscribers with overlapping lifetimes. Channels
// constrain the order of pinning, observation, verification and release.
// The scheduler decides whether any two actual instructions overlap.
struct Pending {
    start: mpsc::Sender<()>,
    result: mpsc::Receiver<(Progress, u128)>,
    finish: mpsc::Sender<()>,
    retired: mpsc::Receiver<()>,
}

fn park<'s, 'env: 's>(
    scope: &'s thread::Scope<'s, 'env>,
    mut reader: Reader<'s>,
    input: &'s [u8],
    generation: u64,
    pair: [u8; 2],
) -> Pending {
    let (ready, pinned) = mpsc::channel();
    let (start, go) = mpsc::channel();
    let (observed, result) = mpsc::channel();
    let (finish, release) = mpsc::channel();
    let (dropped, retired) = mpsc::channel();
    scope.spawn(move || {
        let initial = reader.push(0, PREFIX).unwrap();
        assert_eq!(initial, oracle(PREFIX, pair, generation));
        ready.send(()).unwrap();
        go.recv_timeout(DEADLOCK).unwrap();
        let t = Instant::now();
        if generation != 3 {
            assert!(matches!(reader.follow(3), Err(Error::History(_))));
            assert_eq!(reader.progress(), initial);
        } else {
            assert_eq!(reader.follow(3).unwrap(), initial);
        }
        let p = reader
            .push(PREFIX.len() as u64, &input[PREFIX.len()..])
            .unwrap();
        observed.send((p, t.elapsed().as_nanos())).unwrap();
        release.recv_timeout(DEADLOCK).unwrap();
        drop(reader);
        dropped.send(()).unwrap();
    });
    pinned.recv_timeout(DEADLOCK).unwrap();
    Pending {
        start,
        result,
        finish,
        retired,
    }
}

struct Overlap {
    update_ns: u128,
    batch_ns: u128,
    reader_ns: [u128; 3],
    release_ns: u128,
}

fn overlap(kind: Kind, input: &[u8], answers: &[Progress; 3]) -> Overlap {
    assert!(input.starts_with(PREFIX));
    let slot = open(kind);
    install(&slot, kind, A, 1);
    let result = thread::scope(|s| {
        let a = park(s, slot.subscribe().unwrap(), input, 1, A);
        let t = Instant::now();
        install(&slot, kind, B, 2);
        let mut update_ns = t.elapsed().as_nanos();
        let b = park(s, slot.subscribe().unwrap(), input, 2, B);
        cap(&slot, kind, 2);
        let wrong = stage(&slot, &policy(C), kind, A, 0).unwrap_err();
        match kind {
            Kind::Data => assert_eq!(
                wrong,
                Error::Report(splendida::fold::stream::Failure::Disagreement)
            ),
            Kind::Native => assert!(matches!(
                wrong,
                Error::Claim(splendida::fold::Error::Step { .. })
            )),
        }
        assert_eq!(slot.generation(), Ok(2));
        cap(&slot, kind, 2);
        let t = Instant::now();
        install(&slot, kind, C, 3);
        update_ns += t.elapsed().as_nanos();
        let c = park(s, slot.subscribe().unwrap(), input, 3, C);
        let workers = [a, b, c];
        cap(&slot, kind, 3);
        assert_eq!(
            stage(&slot, &policy(A), kind, A, 1).unwrap_err(),
            Error::Capacity
        );
        assert_eq!(slot.generation(), Ok(3));
        let t = Instant::now();
        for w in &workers {
            w.start.send(()).unwrap();
        }
        let observed = workers
            .each_ref()
            .map(|w| w.result.recv_timeout(DEADLOCK).unwrap());
        let batch_ns = t.elapsed().as_nanos();
        let reader_ns = observed.map(|(_, ns)| ns);
        assert_eq!(&observed.map(|(p, _)| p), answers);
        cap(&slot, kind, 3);
        let t = Instant::now();
        for w in &workers {
            w.finish.send(()).unwrap();
        }
        for w in workers {
            w.retired.recv_timeout(DEADLOCK).unwrap();
        }
        let release_ns = t.elapsed().as_nanos();
        cap(&slot, kind, 1);
        install(&slot, kind, A, 4);
        cap(&slot, kind, 1);
        Overlap {
            update_ns,
            batch_ns,
            reader_ns,
            release_ns,
        }
    });
    slot.close().unwrap();
    result
}

fn sweep(kind: Kind, input: &[u8], want: Progress) -> [u128; 4] {
    assert!(input.starts_with(b"a"));
    let slot = open(kind);
    let mut r = slot.subscribe().unwrap();
    assert_eq!(r.push(0, b"a").unwrap(), oracle(b"a", A, 0));
    let receiver = policy(B);
    let start = Instant::now();
    let staged = stage(&slot, &receiver, kind, B, 1).unwrap();
    let generation = staged.publish().unwrap();
    let mark = Instant::now();
    let carried = r.follow(generation).unwrap();
    let split = Instant::now();
    let p = r.push(1, &input[1..]).unwrap();
    let end = Instant::now();
    assert_eq!(carried, oracle(b"a", B, 1));
    assert_eq!(p, want);
    assert_eq!(r.kind(), kind);
    cap(&slot, kind, 1);
    drop(r);
    slot.close().unwrap();
    let closed = Instant::now();
    [
        (mark - start).as_nanos(),
        (split - mark).as_nanos(),
        (end - split).as_nanos(),
        (closed - end).as_nanos(),
    ]
}

struct Generator(u64);
impl Generator {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) as usize
    }
    fn shuffle<T>(&mut self, a: &mut [T]) {
        for i in (1..a.len()).rev() {
            a.swap(i, self.next() % (i + 1));
        }
    }
    fn source(&mut self, prefix: &[u8], n: usize, burst: bool) -> Vec<u8> {
        let mut input = Vec::with_capacity(prefix.len() + n);
        input.extend(prefix);
        let mut x = b'a';
        for _ in 0..n {
            let next = self.next();
            if !burst || (next & 15) == 0 {
                x = b'a' + ((next >> 8) & 3) as u8;
            }
            input.push(x);
        }
        input
    }
}

fn expected(input: &[u8]) -> [Progress; 3] {
    [
        oracle(input, A, 1),
        oracle(input, B, 2),
        oracle(input, C, 3),
    ]
}

fn validate() {
    let body = b"aaaababb";
    let results = expected(body);
    assert_eq!(results.map(|p| p.count), [3, 2, 1]);
    for k in [Kind::Data, Kind::Native] {
        overlap(k, body, &results);
        sweep(k, b"ab", oracle(b"ab", B, 1));
    }
}

fn run(mixed: bool) {
    validate();
    let mut rng = Generator(0x73fdf3cc14a98255);
    let sizes: &[usize] = if mixed { &[65536] } else { &SIZES };
    let reps = if mixed { 64 } else { 16 };
    let mut jobs = Vec::new();
    for &n in sizes {
        for burst in [false, true] {
            for i in 0..reps {
                jobs.push((n, burst, i));
            }
        }
    }
    rng.shuffle(&mut jobs);
    if mixed {
        println!("length,burst,pair,order,kind,update_ns,batch_ns,a_ns,b_ns,c_ns,release_ns");
    } else {
        println!(
            "length,burst,pair,order,kind,prepare_publish_ns,follow_ns,push_ns,check_close_ns"
        );
    }
    for (n, burst, i) in jobs {
        let body = rng.source(if mixed { PREFIX } else { b"a" }, n, burst);
        let mut arms = [Kind::Native, Kind::Data];
        if i % 2 == 1 {
            arms.reverse();
        }
        let answers = if mixed {
            expected(&body)
        } else {
            [oracle(&body, B, 1); 3]
        };
        for (order, k) in arms.into_iter().enumerate() {
            if mixed {
                let res = overlap(k, &body, &answers);
                let [a, b, c] = res.reader_ns;
                println!(
                    "{n},{burst},{i},{order},{k:?},{},{},{a},{b},{c},{}",
                    res.update_ns, res.batch_ns, res.release_ns
                );
            } else {
                let [a, b, c, d] = sweep(k, &body, answers[0]);
                println!("{n},{burst},{i},{order},{k:?},{a},{b},{c},{d}");
            }
        }
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        None | Some("check") => {
            validate();
            println!("Three subscribers on aaaababb kept counts 3, 2 and 1. Both backends retired cleanly.");
        }
        Some("sizes") => run(false),
        Some("mix") => run(true),
        _ => panic!("expected check, sizes or mix"),
    }
}

#[test]
fn three_readers_and_exact_carry() {
    validate()
}
