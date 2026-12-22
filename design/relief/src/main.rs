//! Artwork is computed in PCP-OS, including masks, height fields, illumination,
//! pigment compositing, the wordmark and lossless PNG output.
#![no_std]
#![no_main]
mod birds;
mod entry_guard;
mod packet;
mod scan;
mod letters {
    include!("../build/letters.rs");
}
use pcp_game_guest::{digits, entry, exit, log, sleep_us, time_us, Display};
use relief::{Point, AREA, GRID};
use scan::{Mask, S};
entry!(render);
const W: usize = 1440;
const H: usize = 360;
const CAP: usize = W * H;
const FRAME: usize = 1920 * 1080 * 3;
static mut MESH: [Point; AREA] = [Point::ZERO; AREA];
static mut MASK: [u8; CAP * S * S] = [0; CAP * S * S];
static mut PAINT: [u32; CAP] = [0; CAP];
static mut LOGO: [u32; AREA] = [0; AREA];
static mut BORDER: [u8; AREA] = [0; AREA];
static mut SAMPLES: [u8; 4 * CAP + H] = [0; 4 * CAP + H];
static mut INDEX: [u32; 65536 + 32768] = [0; 65536 + 32768];
static mut OUTPUT: [u8; FRAME] = [0; FRAME];

#[cfg(emperor)]
const NAME: &[u8] = b"Emperor";
#[cfg(splendida)]
const NAME: &[u8] = b"Splendida";

/// Mix two straight colours at an 8-bit fractional position.
fn blend(a: u32, b: u32, v: u32) -> u32 {
    let v = v.min(256);
    let f = |s: u32| ((((a >> s) & 255) * (256 - v) + ((b >> s) & 255) * v + 128) >> 8) << s;
    f(16) | f(8) | f(0)
}
fn shade(a: u32, q: i32) -> u32 {
    let f = |s: u32| {
        let v = (a >> s) as u8 as i32;
        let levels = (v * q + 128) / 256 + ((q - 259).max(0) * (255 - v)) / 410;
        (levels.clamp(0, 255) as u32) << s
    };
    f(16) | f(8) | f(0)
}
fn tint(id: u8, x: usize, y: usize, light: i32) -> u32 {
    let v = ((2 * y + x) / 6) as u32;
    let (a, b) = birds::INK[id as usize];
    let color = blend(a, b, v);
    let contrast = if id == 1 { 74 } else { 148 };
    shade(color, 256 + (light - 256) * contrast / 256)
}

fn crest(mask: &mut [u8], mesh: &mut [Point], dist: &mut [u8], logo: &mut [u32]) {
    birds::draw(&mut Mask::new(mask, GRID, GRID));
    // Chamfer distance to nearest plate edge, measured on the unlit field.
    let id = |k: usize| mask[(S * (k / GRID) + 2) * (GRID * S) + S * (k % GRID) + 2];
    dist.fill(0);
    for i in GRID + 1..AREA - GRID - 1 {
        if id(i) == 0 || i % GRID == 0 || i % GRID == GRID - 1 {
            continue;
        }
        let v = id(i);
        if [i - 1, i + 1, i - GRID, i + GRID]
            .iter()
            .all(|&j| id(j) == v)
        {
            dist[i] = (dist[i - 1] + 3)
                .min(dist[i - GRID] + 3)
                .min(dist[i - GRID - 1] + 4)
                .min(dist[i - GRID + 1] + 4)
                .min(75)
        }
    }
    for i in (GRID + 1..AREA - GRID - 1).rev() {
        dist[i] = dist[i]
            .min(dist[i + 1] + 3)
            .min(dist[i + GRID] + 3)
            .min(dist[i + GRID - 1] + 4)
            .min(dist[i + GRID + 1] + 4);
    }
    for i in 0..AREA {
        let ink = id(i);
        let d = (dist[i] as u16).min(48);
        let height = if ink == 0 {
            0
        } else {
            60 + (d * (96 - d) + 55) / 110 + if ink == 1 { 0 } else { 6 }
        };
        // Use the red sample of the cyan palette entry as a light meter.
        // It never clips at the strongest light in the Relief 0.1.0 tables.
        mesh[i] = Point::new(height, 96).unwrap();
    }
    relief::illuminate(mesh).unwrap();
    // Smooth quantisation of height and palette without softening the
    // colour contours. Sample the light only within one material.
    for i in 0..AREA {
        dist[i] = (mesh[i].rgb() >> 16) as u8;
    }
    for i in 0..AREA {
        let (x, y) = (i % GRID, i / GRID);
        let mat = id(i);
        let mut exposure = 256;
        if mat != 0 && x >= 3 && x < GRID - 3 && y >= 3 && y < GRID - 3 {
            let kernel = [1u32, 6, 15, 20, 15, 6, 1];
            let (mut weight, mut level) = (0, 0);
            for (v, wy) in kernel.into_iter().enumerate() {
                for (u, wx) in kernel.into_iter().enumerate() {
                    let j = i + u + v * GRID - 3 * (1 + GRID);
                    if id(j) == mat {
                        weight += wx * wy;
                        level += wx * wy * dist[j] as u32;
                    }
                }
            }
            exposure = ((level * 256 + weight * 32) / (weight * 65)) as i32;
        }
        let (mut n, mut r, mut g, mut b) = (0u32, 0u32, 0u32, 0u32);
        let mut last = 0;
        let mut sample = 0;
        for yy in 0..S {
            let row = (y * S + yy) * (GRID * S) + x * S;
            for &ink in &mask[row..row + S] {
                if ink == 0 {
                    continue;
                }
                if last != ink {
                    sample = tint(ink, x, y, exposure);
                    last = ink
                }
                r += sample >> 16;
                g += (sample >> 8) & 255;
                b += sample & 255;
                n += 1;
            }
        }
        logo[i] = if n == 0 {
            0
        } else {
            ((n * 255 + 8) / 16) << 24
                | ((r + n / 2) / n) << 16
                | ((g + n / 2) / n) << 8
                | (b + n / 2) / n
        };
    }
}

/// Downsample at a pixel area integral. Preserve transparent coverage at
/// antialiased edges. Scale is expressed as source samples per output pixel.
fn mini(logo: &[u32], x: usize, y: usize, lim: usize) -> u32 {
    let x0 = x * GRID;
    let y0 = y * GRID;
    let x1 = x0 + GRID;
    let y1 = y0 + GRID;
    let (mut a, mut r, mut g, mut b) = (0u64, 0u64, 0u64, 0u64);
    for j in y0 / lim..y1.div_ceil(lim) {
        let dy = (y1.min((j + 1) * lim) - y0.max(j * lim)) as u64;
        for i in x0 / lim..x1.div_ceil(lim) {
            let dx = (x1.min((i + 1) * lim) - x0.max(i * lim)) as u64;
            let p = logo[j * GRID + i] as u64;
            let w = (p >> 24) * dx * dy;
            a += w;
            r += w * ((p >> 16) & 255);
            g += w * ((p >> 8) & 255);
            b += w * (p & 255);
        }
    }
    if a == 0 {
        return 0;
    }
    let alpha = (a + (AREA / 2) as u64) / AREA as u64;
    if alpha == 0 {
        return 0;
    }
    ((alpha << 24) | (((r + a / 2) / a) << 16) | (((g + a / 2) / a) << 8) | ((b + a / 2) / a))
        as u32
}
fn over(ground: u32, foreground: u32) -> u32 {
    let a = foreground >> 24;
    0xff000000 | blend(ground, foreground, a + a / 128)
}
fn word(mask: &mut [u8], pixels: &mut [u32], logo: &[u32], dark: bool) {
    let em = 211;
    let width = NAME
        .iter()
        .map(|&ch| letters::letter(ch).0 - 6)
        .sum::<i32>()
        * em
        / 1000;
    let side = 304;
    let left = (W - side - 48 - width as usize) / 2;
    let mut x = (left + side + 48) as i32;
    let mut letters = Mask::new(mask, W, H);
    for &ch in NAME {
        let (adv, paths) = letters::letter(ch);
        letters.typeface(1, x, 239, em, paths);
        x += (adv - 6) * em / 1000;
    }
    for (i, p) in pixels.iter_mut().enumerate() {
        let (x, y) = (i % W, i / W);
        let ramp = ((3 * x + 2 * y) * 256 / (3 * W + 2 * H)) as u32;
        let (base, ink) = if dark {
            (blend(0x142f45, 0x081726, ramp), 0xf8f6ef)
        } else {
            (blend(0xf2f5f4, 0xfffcf5, ramp), 0x102437)
        };
        let base = base | 0xff000000;
        if (left..left + side).contains(&x) && (28..28 + side).contains(&y) {
            *p = over(base, mini(logo, x - left, y - 28, side));
            continue;
        }
        let mut n = 0;
        for j in 0..S {
            let q = (S * y + j) * S * W + x * S;
            n += mask[q..q + S].iter().map(|&v| v as u32).sum::<u32>();
        }
        *p = 0xff000000 | blend(base, ink, 16 * n)
    }
}
fn number(x: u32) {
    let mut buf = [0; 10];
    log(digits(x, &mut buf).as_bytes())
}
#[no_mangle]
pub extern "C" fn render() -> ! {
    let Some(claim) = entry_guard::claim() else {
        exit(7);
    };
    render_once(claim)
}

// Keep the renderer's large stack frame behind the entry check.
#[inline(never)]
fn render_once(_claim: entry_guard::Claim) -> ! {
    // SAFETY: The unique claim is consumed by this call. These eight
    // distinct arrays have no other access sites.
    let (mesh, mask, pixels, logo, border, samples, index, data) = unsafe {
        (
            &mut *core::ptr::addr_of_mut!(MESH),
            &mut *core::ptr::addr_of_mut!(MASK),
            &mut *core::ptr::addr_of_mut!(PAINT),
            &mut *core::ptr::addr_of_mut!(LOGO),
            &mut *core::ptr::addr_of_mut!(BORDER),
            &mut *core::ptr::addr_of_mut!(SAMPLES),
            &mut *core::ptr::addr_of_mut!(INDEX),
            &mut *core::ptr::addr_of_mut!(OUTPUT),
        )
    };
    let mut display = Display::new(1920, 1080);
    log(b"RELIEF START\n");
    let mut pack = packet::Writer::new(data);
    pack.send(b"PCPROO01");
    pack.send(&[u8::from(cfg!(splendida)), 4]);
    crest(mask, mesh, border, logo);
    log(b"RELIEF SHADED\n");
    pack.image(logo, GRID, GRID, samples, index);
    for dark in [false, true] {
        word(mask, pixels, logo, dark);
        pack.image(pixels, W, H, samples, index);
    }
    for j in 0..64 {
        for i in 0..64 {
            pixels[j * 64 + i] = mini(logo, i, j, 64)
        }
    }
    pack.image(&pixels[..4096], 64, 64, samples, index);
    let size = pack.pos;
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &pack.data[..size] {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521
    }
    display.draw(|fb, w, h, stride| {
        assert_eq!((w, h), (1920, 1080));
        for (i, c) in data.chunks_exact(3).enumerate().take(size.div_ceil(3)) {
            fb[(i / w) * stride + i % w] = u32::from_be_bytes([0, c[0], c[1], c[2]]);
        }
    });
    log(b"RELIEF PNG ");
    number(size as u32);
    log(b" CHECK ");
    number((b << 16) | a);
    log(b"\n");
    let done = time_us() + 45_000_000;
    while time_us() < done {
        if display.next_press().is_some() {
            exit(0)
        }
        sleep_us(8000)
    }
    exit(6)
}
