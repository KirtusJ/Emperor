//! Lossless transport of final guest pixels. PNG RGBA8, row filters 0/1/2,
//! single fixed-code DEFLATE block. This is an encoder, with no input parser.
const MASK: usize = 0x7fff;
const LEN: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const DIST: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

pub struct Writer<'a> {
    pub data: &'a mut [u8],
    pub pos: usize,
    words: u32,
    bits: u32,
}
impl<'a> Writer<'a> {
    pub fn new(data: &'a mut [u8]) -> Self {
        Self {
            data,
            pos: 0,
            words: 0,
            bits: 0,
        }
    }
    pub fn send(&mut self, bytes: &[u8]) {
        self.data[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
        self.pos += bytes.len();
    }
    fn word(&mut self, n: u32) {
        self.send(&n.to_be_bytes())
    }
    fn begin(&mut self, name: &[u8; 4]) -> usize {
        let p = self.pos;
        self.word(0);
        self.send(name);
        p
    }
    fn end(&mut self, p: usize) {
        let n = self.pos - p - 8;
        self.data[p..p + 4].copy_from_slice(&(n as u32).to_be_bytes());
        let mut crc = !0u32;
        for &b in &self.data[p + 4..self.pos] {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb88320)
            }
        }
        self.word(!crc);
    }
    fn bits(&mut self, n: u32, k: u32) {
        self.words |= n << self.bits;
        self.bits += k;
        while self.bits >= 8 {
            self.data[self.pos] = self.words as u8;
            self.pos += 1;
            self.words >>= 8;
            self.bits -= 8;
        }
    }
    fn code(&mut self, n: u32) {
        let (word, len) = match n {
            0..=143 => (0x30 + n, 8),
            144..=255 => (0x190 + n - 144, 9),
            256..=279 => (n - 256, 7),
            _ => (0xc0 + n - 280, 8),
        };
        self.bits(word.reverse_bits() >> (32 - len), len)
    }
    fn match_ref(&mut self, n: usize, d: usize) {
        let l = LEN.partition_point(|&k| k <= n) - 1;
        let j = DIST.partition_point(|&k| k <= d) - 1;
        self.code(257 + l as u32);
        self.bits(
            (n - LEN[l]) as u32,
            if l == 28 {
                0
            } else {
                (l as u32 / 4).saturating_sub(1)
            },
        );
        self.bits((j as u32).reverse_bits() >> 27, 5);
        self.bits((d - DIST[j]) as u32, (j as u32 / 2).saturating_sub(1));
    }
    fn block(&mut self, b: &[u8], index: &mut [u32]) {
        self.send(&[0x78, 1]);
        self.bits(3, 3);
        let mut s1 = 1u32;
        let mut s2 = 0u32;
        for &v in b {
            s1 = (s1 + v as u32) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        let (head, prev) = index.split_at_mut(65536);
        head.fill(0);
        let mut i = 0;
        let key = |k: usize| {
            let x = (b[k] as u32) << 16 | (b[k + 1] as u32) << 8 | b[k + 2] as u32;
            (x.wrapping_mul(0x9e37_79b9) >> 16) as usize
        };
        while i < b.len() {
            let cap = (b.len() - i).min(258);
            let (mut best, mut d) = (2, 0);
            if cap >= 3 {
                let mut p = head[key(i)] as usize;
                for _ in 0..10 {
                    if p == 0 || i + 1 - p > MASK {
                        break;
                    }
                    let j = p - 1;
                    let mut n = 0;
                    if b[j + best] == b[i + best] {
                        while n < cap && b[j + n] == b[i + n] {
                            n += 1
                        }
                        if n > best {
                            best = n;
                            d = i - j;
                            if best == cap {
                                break;
                            }
                        }
                    }
                    p = prev[j & MASK] as usize;
                }
            }
            if best < 3 {
                self.code(b[i] as u32);
                best = 1
            } else {
                self.match_ref(best, d)
            }
            for k in i..i + best {
                if k + 2 < b.len() {
                    let h = key(k);
                    prev[k & MASK] = head[h];
                    head[h] = (k + 1) as u32;
                }
            }
            i += best;
        }
        self.code(256);
        if self.bits > 0 {
            self.bits(0, 8 - self.bits)
        }
        self.word((s2 << 16) | s1);
    }
    pub fn image(
        &mut self,
        pixels: &[u32],
        w: usize,
        h: usize,
        raw: &mut [u8],
        chains: &mut [u32],
    ) {
        assert_eq!(pixels.len(), w * h);
        // Pixels in 0xAARRGGBB, converted here inside the guest.
        let stride = 4 * w + 1;
        let u = &mut raw[..stride * h];
        for y in 0..h {
            let mut score = [0usize; 3];
            let samples = |x: usize| {
                let c = pixels[y * w + x];
                let a = if x > 0 { pixels[y * w + x - 1] } else { 0 };
                let b = if y > 0 { pixels[(y - 1) * w + x] } else { 0 };
                [c, a, b]
            };
            for x in 0..w {
                let [c, a, b] = samples(x);
                for shift in [16, 8, 0, 24] {
                    for (k, predictor) in [0, a, b].iter().enumerate() {
                        let v = ((c >> shift) as u8).wrapping_sub((predictor >> shift) as u8);
                        score[k] += (v as i8).unsigned_abs() as usize;
                    }
                }
            }
            let mode = if score[2] <= score[1].min(score[0]) {
                2
            } else {
                (score[1] < score[0]) as usize
            };
            u[y * stride] = mode as u8;
            for x in 0..w {
                let [c, a, b] = samples(x);
                let t = [0, a, b][mode];
                for (k, s) in [16, 8, 0, 24].iter().enumerate() {
                    u[y * stride + 1 + x * 4 + k] = ((c >> s) as u8).wrapping_sub((t >> s) as u8);
                }
            }
        }
        let length = self.pos;
        self.word(0);
        self.send(b"\x89PNG\r\n\x1a\n");
        let header = self.begin(b"IHDR");
        self.word(w as u32);
        self.word(h as u32);
        self.send(&[8, 6, 0, 0, 0]);
        self.end(header);
        let color = self.begin(b"sRGB");
        self.send(&[0]);
        self.end(color);
        let stream = self.begin(b"IDAT");
        self.block(u, chains);
        self.end(stream);
        let end = self.begin(b"IEND");
        self.end(end);
        let n = (self.pos - length - 4) as u32;
        self.data[length..length + 4].copy_from_slice(&n.to_be_bytes());
    }
}
