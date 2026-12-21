//! Even-odd, subpixel scan conversion inside the guest. One tile is 512
//! device pixels high. Curves and paths use 1/64 of a coverage sample.
const ROWS: usize = 2048;
pub const S: usize = 4;
#[derive(Copy, Clone)]
struct Row {
    n: usize,
    crossings: [u16; 24],
}
#[derive(Copy, Clone)]
pub struct P(pub i32, pub i32);
impl P {
    pub fn crest(x: i32, y: i32) -> Self {
        P(x * 128, y * 128)
    }
    pub fn mid(self, b: P) -> P {
        P((self.0 + b.0) / 2, (self.1 + b.1) / 2)
    }
}
pub struct Mask<'a> {
    pub data: &'a mut [u8],
    w: usize,
    h: usize,
    spans: [Row; ROWS],
    lo: usize,
    hi: usize,
}
impl<'a> Mask<'a> {
    pub fn new(data: &'a mut [u8], w: usize, h: usize) -> Self {
        data[..w * h * S * S].fill(0);
        assert!(h * S <= ROWS && w * S <= u16::MAX as usize);
        Self {
            data,
            w: w * S,
            h: h * S,
            spans: [Row {
                n: 0,
                crossings: [0; 24],
            }; ROWS],
            lo: ROWS,
            hi: 0,
        }
    }
    pub fn line(&mut self, mut a: P, mut b: P) {
        if a.1 == b.1 {
            return;
        }
        if a.1 > b.1 {
            core::mem::swap(&mut a, &mut b)
        }
        let clamp = |t: i32| (t + 31).div_euclid(64).clamp(0, self.h as i32) as usize;
        let lo = clamp(a.1);
        let hi = clamp(b.1);
        self.lo = self.lo.min(lo);
        self.hi = self.hi.max(hi);
        for y in lo..hi {
            let x = a.0
                + ((b.0 - a.0) as i64 * (64 * y as i32 + 32 - a.1) as i64 / (b.1 - a.1) as i64)
                    as i32;
            let row = &mut self.spans[y];
            row.crossings[row.n] = (x + 31).div_euclid(64).clamp(0, self.w as i32) as u16;
            row.n += 1;
        }
    }
    pub fn cubic(&mut self, a: P, b: P, c: P, d: P) {
        let mut q = a;
        const N: i64 = 42;
        for k in 1..=N {
            let l = N - k;
            let t = |x: i32, y: i32, z: i32, w: i32| {
                ((l * l * l * x as i64
                    + 3 * l * l * k * y as i64
                    + 3 * l * k * k * z as i64
                    + k * k * k * w as i64
                    + N * N * N / 2)
                    / (N * N * N)) as i32
            };
            let p = P(t(a.0, b.0, c.0, d.0), t(a.1, b.1, c.1, d.1));
            self.line(q, p);
            q = p;
        }
    }
    fn quadratic(&mut self, a: P, b: P, c: P) {
        let mut q = a;
        for k in 1i64..=18 {
            let l = 18 - k;
            let t = |x: i32, y: i32, z: i32| {
                ((l * l * x as i64 + 2 * l * k * y as i64 + k * k * z as i64 + 162) / 324) as i32
            };
            let p = P(t(a.0, b.0, c.0), t(a.1, b.1, c.1));
            self.line(q, p);
            q = p;
        }
    }
    pub fn fill(&mut self, ink: u8) {
        for y in self.lo..self.hi {
            let r = &mut self.spans[y];
            assert_eq!(r.n % 2, 0);
            let xs = &mut r.crossings[..r.n];
            xs.sort_unstable();
            for pair in xs.chunks_exact(2) {
                let x = y * self.w;
                self.data[x + pair[0] as usize..x + pair[1] as usize].fill(ink)
            }
            r.n = 0
        }
        self.lo = ROWS;
        self.hi = 0;
    }
    // In a 1024-unit drawing: pairs are lines. -1 introduces a cubic.
    pub fn shape(&mut self, ink: u8, points: &[i32]) {
        let p = |i| P::crest(points[i], points[i + 1]);
        let start = p(0);
        let mut now = start;
        let mut i = 2;
        while i < points.len() {
            if points[i] == -1 {
                self.cubic(now, p(i + 1), p(i + 3), p(i + 5));
                now = p(i + 5);
                i += 7;
            } else {
                self.line(now, p(i));
                now = p(i);
                i += 2;
            }
        }
        self.line(now, start);
        self.fill(ink);
    }
    pub fn dot(&mut self, ink: u8, x: i32, y: i32, a: i32, b: i32) {
        let s = a * 552 / 1000;
        let t = b * 552 / 1000;
        self.shape(
            ink,
            &[
                x + a,
                y,
                -1,
                x + a,
                y + t,
                x + s,
                y + b,
                x,
                y + b,
                -1,
                x - s,
                y + b,
                x - a,
                y + t,
                x - a,
                y,
                -1,
                x - a,
                y - t,
                x - s,
                y - b,
                x,
                y - b,
                -1,
                x + s,
                y - b,
                x + a,
                y - t,
                x + a,
                y,
            ],
        );
    }
    pub fn typeface(
        &mut self,
        ink: u8,
        ox: i32,
        baseline: i32,
        em: i32,
        contours: &[&[(i16, i16, bool)]],
    ) {
        let at = |sample: (i16, i16, bool)| {
            P(
                ox * 256 + (sample.0 as i32 * em * 256) / 1000,
                baseline * 256 - (sample.1 as i32 * em * 256) / 1000,
            )
        };
        for contour in contours {
            let first = contour[0];
            let last = contour[contour.len() - 1];
            let origin = if first.2 {
                at(first)
            } else if last.2 {
                at(last)
            } else {
                at(first).mid(at(last))
            };
            let mut prev = origin;
            let mut control = None;
            for &pt in contour.iter() {
                let p = at(pt);
                if pt.2 {
                    if let Some(off) = control.take() {
                        self.quadratic(prev, off, p)
                    } else {
                        self.line(prev, p)
                    }
                    prev = p;
                } else {
                    if let Some(off) = control.replace(p) {
                        let mid = off.mid(p);
                        self.quadratic(prev, off, mid);
                        prev = mid
                    }
                }
            }
            if let Some(off) = control {
                self.quadratic(prev, off, origin)
            } else {
                self.line(prev, origin)
            }
        }
        self.fill(ink);
    }
}
