//! Random EF01 and ER01 programs, made without the encoder of either receiver.
#![allow(dead_code)]
use emperor_fold::{check, register, Abi, Typed};
pub struct Rng(pub u64);
impl Rng {
    pub fn w(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn n(&mut self, n: usize) -> usize {
        (self.w() % n as u64) as usize
    }
    pub fn b(&mut self) -> u8 {
        self.w() as u8
    }
}
pub enum P<'a> {
    Ef(Typed<'a>),
    Er(register::Typed<'a>),
}
impl P<'_> {
    pub fn step(&self, q: u8, x: u8) -> (u8, bool) {
        match self {
            P::Ef(p) => p.step(q, x),
            P::Er(p) => p.step(q, x),
        }
    }
}
/// What Emperor's receiver says about an image
pub fn receive(er: bool, abi: Abi, v: &[u8]) -> Option<P<'_>> {
    if er {
        register::check(abi, v).ok().map(P::Er)
    } else {
        check(abi, v).ok().map(P::Ef)
    }
}
/// One more rule for a body, sometimes a wrong one
pub fn rule(r: &mut Rng, er: bool, v: &mut Vec<u8>) {
    let l = |r: &mut Rng| {
        if r.n(60) == 0 {
            r.n(8) as u8
        } else {
            [0u8, 2, 3][r.n(3)]
        }
    };
    let (x, y, z) = (l(r), l(r), l(r));
    let m = 0xc0 | y << 3 | x;
    let k = [0, 1, 127, 128, 255, r.b(), r.b(), r.b()][r.n(8)];
    match r.n(if er { 14 } else { 11 }) {
        i @ 0..=3 => v.extend([0x45, [0x89, 0x21, 9, 0x31][i], m]),
        4 | 5 => v.extend([0x41, 0x80, [0xc8, 0xe0, 0xf0][r.n(3)] | x, k]),
        6 => v.extend([0x41, 0xf6, 0xd8 | x]),
        7 | 8 => {
            v.extend([0x41, 0x80, 0xf8 | x, k]);
            v.extend([0x41, 0x0f, 0x92 + r.n(6) as u8, 0xc0 | z])
        }
        9 | 10 => {
            v.extend([0x45, 0x39, m]);
            v.extend([0x41, 0x0f, 0x92 + r.n(6) as u8, 0xc0 | z])
        }
        11 => {
            let mut c: Vec<u8> = (0..=r.n(8)).map(|_| r.b()).collect();
            c.sort();
            c.dedup();
            v.extend([0x41, 0xbb, 0, 0, 0, 0]);
            for k in c {
                v.extend([0x41, 0x80, 0xf8, k, 0x48, 0xb9]);
                v.extend(r.w().to_le_bytes());
                v.extend([0x4c, 0x0f, 0x43, 0xd9])
            }
            v.extend([
                0x44, 0x89, 0xc1, 0xc1, 0xe1, 2, 0x49, 0xd3, 0xeb, 0x41, 0x83, 0xe3, 15,
            ])
        }
        12 => {
            let s = r.n(7) as u8;
            let span = 4u32 << s;
            let base = if r.n(3) == 0 {
                256 - span
            } else {
                r.n(257 - span as usize) as u32
            }
            .min(255);
            v.extend([0x44, 0x89, 0xc1, 0x81, 0xe9]);
            v.extend(base.to_le_bytes());
            v.extend([0x81, 0xf9]);
            v.extend(span.to_le_bytes());
            v.extend([0x45, 0x19, 0xc0, 0x41, 0x81, 0xe0]);
            v.extend((r.w() as u32).to_le_bytes());
            v.extend([
                0xc1,
                0xe9,
                s,
                0xc1,
                0xe1,
                3,
                0x41,
                0xd3,
                0xe8,
                0x44,
                0x89,
                0xd1,
                0x83,
                0xe1,
                7,
                0x41,
                0x0f,
                0xa3,
                0xc8,
                0x41,
                0x0f,
                0x92 + r.n(2) as u8,
                0xc0,
                0x45,
                0x0f,
                0xb6,
                0xc0,
            ])
        }
        _ => {
            v.extend([0x44, 0x89, 0xd1, 0xc1, 0xe1, 2, 0x41, 0xba]);
            v.extend((r.w() as u32).to_le_bytes());
            v.extend([0x41, 0xd3, 0xea, 0x41, 0x83, 0xe2, 15])
        }
    }
}
/// The rest of the image around a body
pub fn frame(er: bool, win: bool, body: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = match (er, win) {
        (false, false) => vec![0x48, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2],
        (false, true) => vec![0x45, 0x0f, 0xb6, 0xd0],
        (true, false) => vec![0x49, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2],
        (true, true) => vec![0x49, 0x89, 0xc9, 0x45, 0x0f, 0xb6, 0xd0],
    };
    if er {
        let d = 15 + body.len() as i32;
        v.extend([0x31, 0xc0, 0x85, 0xd2, 0x0f, 0x84]);
        v.extend(d.to_le_bytes());
        v.extend([0x45, 0x0f, 0xb6, 1]);
        v.extend(body);
        v.extend([0x49, 0xff, 0xc1, 0xff, 0xca, 0x0f, 0x85]);
        v.extend((-d).to_le_bytes())
    } else {
        let d = (13 + body.len()) as u8;
        v.extend([
            0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73, d, 0x46, 0x0f, 0xb6, 4, 9,
        ]);
        v.extend(body);
        v.extend([0x41, 0xff, 0xc1, 0x41, 0x39, 0xd1, 0x72, d.wrapping_neg()])
    }
    v.extend([0x49, 0xc1, 0xe2, 0x20, 0x4c, 9, 0xd0, 0xc3]);
    v
}
/// A whole image: er for ER01, win for the Windows convention. Some are too long or break a rule.
pub fn draw(r: &mut Rng) -> (bool, bool, Vec<u8>) {
    loop {
        let (er, win) = (r.n(2) == 0, r.n(2) == 0);
        let mut b = vec![];
        let most = if er { 192 } else { 114 };
        let many = if r.n(4) == 0 { 40 } else { 12 };
        let k = 1 + r.n(many);
        let event = r.n(k);
        for i in 0..k {
            rule(r, er, &mut b);
            if i == event {
                let z = [0u8, 2, 3][r.n(3)];
                if r.n(8) != 0 {
                    b.extend([
                        0x41,
                        0x80,
                        0xf8,
                        r.b(),
                        0x41,
                        0x0f,
                        0x92 + r.n(6) as u8,
                        0xc0 | z,
                    ])
                }
                b.extend([0x44, 1, 0xc0 | z << 3])
            }
        }
        if b.len() <= most || r.n(4) == 0 {
            return (er, win, frame(er, win, &b));
        }
    }
}
