use super::*;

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
