//! Emperor's and Splendida's receivers on random and damaged images: the same verdict, and for accepted
//! ones the same 65,536 steps. Nothing is run. usage: receivers SEED PROGRAMS EDITED
mod programs;
use emperor_fold::Abi;
use programs::*;
use splendida::fold::{self, Profile};
fn peer(er: bool, win: bool, v: &[u8]) -> Option<P<'_>> {
    let abi = if win { Abi::Windows } else { Abi::SystemV };
    let a = if win {
        fold::Abi::Windows
    } else {
        fold::Abi::SystemV
    };
    let pr = if er { Profile::Er01 } else { Profile::Ef01 };
    let Some(p) = receive(er, abi, v) else {
        let map = [b'S', b'F', b'0', b'1', a as u8, 0, 0];
        assert!(
            matches!(
                fold::check_profile(pr, a, v, b"FT01\0\xff\0\0", &map),
                Err(fold::Error::Code)
            ),
            "Emperor refuses, Splendida does not: er {er} win {win} {v:02x?}"
        );
        return None;
    };
    let mut map = b"SF01".to_vec();
    map.extend([a as u8, 255]);
    let mut t = b"FT01\xff".to_vec();
    for q in 0..=255 {
        map.push(q);
        let mut l = p.step(q, 0);
        for b in 1..=255 {
            let n = p.step(q, b);
            if l != n {
                t.extend([b - 1, l.0, l.1 as u8]);
                l = n
            }
        }
        t.extend([255, l.0, l.1 as u8])
    }
    if let Err(e) = fold::check_profile(pr, a, v, &t, &map) {
        panic!("Emperor accepts, Splendida says {e:?}: er {er} win {win} {v:02x?}")
    }
    Some(p)
}
fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let mut r = Rng(a[0]);
    let (mut ok, mut no, mut ch, mut st) = (0u64, 0u64, 0u64, 0u64);
    while ok < a[1] {
        let (er, win, im) = draw(&mut r);
        if peer(er, win, &im).is_none() {
            no += 1;
            continue;
        }
        ok += 1;
        if ok <= a[2] {
            let mut m = im.clone();
            for i in 0..im.len() {
                for v in 0..=255u8 {
                    if v == im[i] {
                        continue;
                    }
                    m[i] = v;
                    ch += 1;
                    st += peer(er, win, &m).is_some() as u64
                }
                m[i] = im[i]
            }
        }
        for _ in 0..200 {
            let mut m = im.clone();
            for _ in 0..1 + r.n(4) {
                let i = r.n(m.len());
                match r.n(4) {
                    0 => m[i] = r.b(),
                    1 => m[i] ^= 1 << r.n(8),
                    2 => {
                        m.remove(i);
                    }
                    _ => m.insert(i, r.b()),
                }
            }
            ch += 1;
            st += peer(er, win, &m).is_some() as u64
        }
    }
    println!("seed {}: {ok} accepted by both with equal tables, {no} refused by both, {ch} changed images judged alike, {st} of them accepted", a[0]);
}
