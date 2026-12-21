//! Optional cross-project test. Build explicitly as documented in TESTING.md.
//! Only inert input data and the public APIs of two separately written readers.
//! No execution of candidate functions.
use emperor_fold::{check, Abi};
use splendida::fold::{self, Error};

fn other(a: Abi) -> fold::Abi {
    match a {
        Abi::SystemV => fold::Abi::SystemV,
        Abi::Windows => fold::Abi::Windows,
    }
}

// Under a well-formed, total singleton specification, a transition
// mismatch still establishes that Splendida accepted the code shape.
fn syntax(a: Abi, code: &[u8]) -> bool {
    let table = b"FT01\0\xff\0\0";
    let mut map = *b"SF01\x01\0\0";
    map[4] = other(a) as u8;
    let typed = check(a, code).is_ok();
    let parsed = match fold::check(other(a), code, table, &map) {
        Ok(_) | Err(Error::Step { .. }) => true,
        Err(Error::Code) => false,
        Err(e) => panic!("unexpected failure {e:?}"),
    };
    assert_eq!(typed, parsed, "{a:?} {code:02x?}");
    typed
}

fn wrap(a: Abi, body: &[u8]) -> Vec<u8> {
    let mut out = match a {
        Abi::SystemV => vec![0x48, 0x89, 0xf9, 0x44, 0x0f, 0xb6, 0xd2, 0x89, 0xf2],
        Abi::Windows => vec![0x45, 0x0f, 0xb6, 0xd0],
    };
    let d = (13 + body.len()) as u8;
    out.extend([
        0x31, 0xc0, 0x45, 0x31, 0xc9, 0x41, 0x39, 0xd1, 0x73, d, 0x46, 0x0f, 0xb6, 0x04, 0x09,
    ]);
    out.extend_from_slice(body);
    out.extend([
        0x41,
        0xff,
        0xc1,
        0x41,
        0x39,
        0xd1,
        0x72,
        d.wrapping_neg(),
        0x49,
        0xc1,
        0xe2,
        0x20,
        0x4c,
        0x09,
        0xd0,
        0xc3,
    ]);
    out
}

// Export the *entire* transition function of the first interpreter to
// an uncompressed state space with canonical run lengths. The second
// checker must recover every event and successor with the identity map.
// Agreement is evidence of interoperability. Both readers can be wrong.
fn meaning(a: Abi, code: &[u8]) {
    let t = check(a, code).unwrap();
    let mut table = b"FT01\xff".to_vec();
    let mut map = vec![b'S', b'F', b'0', b'1', other(a) as u8, 255];
    for state in 0..=255u8 {
        map.push(state);
        let mut last = t.step(state, 0);
        for b in 1..=255u8 {
            let new = t.step(state, b);
            if new != last {
                table.extend([b - 1, last.0, u8::from(last.1)]);
                last = new;
            }
        }
        table.extend([255, last.0, u8::from(last.1)]);
    }
    fold::check(other(a), code, &table, &map).unwrap();
    // Flip the last event, preserving canonicality. If this merges the
    // last two runs, join them by extending the earlier one.
    let n = table.len();
    table[n - 1] ^= 1;
    if table[n - 6] != 255 && table[n - 5..n - 3] == table[n - 2..n] {
        table[n - 6] = 255;
        table.truncate(n - 3);
    }
    assert!(matches!(
        fold::check(other(a), code, &table, &map),
        Err(Error::Step { state: 255, .. })
    ));
}

#[derive(Default)]
struct Counts {
    records: u64,
    typed: u64,
}

impl Counts {
    fn observe(&mut self, a: Abi, code: &[u8]) {
        self.records += 1;
        self.typed += u64::from(syntax(a, code));
    }
    fn report(&self, tag: &str) {
        println!("{tag} records={} accepted={}", self.records, self.typed)
    }
}

fn edits() {
    let originals: [(Abi, &[u8]); 6] = [
        (Abi::Windows, include_bytes!("../examples/pair-windows.bin")),
        (Abi::Windows, include_bytes!("../examples/mask-windows.bin")),
        (
            Abi::Windows,
            include_bytes!("../examples/lost-carry-windows.bin"),
        ),
        (Abi::SystemV, include_bytes!("../examples/pair-sysv.bin")),
        (Abi::SystemV, include_bytes!("../examples/mask-sysv.bin")),
        (
            Abi::SystemV,
            include_bytes!("../examples/lost-carry-sysv.bin"),
        ),
    ];
    let mut n = Counts::default();
    for (a, p) in originals {
        meaning(a, p);
        for i in 0..p.len() {
            let mut b = p.to_vec();
            for v in 0..=255u8 {
                if v == p[i] {
                    continue;
                }
                b[i] = v;
                n.observe(a, &b)
            }
        }
    }
    n.report("one_byte_replacements");
}

// Fill all three lanes before inspecting the inserted operation.
// Initial ModR/M fields, group digits, and SETcc fields are varied in turn.
fn fields() {
    let mut n = Counts::default();
    for a in [Abi::Windows, Abi::SystemV] {
        let head = [0x45, 0x89, 0xc3];
        let tail = [0x45, 0x31, 0xc0, 0x44, 0x01, 0xc0];
        for m in 0..=255u8 {
            let mut observe =
                |mid: &[u8]| n.observe(a, &wrap(a, &[&head[..], mid, &tail[..]].concat()));
            for op in [0x89, 0x21, 0x09, 0x31] {
                observe(&[0x45, op, m]);
            }
            observe(&[0x41, 0xf6, m]);
            for k in [0, 1, 2, 127, 128, 195, 255] {
                observe(&[0x41, 0x80, m, k]);
                observe(&[0x41, 0x80, m, k, 0x41, 0x0f, 0x94, 0xc3]);
            }
            for cc in 0..=255u8 {
                observe(&[0x45, 0x39, m, 0x41, 0x0f, cc, 0xc3]);
                observe(&[0x45, 0x39, 0xd0, 0x41, 0x0f, cc, m]);
            }
            n.observe(a, &wrap(a, &[0x45, 0x31, 0xc0, 0x44, 1, m]));
        }
    }
    n.report("field_variations");
}

// Reproducible ordinary sampling of combinations of legal instructions.
fn draw(s: &mut u32) -> u8 {
    *s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*s >> 24) as u8
}
fn lane(s: &mut u32) -> u8 {
    [0, 2, 3][usize::from(draw(s) % 3)]
}

fn compositions() {
    let mut rng = 0x6566_3031;
    let mut amounts = 0;
    for i in 0..256 {
        let abi = if i % 2 == 0 {
            Abi::Windows
        } else {
            Abi::SystemV
        };
        let mut body = vec![0x45, 0x89, 0xc3];
        for _ in 0..(2 + draw(&mut rng) % 19) {
            let x = lane(&mut rng);
            let y = lane(&mut rng);
            let m = 192 + 8 * y + x;
            let k = draw(&mut rng);
            let cc = 0x92 + draw(&mut rng) % 6;
            let z = 192 + lane(&mut rng);
            match draw(&mut rng) % 10 {
                0 => body.extend([0x45, 0x89, m]),
                1 => body.extend([0x45, 0x09, m]),
                2 => body.extend([0x45, 0x21, m]),
                3 => body.extend([0x45, 0x31, m]),
                4 => body.extend([0x41, 0xf6, 0xd8 + x]),
                5 => body.extend([0x41, 0x80, 0xe0 + x, k]),
                6 => body.extend([0x41, 0x80, 0xc8 + x, k]),
                7 => body.extend([0x41, 0x80, 0xf0 + x, k]),
                8 => body.extend([0x45, 0x39, m, 0x41, 0x0f, cc, z]),
                _ => body.extend([0x41, 0x80, 0xf8 + x, k, 0x41, 0x0f, cc, z]),
            }
            if body.len() > 94 {
                break;
            }
        }
        // Event uses a tested lane. The next state remains visible.
        let cc = 0x92 + draw(&mut rng) % 6;
        body.extend([0x45, 0x39, 0xd0, 0x41, 0x0f, cc, 0xc3, 0x44, 1, 0xd8]);
        assert!(body.len() <= 114);
        meaning(abi, &wrap(abi, &body));
        amounts += 1;
    }
    println!(
        "composed bodies={amounts} additional step comparisons={}",
        amounts * 65536
    );
}
fn main() {
    edits();
    fields();
    compositions()
}
