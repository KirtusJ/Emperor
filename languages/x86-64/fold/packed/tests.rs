use super::*;
mod positions;
use splendida::fold::Table;

const POLICIES: [&[u8]; 3] = [
    include_bytes!("../applications/blocks/blocks.ft01"),
    include_bytes!("../applications/mbox/starts.ft01"),
    include_bytes!("../applications/utf8/scalars.ft01"),
];
const ABIS: [Abi; 2] = [Abi::SystemV, Abi::Windows];
const MODES: [Layout; 2] = [Layout::P32, Layout::P64];

fn material(m: Layout, raw: &[u8]) -> Aligned<2048> {
    let layout = if m == Layout::P32 {
        claims::Layout::P32
    } else {
        claims::Layout::P64
    };
    let mut data = Aligned([0u8; 2048]);
    let pack = claims::derive(layout, raw).unwrap();
    data.0[..m.bytes()].copy_from_slice(pack.as_bytes());
    data
}

fn original(m: Layout, a: Abi) -> &'static [u8] {
    match (m, a) {
        (Layout::P32, Abi::Windows) => include_bytes!("p32-windows.bin"),
        (Layout::P32, Abi::SystemV) => include_bytes!("p32-sysv.bin"),
        (Layout::P64, Abi::Windows) => include_bytes!("p64-windows.bin"),
        (Layout::P64, Abi::SystemV) => include_bytes!("p64-sysv.bin"),
    }
}

fn reference(t: &Table<'_>, v: &mut Report, bytes: &[u8]) {
    for &x in bytes {
        let e = t.step(v.state, x).unwrap();
        v.state = e.next;
        v.count += u64::from(e.event);
        v.length += 1;
    }
}

#[test]
fn no_downgrade_or_skipped_load_fence() {
    let policy = POLICIES[0];
    for m in MODES {
        let rows = material(m, policy);
        let data = &rows.0[..m.bytes()];
        let pl = if m == Layout::P32 {
            claims::Layout::P32
        } else {
            claims::Layout::P64
        };
        for a in ABIS {
            let pa = if a == Abi::Windows {
                ProofAbi::Windows
            } else {
                ProofAbi::SystemV
            };
            let linked = linked::linked(m, a).unwrap();
            let check = |b: &[u8]| {
                let x = types::check_fenced(m, a, b, data);
                let y = claims::check_fenced(pl, pa, policy, b, data);
                assert!(x.is_err() && y.is_err());
            };
            assert!(types::check(m, a, linked, data).is_err());
            assert!(claims::check(pl, pa, policy, linked, data).is_err());
            check(original(m, a));
            let mut bytes = [0; types::MAX_FENCED];
            let image = &mut bytes[..linked.len()];
            image.copy_from_slice(linked);
            for i in 0..image.len() {
                for b in 0..8 {
                    image[i] ^= 1 << b;
                    check(image);
                    image[i] ^= 1 << b;
                }
            }
            // Leave LFENCE in the file but retarget the loop past it.
            let at = image.len() - 15;
            image[at] += 3;
            check(image);
        }
    }
}

#[test]
fn linked_symbols_and_every_edge() {
    let mut calls = 0;
    for m in MODES {
        for a in ABIS {
            let linked = linked::linked(m, a).unwrap();
            let old = original(m, a);
            assert_eq!(linked.len(), old.len() + 3);
            let prefix = if a == Abi::Windows { 10 } else { 11 };
            assert_eq!(&linked[prefix + 9..prefix + 12], &[15, 174, 232]);
            let mut bytes = [0u8; types::MAX_FENCED];
            bytes[..linked.len()].copy_from_slice(linked);
            bytes.copy_within(prefix + 12..linked.len(), prefix + 9);
            bytes[prefix + 5] -= 3;
            bytes[old.len() - 15] += 3;
            assert_eq!(&bytes[..old.len()], old);
            for policy in POLICIES {
                let table = Table::parse(policy).unwrap();
                let aligned = material(m, policy);
                let data = &aligned.0[..m.bytes()];
                let binding = Binding::check(m, a, policy, data).unwrap();
                for s in 0..table.states() as u8 {
                    assert_eq!(binding.call(s, &[]), Ok(u64::from(s) << 32));
                    for b in 0..=255 {
                        let want = table.step(s, b).unwrap();
                        assert_eq!(
                            binding.call(s, &[b]),
                            Ok((u64::from(want.next) << 32) + u64::from(want.event))
                        );
                        calls += 1;
                    }
                }
                assert_eq!(
                    binding.call(table.states() as u8, &[]),
                    Err(Failure::Report)
                );
                let mut r = binding.start();
                let mut expect = Report::default();
                reference(&table, &mut expect, data);
                assert_eq!(r.push(data).unwrap(), expect);
            }
        }
    }
    assert_eq!(calls, 18432);
}

#[test]
fn transfer_and_rollback() {
    let mut seed = 0x3e59b47du32;
    let mut stream = [0; 8192];
    for chunk in stream.chunks_exact_mut(4) {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        chunk.copy_from_slice(&seed.to_ne_bytes());
    }
    let mut switches = 0;
    for (i, policy) in POLICIES.into_iter().enumerate() {
        let table = Table::parse(policy).unwrap();
        let t32 = material(Layout::P32, policy);
        let t64 = material(Layout::P64, policy);
        let other = POLICIES[(i + 1) % 3];
        let foreign = material(Layout::P32, other);
        let valid_wrong =
            Binding::check(Layout::P32, Abi::SystemV, other, &foreign.0[..1024]).unwrap();
        let bindings = [
            Binding::check(Layout::P32, Abi::Windows, policy, &t32.0[..1024]).unwrap(),
            Binding::check(Layout::P32, Abi::SystemV, policy, &t32.0[..1024]).unwrap(),
            Binding::check(Layout::P64, Abi::Windows, policy, &t64.0).unwrap(),
            Binding::check(Layout::P64, Abi::SystemV, policy, &t64.0).unwrap(),
        ];
        // A de Bruijn cycle over four symbols covers all ordered pairs.
        let order = [0, 0, 1, 0, 2, 0, 3, 1, 1, 2, 1, 3, 2, 2, 3, 3];
        let mut reader = bindings[3].start();
        let mut want = Report::default();
        for (j, b) in stream.iter().enumerate() {
            let k = order[j % order.len()];
            reader.switch(bindings[k]).unwrap();
            switches += 1;
            assert_eq!(reader.switch(valid_wrong), Err(Failure::DifferentPolicy));
            assert_eq!(reader.report(), want);
            let active = reader.binding();
            assert_eq!(
                (active.m, active.a, active.claim.policy()),
                (bindings[k].m, bindings[k].a, policy)
            );
            assert_eq!(reader.push(&[]), Ok(want));
            reference(&table, &mut want, &[*b]);
            assert_eq!(reader.push(&[*b]), Ok(want));
        }
        let mut at_limit = bindings[0].start();
        at_limit.view.length = u64::MAX;
        let checkpoint = at_limit.report();
        assert_eq!(at_limit.push(&[7]), Err(Failure::Overflow));
        assert_eq!(at_limit.report(), checkpoint);
        assert_eq!(at_limit.push(&[]), Ok(checkpoint));
    }
    assert_eq!(switches, 24576);
}

#[test]
fn alignment_and_wrong_data() {
    let policy = POLICIES[2];
    let mut unaligned = Aligned([0u8; 2049]);
    unaligned.0[1..].copy_from_slice(&material(Layout::P64, policy).0);
    assert_eq!(
        Binding::check(Layout::P64, Abi::Windows, policy, &unaligned.0[1..]).unwrap_err(),
        Failure::Alignment
    );
    let mut data = material(Layout::P32, policy);
    data.0[250] ^= 1;
    assert!(matches!(
        Binding::check(Layout::P32, Abi::SystemV, policy, &data.0[..1024]),
        Err(Failure::Claim(claims::Error::Mismatch { .. }))
    ));
}

#[test]
fn different_domains_can_have_identical_data() {
    let tiny = b"FT01\x00\xff\0\0";
    let bigger = b"FT01\x01\xff\0\0\xff\0\0";
    let same = Aligned([0; 1024]);
    let a = Binding::check(Layout::P32, Abi::Windows, tiny, &same.0).unwrap();
    let b = Binding::check(Layout::P32, Abi::Windows, bigger, &same.0).unwrap();
    assert_eq!(a.evidence().data(), b.evidence().data());
    assert_eq!(a.evidence().image(), b.evidence().image());
    assert!(!a.evidence().accepts(1));
    assert!(b.evidence().accepts(1));
    let mut live = a.start();
    assert_eq!(live.switch(b), Err(Failure::DifferentPolicy));
    assert_eq!(live.binding().evidence().policy(), tiny);
}
