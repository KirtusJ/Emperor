//! EF01, ER01 and EW01 on this processor: random programs and one-byte changes of them. Whatever the
//! receiver accepts is run and compared with the receiver's own model. usage: loops SEED PROGRAMS EDITED
//! With EDITED = fault every program is run against the model of another one, which has to be noticed.
mod host;
mod programs;
use emperor_fold::{scatter, Abi};
use host::*;
use programs::*;
struct T {
    cpu: Cpu,
    data: Page,
    r: Rng,
    out: Page,
    fr: Page,
    calls: u64,
    writers: u64,
}
impl T {
    fn low(&mut self, v: u64, bits: u32) -> u64 {
        v | (self.r.w() << bits)
    }
    /// all = every state and byte, otherwise a sample; always some longer streams, against the guard page
    fn run(&mut self, p: &P, image: &[u8], win: bool, all: bool, what: &str) {
        let mut f = self.cpu.load(image);
        let one = self.data.at as usize + self.data.n - 256;
        for i in 0..256 {
            self.data.bytes()[self.data.n - 256 + i] = i as u8
        }
        let steps = if all { 65536 } else { 600 };
        for t in 0..steps {
            let (q, x) = if all {
                ((t >> 8) as u8, t as u8)
            } else {
                (self.r.b(), self.r.b())
            };
            let a = [
                (one + x as usize) as u64,
                self.low(1, 32),
                self.low(q as u64, 8),
            ];
            let got = self.cpu.call(f, win, &a, &mut self.r);
            let (s, e) = p.step(q, x);
            assert_eq!(
                got,
                (s as u64) << 32 | e as u64,
                "{what} state {q} byte {x} image {image:02x?}"
            );
            self.calls += 1
        }
        for _ in 0..12 {
            let n = [0, 1, 2, 3, 7, 64, 300, 4096][self.r.n(8)];
            let d: Vec<u8> = {
                let k = self.r.n(4);
                (0..n)
                    .map(|_| if k == 0 { self.r.b() & 3 } else { self.r.b() })
                    .collect()
            };
            let q0 = self.r.b();
            let (mut q, mut c) = (q0, 0u64);
            let mut hits = vec![];
            for (i, &x) in d.iter().enumerate() {
                let (s, e) = p.step(q, x);
                q = s;
                c += e as u64;
                if e {
                    hits.push(i as u32)
                }
            }
            let at = if self.r.n(2) == 0 {
                self.data.tail(&d)
            } else {
                self.data.put(0, &d)
            };
            self.data.set(1);
            let at = if n == 0 { 8 as *mut u8 } else { at };
            let a = [at as u64, self.low(n as u64, 32), self.low(q0 as u64, 8)];
            assert_eq!(
                self.cpu.call(f, win, &a, &mut self.r),
                (q as u64) << 32 | c,
                "{what} stream of {n}: {image:02x?}"
            );
            self.calls += 1;
            if let P::Ef(t) = p {
                let w = scatter::encode(t);
                let chk = scatter::check(t, w.as_bytes()).unwrap();
                let g = self.cpu.load(w.as_bytes());
                for cap in [
                    0,
                    hits.len(),
                    hits.len().saturating_sub(1),
                    hits.len() + 1,
                    n,
                    n + 3,
                ] {
                    let cap = cap.min(self.out.n / 4);
                    self.out.bytes().fill(0xa5);
                    let slots = self.out.n - 4 * cap;
                    let null = cap == 0 && self.r.n(2) == 0;
                    let dst = if null {
                        0
                    } else {
                        self.out.at as usize + slots
                    };
                    let mut fb = vec![];
                    fb.extend((at as u64).to_le_bytes());
                    fb.extend((dst as u64).to_le_bytes());
                    fb.extend((cap as u32).to_le_bytes());
                    fb.extend((n as u32).to_le_bytes());
                    fb.push(q0);
                    fb.extend((0..7).map(|_| self.r.b()));
                    let fp = self.fr.tail(&fb);
                    self.fr.set(1);
                    let got = self.cpu.call(g, win, &[fp as u64], &mut self.r);
                    self.fr.set(3);
                    self.calls += 1;
                    self.writers += 1;
                    let mut mo = vec![0u32; cap];
                    let m = chk.model(&d, q0, &mut mo).unwrap();
                    let want = if hits.len() > cap {
                        1 << 63 | hits.len() as u64
                    } else {
                        (q as u64) << 32 | c
                    };
                    assert_eq!(
                        (got, m.packed()),
                        (want, want),
                        "{what} writer n {n} cap {cap}"
                    );
                    let o = self.out.bytes();
                    assert!(o[..slots].iter().all(|b| *b == 0xa5));
                    let res: Vec<u32> = o[slots..]
                        .chunks(4)
                        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                        .collect();
                    let k = if hits.len() > cap { 0 } else { hits.len() };
                    assert_eq!(&res[..k], &hits[..k]);
                    assert!(
                        res[k..].iter().all(|x| *x == 0xa5a5a5a5),
                        "{what} wrote past its events: n {n} cap {cap}"
                    )
                }
                f = self.cpu.load(image)
            }
            self.data.set(3)
        }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (seed, want): (u64, u64) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    let fault = a[2] == "fault";
    let edits: u64 = if fault { 0 } else { a[2].parse().unwrap() };
    unsafe { alarm(3000) };
    let mut t = T {
        cpu: Cpu::new(),
        data: Page::new(4096),
        r: Rng(seed),
        out: Page::new(20480),
        fr: Page::new(4096),
        calls: 0,
        writers: 0,
    };
    let (mut ok, mut no, mut changed, mut still) = (0u64, 0u64, 0u64, 0u64);
    while ok < want {
        let (er, win, im) = draw(&mut t.r);
        let abi = if win { Abi::Windows } else { Abi::SystemV };
        let Some(p) = receive(er, abi, &im) else {
            no += 1;
            continue;
        };
        ok += 1;
        if fault {
            // One bit more or less, and steps that differ: the comparison has to stop.
            let bad = loop {
                let mut bad = im.clone();
                let at = t.r.n(im.len());
                bad[at] ^= 1 << t.r.n(8);
                if let Some(q) = receive(er, abi, &bad) {
                    let same =
                        |i: u32| p.step((i >> 8) as u8, i as u8) == q.step((i >> 8) as u8, i as u8);
                    if !(0..65536).all(same) {
                        break bad;
                    }
                }
            };
            std::panic::set_hook(Box::new(|_| ()));
            let run =
                std::panic::AssertUnwindSafe(|| t.run(&p, &bad, win, true, "a planted fault"));
            assert!(
                std::panic::catch_unwind(run).is_err(),
                "not noticed: {bad:02x?}"
            );
            still += 1;
            continue;
        }
        t.run(&p, &im, win, ok % 4 == 0, "random");
        if ok <= edits {
            let mut m = im.clone();
            for i in 0..im.len() {
                for v in 0..=255u8 {
                    if v == im[i] {
                        continue;
                    }
                    m[i] = v;
                    changed += 1;
                    if let Some(p) = receive(er, abi, &m) {
                        still += 1;
                        t.run(&p, &m, win, false, "edited")
                    }
                    for (e, w) in [(er, !win), (!er, win), (!er, !win)] {
                        assert!(
                            receive(e, if w { Abi::Windows } else { Abi::SystemV }, &m).is_none()
                        )
                    }
                }
                m[i] = im[i]
            }
        }
    }
    if fault {
        println!("seed {seed}: {still} of {ok} planted faults noticed");
        return;
    }
    println!("seed {seed}: {ok} random images accepted, {no} refused; {changed} one-byte changes, {still} still accepted; {} native calls, {} of them writers; no difference", t.calls, t.writers);
}
