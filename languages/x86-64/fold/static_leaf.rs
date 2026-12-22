// Fixed, reviewed x86-64 byte folds only. Included by the standalone drivers.
include!("leaf_symbols.rs");

// Emit full little-endian words and an exact 4/2/1-byte remainder. No padding
// or alignment bytes belong to either the checked slice or the function.
const fn leaf_word(source: &[u8], at: usize) -> i64 {
    let mut word = [0; 8];
    let mut j = 0;
    while j < 8 && at + j < source.len() {
        word[j] = source[at + j];
        j += 1;
    }
    i64::from_le_bytes(word)
}

macro_rules! static_leaf {
    ($name:ident, $entry:ident, $alias:ident, $abi:literal, $path:literal, $len:literal, $seeds:ident) => {
        static_leaf!(@emit $name, $entry, $alias, $abi, $path, $len, $seeds;
            0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29);
    };
    (@emit $name:ident, $entry:ident, $alias:ident, $abi:literal, $path:literal, $len:literal, $seeds:ident; $($i:literal),+) => {
        pub(super) mod $name {
            const SOURCE: &[u8; $len] = include_bytes!($path);
            const _: () = assert!($len > 0 && $len <= 8 * [$($i),+].len());

            core::arch::global_asm!(
                ".text",
                concat!(".global ", stringify!($entry)),
                concat!(".global ", stringify!($alias)),
                concat!(stringify!($entry), ":"),
                concat!(stringify!($alias), ":"),
                $(concat!(".if {words} > ", stringify!($i), "\n.quad {", stringify!($i), "}\n.endif"),)+
                ".if {len} & 4", ".long {last4}", ".endif",
                ".if {len} & 2", ".short {last2}", ".endif",
                ".if {len} & 1", ".byte {last1}", ".endif",
                leaf_end!($entry, $alias),
                $(const super::leaf_word(SOURCE, 8 * $i),)+
                words = const $len / 8,
                len = const $len,
                last4 = const super::leaf_word(SOURCE, $len & !7) as u32,
                last2 = const super::leaf_word(SOURCE, $len & !3) as u16,
                last1 = const super::leaf_word(SOURCE, $len & !1) as u8,
            );

            unsafe extern $abi {
                fn $entry(p: *const u8, n: u32, seed: u8) -> u64;
                static $alias: [u8; $len];
            }

            fn inspect(entry: *const (), expected: &[u8]) -> Option<&'static [u8]> {
                let text = linked_alias!(entry, $alias)?;
                (text.as_slice() == expected).then_some(text)
            }

            pub(crate) fn image() -> Option<&'static [u8]> {
                static CHECK: std::sync::OnceLock<Option<&'static [u8]>> = std::sync::OnceLock::new();
                *CHECK.get_or_init(|| inspect($entry as *const (), SOURCE))
            }

            pub(crate) fn call(input: &[u8], seed: u8) -> Option<u64> {
                let n = u32::try_from(input.len()).ok()?;
                if !super::$seeds.contains(&seed) {
                    return None;
                }
                image()?;
                // SAFETY: this exact reviewed leaf uses the declared ABI,
                // preserves callee-saved registers, reads only the live slice
                // and return address, writes nothing and retains no pointers.
                // All its input loads are skipped for n = 0.
                Some(unsafe { $entry(input.as_ptr(), n, seed) })
            }

            #[test]
            fn linked_extent_and_identity() {
                let linked = image().unwrap();
                let entry = $entry as *const ();
                assert_eq!(linked.as_ptr(), entry.cast());
                assert_eq!(linked, SOURCE);
                let mut copy = linked.to_vec();
                assert!(inspect(copy.as_ptr().cast(), &copy).is_none());
                assert!(inspect(entry, &copy[..copy.len() - 1]).is_none());
                copy[0] ^= 1;
                assert!(inspect(entry, &copy).is_none());
                if let Some(bad) = (0..=u8::MAX).find(|s| !super::$seeds.contains(s)) {
                    assert!(call(b"", bad).is_none());
                }
            }
        }
    };
}
