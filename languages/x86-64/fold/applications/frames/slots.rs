const SLOT: usize = 240;
const PAD: u8 = 0xcc;

// The largest supported ER01 image fits in 30 quadwords. Unused bytes are
// trap padding outside of the function. The decoded image must end at RET.
const fn chunk(image: &[u8], i: usize) -> i64 {
    assert!(image.len() <= fold::MAX_REGISTER_IMAGE && fold::MAX_REGISTER_IMAGE <= SLOT);
    let mut a = [PAD; 8];
    let mut j = 0;
    while j < 8 {
        let k = i * 8 + j;
        if k < image.len() {
            a[j] = image[k];
        }
        j += 1;
    }
    i64::from_le_bytes(a)
}
macro_rules! slot {
    ($entry:ident,$alias:ident,$abi:literal,$image:ident,$skip:expr; $($n:literal),+) => {
        #[cfg(target_os="linux")]
        core::arch::global_asm!(concat!(".hidden ",stringify!($entry)), concat!(".hidden ",stringify!($alias)));
        core::arch::global_asm!(
            ".text", ".p2align 6", ".fill {skip},1,0xcc",
            concat!(".global ",stringify!($entry)),concat!(".global ",stringify!($alias)),
            concat!(stringify!($entry),":"),concat!(stringify!($alias),":"),
            $(concat!(".quad {",stringify!($n),"}"),)+
            $(const chunk($image,$n)),+,
            skip=const $skip
        );
        const _:()=assert!([$($n),+].len()*8==SLOT);
        unsafe extern $abi {
            fn $entry(p:*const u8,n:u32,seed:u8)->u64;
            static $alias:[u8;SLOT];
        }
    };
}
macro_rules! leaf {
    ($f:ident,$label:ident,$abi:literal,$blob:ident) => {
        leaf!($f,$label,$abi,$blob,0);
    };
    ($f:ident,$label:ident,$abi:literal,$blob:ident,$pad:expr) => {
        slot!(
            $f, $label, $abi, $blob, $pad; 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
            18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29
        );
    };
}
