// End labels contain no bytes. Keep the callable entry and the readable
// object distinct in the symbol table even though they share an address.
#[cfg(target_os = "linux")]
macro_rules! leaf_elf {
    ($entry:ident, $alias:ident) => {
        concat!(
            concat!(".hidden ", stringify!($entry), "\n"),
            concat!(".hidden ", stringify!($alias), "\n"),
            concat!(".hidden ", stringify!($alias), "_END\n"),
            concat!(".type ", stringify!($entry), ",@function\n"),
            concat!(".type ", stringify!($alias), ",@object\n"),
            concat!(
                ".size ",
                stringify!($entry),
                ",.-",
                stringify!($entry),
                "\n"
            ),
            concat!(".size ", stringify!($alias), ",.-", stringify!($alias)),
        )
    };
}

#[cfg(not(target_os = "linux"))]
macro_rules! leaf_elf {
    ($entry:ident, $alias:ident) => {
        ""
    };
}

macro_rules! leaf_end {
    ($entry:ident, $alias:ident) => {
        concat!(
            concat!(".global ", stringify!($alias), "_END\n"),
            concat!(stringify!($alias), "_END:\n"),
            leaf_elf!($entry, $alias),
        )
    };
}

macro_rules! linked_alias {
    ($entry:expr, $alias:ident) => {{
        unsafe extern "C" {
            #[link_name = concat!(stringify!($alias), "_END")]
            static END: [u8; 0];
        }
        fn matches<const N: usize>(
            entry: *const (),
            alias: *const [u8; N],
            end: *const [u8; 0],
        ) -> bool {
            let base = alias.cast::<u8>();
            entry.cast::<u8>() == base && base.wrapping_add(N) == end.cast::<u8>()
        }
        if matches(
            $entry,
            core::ptr::addr_of!($alias),
            core::ptr::addr_of!(END),
        ) {
            // SAFETY: both labels delimit this exact fixed array. The
            // toolchain and host must preserve readable, immutable text.
            Some(unsafe { &$alias })
        } else {
            None
        }
    }};
}
