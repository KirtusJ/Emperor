//! Offline, bounded ER01 proposer. Does not install or execute programs.
#![forbid(unsafe_code)]
mod factor;
mod ir;
mod policy;
#[path = "../src/bin/regular/mod.rs"]
mod regular;
mod search;

use emperor_fold::{register, Abi};
use search::{first, refine, represent, Found, Random, Settings};
use splendida::fold::{self, Profile};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    process::exit,
};

fn usage() -> ! {
    eprintln!("synthesize POLICY NEW_DIRECTORY [--steps N] [--tries N] [--attempts N] [--seed N] [--small] [--from IMAGE er01|ef01]");
    eprintln!("synthesize POLICY NEW_DIRECTORY --factor");
    eprintln!("synthesize --cost IMAGE er01|ef01");
    exit(3)
}
fn number(v: Option<String>, max: u64) -> u64 {
    v.and_then(|s| s.parse().ok())
        .filter(|n| *n > 0 && *n <= max)
        .unwrap_or_else(|| usage())
}
fn abort(msg: &str, code: i32) -> ! {
    eprintln!("{msg}");
    exit(code)
}

fn read(path: &str, max: usize) -> Vec<u8> {
    fn fail() -> ! {
        abort("expected a readable regular file", 3)
    }
    let f = regular::open(path).unwrap_or_else(|_| fail());
    let mut data = Vec::with_capacity(max + 1);
    f.take(max as u64 + 1)
        .read_to_end(&mut data)
        .unwrap_or_else(|_| fail());
    if data.len() > max {
        abort("input exceeds profile size", 2)
    }
    data
}
fn load(path: &str, kind: &str) -> Vec<ir::Op> {
    let er = match kind {
        "er01" => true,
        "ef01" => false,
        _ => usage(),
    };
    let raw = read(path, register::MAX_IMAGE);
    let ok = if er {
        register::check(Abi::SystemV, &raw).is_ok()
    } else {
        emperor_fold::check(Abi::SystemV, &raw).is_ok()
    };
    ok.then(|| ir::parse(&raw, er))
        .flatten()
        .filter(|v| ir::typed(v))
        .unwrap_or_else(|| abort("unsupported starting image", 2))
}

/// Check both exact images against the same policy before creating anything.
fn checked(raw: &[u8], policy: &policy::Policy, f: &Found) -> Option<Vec<(String, Vec<u8>)>> {
    if !ir::typed(&f.ops)
        || ir::body(&f.ops).len() > ir::MAX_BODY
        || search::failure(&f.ops, policy, &f.code).is_some()
    {
        return None;
    }
    let mut files = Vec::new();
    for (name, abi, other) in [
        ("sysv", Abi::SystemV, fold::Abi::SystemV),
        ("windows", Abi::Windows, fold::Abi::Windows),
    ] {
        let image = ir::image(&f.ops, abi == Abi::Windows);
        let mut map = b"SF01".to_vec();
        map.extend([other as u8, policy.states as u8 - 1]);
        map.extend(&f.code[..policy.states]);
        let typed = register::check(abi, &image).ok()?;
        fold::check_profile(Profile::Er01, other, &image, raw, &map).ok()?;
        for (q, row) in policy.cell.iter().enumerate() {
            for (b, &(d, e)) in row.iter().enumerate() {
                if typed.step(f.code[q], b as u8) != (f.code[usize::from(d)], e) {
                    return None;
                }
            }
        }
        files.push((format!("{name}.bin"), image));
        files.push((format!("{name}.sf01"), map));
    }
    Some(files)
}
// Cooperative writers in a private, stable parent. A partially filled
// directory is never a handoff. A consumer must also require exit success.
fn publish(out: &Path, raw: &[u8], files: Vec<(String, Vec<u8>)>) -> io::Result<()> {
    fs::create_dir(out)?;
    let put = |name: &str, data: &[u8]| -> io::Result<()> {
        let mut f = fs::File::create_new(out.join(name))?;
        f.write_all(data)?;
        f.sync_all()
    };
    put("policy.ft01", raw)?;
    for (name, data) in files {
        put(&name, &data)?;
    }
    put("COMPLETE", b"ER01\n")
}

fn main() {
    let mut args = std::env::args_os()
        .skip(1)
        .map(|a| a.into_string().unwrap_or_else(|_| usage()));
    let policy_path = args.next().unwrap_or_else(|| usage());
    if policy_path == "--cost" {
        let path = args.next().unwrap_or_else(|| usage());
        let kind = args.next().unwrap_or_else(|| usage());
        if args.next().is_some() {
            usage()
        }
        let ops = load(&path, &kind);
        println!("{:?} {ops:?}", ir::cost(&ops));
        return;
    }
    let output = args.next().unwrap_or_else(|| usage());
    let mut set = Settings {
        small: false,
        steps: 20_000_000,
        max_ops: 26,
    };
    let (mut tries, mut seed, mut attempts, mut from) = (4u64, 1u64, 64usize, None);
    let mut flags = std::collections::BTreeSet::new();
    while let Some(a) = args.next() {
        if !flags.insert(a.clone()) {
            usage()
        }
        match a.as_str() {
            "--steps" => set.steps = number(args.next(), 100_000_000) as _,
            "--tries" => tries = number(args.next(), 64),
            "--seed" => seed = number(args.next(), u64::MAX),
            "--attempts" => attempts = number(args.next(), 512) as usize,
            "--small" => set.small = true,
            "--factor" => (),
            "--from" => {
                from = Some(load(
                    &args.next().unwrap_or_else(|| usage()),
                    &args.next().unwrap_or_else(|| usage()),
                ))
            }
            _ => usage(),
        }
    }
    let direct = flags.contains("--factor");
    // Upper bound on stochastic loop iterations, including unsuccessful
    // first-stage attempts. This is not a processor-time guarantee.
    let steps = set.steps as u64;
    let work = tries
        * (steps
            + if from.is_none() {
                steps / 8 * attempts as u64
            } else {
                0
            });
    if direct && flags.len() != 1 || set.steps < 8 || work > 1_000_000_000 {
        usage()
    }
    if Path::new(&output).try_exists().unwrap_or(true) {
        abort("output directory must be new", 3)
    }
    let raw = read(&policy_path, 5 + 16 * 3 * 256);
    fold::Table::parse(&raw).unwrap_or_else(|_| abort("invalid or noncanonical FT01", 2));
    let policy = policy::Policy::read(&raw).unwrap_or_else(|| abort("invalid FT01", 2));
    if policy.states > 16 || policy.classes > 64 {
        abort("policy outside proposal limits", 2)
    }
    let proposal = if direct {
        factor::factor(&policy)
    } else {
        let mut best: Option<Found> = from.map(|ops| {
            let code = represent(&ops, &policy).unwrap_or_else(|| {
                eprintln!("the starting image does not implement the policy");
                exit(2)
            });
            Found { ops, code }
        });
        let start = best.clone();
        for i in 0..tries {
            let mut r = Random(
                seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)
                    .wrapping_add(i.wrapping_mul(0x1234_5678_9abd))
                    | 1,
            );
            // Refine the best program, or look for a new one and refine that.
            let base = if i % 2 == 1 || start.is_some() {
                best.clone()
            } else {
                None
            };
            let base = base.or_else(|| {
                let t = std::time::Instant::now();
                let f = first(
                    &policy,
                    &Settings {
                        steps: set.steps / 8,
                        ..set
                    },
                    attempts,
                    &mut r,
                );
                eprintln!(
                    "try {i}: first {:?} after {:.0?}",
                    f.as_ref().map(|f| ir::cost(&f.ops)),
                    t.elapsed()
                );
                f
            });
            let found = base.map(|b| refine(&policy, &b, &set, &mut r));
            if let Some(f) = &found {
                eprintln!(
                    "try {i}: {:?} score {}",
                    ir::cost(&f.ops),
                    set.score(&f.ops)
                );
            }
            if let Some(f) = found {
                if best
                    .as_ref()
                    .is_none_or(|b| set.score(&f.ops) < set.score(&b.ops))
                {
                    best = Some(f)
                }
            }
        }
        best
    };
    let Some(f) = proposal else {
        abort("no proposal under this method and budget", 1)
    };
    let files =
        checked(&raw, &policy, &f).unwrap_or_else(|| abort("receiver or model disagreed", 4));
    publish(Path::new(&output), &raw, files)
        .unwrap_or_else(|e| abort(&format!("publication failed: {e}"), 3));
    println!(
        "{} {:?} states {:02x?}",
        if direct { "factor" } else { "search" },
        ir::cost(&f.ops),
        &f.code[..policy.states]
    );
    f.ops.iter().for_each(|op| println!("  {}", show(op)));
}

fn show(op: &ir::Op) -> String {
    use ir::{Arg, Op};
    let l = |x: &usize| ["X", "Y", "Z"][*x];
    let a = |a: &Arg| match a {
        Arg::Reg(y) => l(y).to_string(),
        Arg::Imm(k) => format!("{k:02x}"),
    };
    match op {
        Op::Copy(x, y) => format!("{} = {}", l(x), l(y)),
        Op::Neg(x) => format!("{0} = -{0}", l(x)),
        Op::Logic(k, x, v) => format!("{} {}= {}", l(x), ["&", "|", "^"][*k as usize], a(v)),
        Op::Set(x, v, c, z) => format!(
            "{} = {} {} {}",
            l(z),
            l(x),
            ["<", ">=", "==", "!=", "<=", ">"][*c as usize],
            a(v)
        ),
        Op::Emit(x) => format!("emit {}", l(x)),
        Op::Bank(f, _) => format!(
            "Z = bank{}",
            ir::rows(f)
                .iter()
                .map(|(c, w)| format!(" {c:02x}:{w:016x}"))
                .collect::<String>()
        ),
        Op::Window {
            base,
            shift,
            mask,
            miss,
        } => format!(
            "X = {}window {base:02x} shift {shift} mask {mask:08x}",
            if *miss { "not " } else { "" }
        ),
        Op::Replace(w) => format!("Y = {w:08x}[Y]"),
    }
}

#[cfg(test)]
mod factor_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use ir::{Arg, Op};

    /// This model against Emperor's, on every state byte and input.
    #[test]
    fn existing_images_round_trip() {
        for name in ["members", "utf8", "mbox", "frames", "frames/detail"] {
            let raw = fs::read(format!("../applications/{name}/sysv.bin")).unwrap();
            let ops = ir::parse(&raw, true).unwrap();
            let again = ir::image(&ops, false);
            let (a, b) = (
                register::check(Abi::SystemV, &raw).unwrap(),
                register::check(Abi::SystemV, &again).unwrap(),
            );
            for q in 0..=255 {
                for x in 0..=255 {
                    assert_eq!(a.step(q, x), b.step(q, x), "{name} {q} {x}");
                    assert_eq!(
                        a.step(q, x),
                        search::step(&ops, q, x),
                        "{name} model {q} {x}"
                    );
                }
            }
            assert!(ir::typed(&ops), "{name}");
        }
    }

    #[test]
    fn random_programs_match_the_receiver() {
        let mut r = Random(77);
        let raw = fs::read("../applications/utf8/scalars.ft01").unwrap();
        let policy = policy::Policy::read(&raw).unwrap();
        let (mut seen, mut refused) = (0, 0);
        while seen < 3000 {
            let f = search::wander(&policy, 60, &mut r);
            let image = ir::image(&f, seen % 2 == 0);
            if ir::cost(&f).bytes as usize > ir::MAX_BODY {
                continue;
            }
            let abi = if seen % 2 == 0 {
                Abi::Windows
            } else {
                Abi::SystemV
            };
            let t = register::check(abi, &image);
            assert!(!ir::typed(&f) || t.is_ok(), "{f:?} {t:?}");
            let Ok(t) = t else {
                refused += 1;
                continue;
            };
            if !ir::typed(&f) {
                continue;
            }
            seen += 1;
            assert_eq!(
                image.len() as i32,
                ir::cost(&f).bytes + if abi == Abi::Windows { 40 } else { 42 }
            );
            for _ in 0..200 {
                let (q, x) = (r.word() as u8, r.word() as u8);
                assert_eq!(t.step(q, x), search::step(&f, q, x), "{f:?} {q} {x}");
            }
        }
        assert!(refused > 0);
    }

    #[test]
    fn row_count_is_minimal() {
        // Every partition of short label patterns, by dynamic programming.
        let mut r = Random(5);
        for _ in 0..300 {
            let k = 1 + r.below(5);
            let cuts: Vec<usize> = (0..k).map(|_| r.below(256)).collect();
            let f: [u8; 256] =
                core::array::from_fn(|x| (cuts.iter().filter(|&&c| c <= x).count() * 5 % 7) as u8);
            if f.iter().all(|&v| v == 0) {
                continue;
            }
            let mut best = vec![usize::MAX; 257];
            best[0] = 0;
            for a in 0..256 {
                if best[a] == usize::MAX {
                    continue;
                }
                let mut word = [None; 16];
                for b in a..256 {
                    if word[b % 16].is_some_and(|v| v != f[b]) {
                        break;
                    }
                    word[b % 16] = Some(f[b]);
                    let zero = a == 0 && f[..=b].iter().all(|&v| v == 0);
                    best[b + 1] = best[b + 1].min(best[a] + usize::from(!zero));
                }
            }
            assert_eq!(ir::rows(&f).len(), best[256]);
        }
    }

    #[test]
    fn a_known_policy_is_solved() {
        // A line feed after a carriage return, as in the first EF01 example.
        let raw = b"FT01\x01\x0c\0\0\x0d\x01\0\xff\0\0\x09\0\0\x0a\0\x01\x0c\0\0\x0d\x01\0\xff\0\0";
        let policy = policy::Policy::read(raw).unwrap();
        let set = Settings {
            small: true,
            steps: 2_000_000,
            max_ops: 12,
        };
        let mut r = Random(3);
        let mut found = vec![];
        for _ in 0..6 {
            let f = first(&policy, &set, 40, &mut r).unwrap();
            found.push(refine(&policy, &f, &set, &mut r));
        }
        let f = found.into_iter().min_by_key(|f| set.score(&f.ops)).unwrap();
        assert!(ir::cost(&f.ops).bytes <= 25, "{:?}", f.ops);
        // Dead rules around a correct program are removed.
        let mut padded = f.clone();
        padded.ops.extend([Op::Copy(ir::Z, ir::Y), Op::Neg(ir::Z)]);
        let none = Settings { steps: 0, ..set };
        assert!(refine(&policy, &padded, &none, &mut r).ops.len() <= f.ops.len());
        assert_eq!(represent(&f.ops, &policy).unwrap()[..2], f.code[..2]);
        let wrong = vec![Op::Set(ir::X, Arg::Imm(10), 2, ir::X), Op::Emit(ir::X)];
        assert!(represent(&wrong, &policy).is_none());
    }
}
