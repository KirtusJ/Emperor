use super::*;

#[test]
fn paired_columns_cover_all_local_successor_choices() {
    // 8 dictionary positions, 25 independent low/high cell pairs apiece.
    // Every image is replayed for all 1,280 logical (seed, byte) pairs.
    for j in 0..8 {
        for a in 0..5 {
            for b in 0..5 {
                let data = table(5, 4, |q, x| {
                    if q == 4 || x >= 4 {
                        4
                    } else if q + 4 * (x as usize & 1) == j {
                        if x < 2 {
                            a
                        } else {
                            b
                        }
                    } else {
                        (j + q + usize::from(x)) % 5
                    }
                });
                let p = policy::Policy::read(&data).unwrap();
                let f = factor::four_columns(&p).unwrap();
                assert_eq!(ir::body(&f.ops).len(), 179);
                assert!(checked(&data, &p, &f).is_some());
            }
        }
    }
}

#[test]
fn paired_columns_check_the_boundary_and_the_original_failed_case() {
    let failed = [[1, 2, 0, 4], [2, 3, 4, 0], [3, 0, 1, 2], [4, 1, 2, 0]];
    let raw = table(5, 4, |q, x| {
        if x >= 4 || q == 4 {
            4
        } else {
            failed[q][x as usize]
        }
    });
    let found = verify(&raw);
    assert_eq!(ir::body(&found.ops).len(), 179);
    let z = table(5, 4, |_, _| 4);
    let all = policy::Policy::read(&z).unwrap();
    assert!(checked(&z, &all, &factor::four_columns(&all).unwrap()).is_some());
    for (q, x) in [(3, 4), (4, 0), (3, 63), (1, 255)] {
        let near = table(5, 4, |i, t| if (q, x) == (i, t) { 0 } else { 4 });
        assert!(factor::four_columns(&policy::Policy::read(&near).unwrap()).is_none());
    }
}

fn table(n: usize, sink: usize, f: impl Fn(usize, u8) -> usize) -> Vec<u8> {
    let mut out = b"FT01".to_vec();
    out.push(n as u8 - 1);
    for q in 0..n {
        for b in 0..=255u8 {
            let d = f(q, b);
            if b == 255 || f(q, b + 1) != d {
                out.extend([b, d as u8, u8::from(q != sink && d == sink)])
            }
        }
    }
    out
}

fn verify(raw: &[u8]) -> Found {
    let p = policy::Policy::read(raw).unwrap();
    let f = factor::factor(&p).unwrap();
    let files = checked(raw, &p, &f).unwrap();
    assert_eq!(files.len(), 4);
    f
}

#[test]
fn held_challenge_and_absorbing_seeds() {
    let data = include_bytes!("programs/interlock/policy.ft01");
    let f = verify(data);
    assert_eq!(
        ir::image(&f.ops, false),
        include_bytes!("programs/interlock/sysv.bin")
    );
    assert_eq!(
        ir::image(&f.ops, true),
        include_bytes!("programs/interlock/windows.bin")
    );
    assert_eq!(f.code[4], 255);
    // Every changed event fails the first-entry law or the canonical grammar.
    for at in (7..data.len()).step_by(3) {
        let mut other = *data;
        other[at] ^= 1;
        let p = policy::Policy::read(&other).unwrap();
        assert!(factor::factor(&p).is_none());
    }
}

#[test]
fn column_widths_and_unreachable_states() {
    for n in 2..=8 {
        for sink in 1..n {
            for shift in 0..=6 {
                let width = 1usize << shift;
                let base = 256 - 4 * width;
                let data = table(n, sink, |q, b| {
                    let x = usize::from(b);
                    if q == sink || x < base || (x - base) / width == q % 4 {
                        sink
                    } else {
                        q
                    }
                });
                let f = verify(&data);
                assert_eq!(f.code[sink], 255);
            }
        }
    }
}
#[test]
fn reject_uncounted_exit_and_unrepresentable_window() {
    let data = table(4, 3, |q, b| {
        if q == 3 {
            0
        } else if b == 1 {
            q
        } else {
            3
        }
    });
    assert!(factor::factor(&policy::Policy::read(&data).unwrap()).is_none());
    let sparse = table(2, 1, |q, b| if b == 0 || b == 255 { q } else { 1 });
    assert!(factor::factor(&policy::Policy::read(&sparse).unwrap()).is_none());
}
#[test]
fn orphaned_scratch_and_table_disagreement_are_rejected() {
    let data = include_bytes!("programs/interlock/policy.ft01");
    let mut f = verify(data);
    let p = policy::Policy::read(data).unwrap();
    f.code[1] = f.code[2];
    assert!(checked(data, &p, &f).is_none());
    let mut f = verify(data);
    f.ops.remove(0);
    assert!(checked(data, &p, &f).is_none());
}
