//! P32, P64 and GB01 with random tables, their fenced forms, and SP01, on this processor. Run it in this
//! folder. usage: tables SEED ROUNDS
mod host;
mod programs;
use emperor_fold::{
    grouped::{self, Block},
    packed::{self, additive::Plan, Layout, State},
    Abi,
};
use host::*;
#[allow(dead_code)]
#[path = "../../languages/x86-64/check.rs"]
mod sp;
fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let mut r = Rng(a[0]);
    unsafe { alarm(3000) };
    let (mut cpu, data, tab) = (Cpu::new(), Page::new(8192), Page::new(4096));
    let mut calls = 0u64;
    let mut edits = 0u64;
    let mut plans = 0u64;
    let root = "../../languages/x86-64/fold/packed/";
    let rd = |p: String| std::fs::read(format!("{root}{p}")).unwrap();
    for round in 0..a[1] {
        let layout = if r.n(2) == 0 {
            Layout::P32
        } else {
            Layout::P64
        };
        let add = r.n(4) == 0;
        let mut d = vec![0u8; layout.bytes()];
        for x in 0..256 {
            let w = r.n(9) as u8;
            for s in 0..8 {
                let v = if add { s as u8 + w } else { r.n(16) as u8 };
                if layout == Layout::P32 {
                    d[4 * x + s / 2] |= v << (4 * (s % 2))
                } else {
                    d[8 * x + s] = v << 3
                }
            }
        }
        let mut images: Vec<(Vec<u8>, bool, String)> = vec![];
        for win in [false, true] {
            let abi = if win { Abi::Windows } else { Abi::SystemV };
            let n = if win { "windows" } else { "sysv" };
            let l = if layout == Layout::P32 { "p32" } else { "p64" };
            let im = rd(format!("{l}-{n}.bin"));
            assert!(packed::check(layout, abi, &im, &d).is_ok());
            images.push((im.clone(), win, format!("{l} {n}")));
            // the fenced image: insert the barrier by this program's own rule, then ask the receiver
            let e = if win { 10 } else { 11 };
            let mut f = im[..e + 9].to_vec();
            f.extend([0x0f, 0xae, 0xe8]);
            f.extend(&im[e + 9..]);
            f[e + 5] += 3;
            let back = (0..f.len())
                .filter(|&i| f[i] == 0x75 && i > e + 12)
                .next()
                .unwrap()
                + 1;
            f[back] -= 3;
            packed::check_fenced(layout, abi, &f, &d).unwrap();
            images.push((f, win, format!("{l} fenced {n}")));
            if layout == Layout::P64 {
                for k in 2..=8 {
                    let b = Block::new(k).unwrap();
                    let p = grouped::encode(abi, b);
                    grouped::check(abi, b, p.as_bytes(), &d).unwrap();
                    images.push((p.as_bytes().to_vec(), win, format!("grouped {k} {n}")));
                    let p = grouped::encode_fenced(abi, b);
                    grouped::check_fenced(abi, b, p.as_bytes(), &d).unwrap();
                    images.push((
                        p.as_bytes().to_vec(),
                        win,
                        format!("grouped fenced {k} {n}"),
                    ))
                }
            }
        }
        let own = |q: u8, x: u8| {
            let v = if layout == Layout::P32 {
                d[4 * x as usize + q as usize / 2] >> (4 * (q % 2)) & 15
            } else {
                d[8 * x as usize + q as usize] >> 3
            };
            (v & 7, v >> 3)
        };
        let abi = Abi::SystemV;
        let im0 = images[0].0.clone();
        let t = packed::check(layout, abi, &im0, &d).unwrap();
        for x in 0..=255 {
            for q in 0..8 {
                let (s, e) = t.step(State::new(q).unwrap(), x);
                assert_eq!((s.value(), e as u8), own(q, x))
            }
        }
        let plan = Plan::derive(&t).ok();
        plans += plan.is_some() as u64;
        assert!(!add || plan.is_some());
        tab.set(3);
        let tp = if r.n(2) == 0 {
            tab.tail(&d)
        } else {
            tab.put(0, &d)
        };
        tab.set(1);
        for (im, win, name) in &images {
            let f = cpu.load(im);
            if round % 16 == 0 {
                for x in 0..=255u8 {
                    for q in 0..8u8 {
                        let p = data.tail(&[x]);
                        let a = [p as u64, r.w() << 32 | 1, r.w() << 8 | q as u64, tp as u64];
                        let (s, e) = own(q, x);
                        assert_eq!(
                            cpu.call(f, *win, &a, &mut r),
                            (s as u64) << 32 | e as u64,
                            "{name}"
                        );
                        calls += 1
                    }
                }
            }
            for _ in 0..12 {
                let n = if r.n(3) == 0 { r.n(8000) } else { r.n(70) };
                let q0 = r.n(8) as u8;
                let v: Vec<u8> = (0..n).map(|_| r.b()).collect();
                let (mut q, mut c) = (q0, 0u64);
                for &x in &v {
                    let (s, e) = own(q, x);
                    q = s;
                    c += e as u64
                }
                data.set(3);
                let p = if r.n(2) == 0 {
                    data.tail(&v)
                } else {
                    data.put(0, &v)
                };
                data.set(1);
                let p = if n == 0 { 8 as *mut u8 } else { p };
                let tq = if n == 0 { 8 } else { tp as u64 };
                let a = [p as u64, r.w() << 32 | n as u64, r.w() << 8 | q0 as u64, tq];
                let want = (q as u64) << 32 | c;
                assert_eq!(cpu.call(f, *win, &a, &mut r), want, "{name} n {n}");
                calls += 1;
                data.set(3);
                if let Some(pl) = &plan {
                    assert_eq!(
                        pl.model(State::new(q0).unwrap(), &v).unwrap().packed(),
                        want
                    )
                }
            }
        }
        if round < 2 {
            for (im, win, name) in &images {
                let abi = if *win { Abi::Windows } else { Abi::SystemV };
                let mut m = im.clone();
                for i in 0..im.len() {
                    for b in 0..=255u8 {
                        if b == im[i] {
                            continue;
                        }
                        m[i] = b;
                        edits += 1;
                        assert!(
                            packed::check(layout, abi, &m, &d).is_err()
                                && packed::check_fenced(layout, abi, &m, &d).is_err(),
                            "{name}"
                        );
                        for k in 2..=8 {
                            let k = Block::new(k).unwrap();
                            assert!(
                                grouped::check(abi, k, &m, &d).is_err()
                                    && grouped::check_fenced(abi, k, &m, &d).is_err()
                            )
                        }
                    }
                    m[i] = im[i]
                }
            }
        }
    }
    println!("tables: {} random policies, {plans} additive, {calls} native calls without a difference, {edits} one-byte changes all refused", a[1]);
    // SP01: every accepted spelling for many limits, two-byte changes of it, run around the limit
    let (mut runs, mut acc, mut tried) = (0u64, 0u64, 0u64);
    let mut limits = vec![
        0u32,
        1,
        10,
        126,
        127,
        128,
        129,
        255,
        256,
        0x7fffffff,
        0x80000000,
        0xffffff7e,
        0xffffff7f,
        0xffffff80,
        0xffffff81,
        u32::MAX - 1,
        u32::MAX,
    ];
    for _ in 0..200 {
        limits.push((r.w() as u32) >> r.n(32))
    }
    for &k in &limits {
        let mut forms: Vec<Vec<u8>> = vec![];
        for (pre, post, d) in [
            (&[0x31u8, 0xc0][..], &[0x0fu8, 0x96, 0xc0, 0xc3][..], 0u64),
            (&[0x31, 0xc0], &[0x0f, 0x92, 0xc0, 0xc3], 1),
            (&[], &[0x19, 0xc0, 0xf7, 0xd8, 0xc3], 1),
        ] {
            let n = k as u64 + d;
            if n >> 32 != 0 {
                continue;
            }
            let n = n as u32;
            forms.push([pre, &[0x81, 0xff], &n.to_le_bytes(), post].concat());
            if n as i32 >= -128 && n as i32 <= 127 {
                forms.push([pre, &[0x83, 0xff, n as u8], post].concat())
            }
        }
        for f in &forms {
            assert!(sp::matches(f, k));
            let mut todo = vec![f.clone()];
            for _ in 0..3000 {
                let mut m = f.clone();
                for _ in 0..1 + r.n(3) {
                    let i = r.n(m.len());
                    m[i] = if r.n(2) == 0 {
                        r.b()
                    } else {
                        m[i] ^ 1 << r.n(8)
                    }
                }
                tried += 1;
                if m != *f && sp::matches(&m, k) {
                    assert!(forms.contains(&m), "unexpected acceptance {m:02x?} for {k}");
                    todo.push(m)
                }
            }
            for m in todo {
                acc += 1;
                let p = cpu.load(&m);
                for x in [
                    0,
                    1,
                    k.wrapping_sub(1),
                    k,
                    k.wrapping_add(1),
                    0x7fffffff,
                    0x80000000,
                    u32::MAX,
                    r.w() as u32,
                    r.w() as u32,
                ] {
                    assert_eq!(
                        cpu.call(p, false, &[r.w() << 32 | x as u64], &mut r),
                        (x <= k) as u64
                    );
                    runs += 1
                }
            }
        }
    }
    println!("thresholds: {} limits, {acc} accepted spellings run {runs} times, {tried} changed ones judged", limits.len());
}
