//! Optional, test-only reference controls for x86-64. Reads no external data.
//! Every executed instruction and immediate is fixed when building this file.
//! No received bytes, mapped buffers, JIT, file input, callbacks or privileges.
#[cfg(not(target_arch = "x86_64"))]
compile_error!("this test requires an x86-64 CPU");

use std::arch::{asm, global_asm};
use std::hint::black_box;

// Separate normal call/return control. The wider test argument exercises upper RDI.
// This local function never dereferences its argument.
global_asm!(
    ".text",
    ".globl control_borrow_11",
    "control_borrow_11:",
    "cmp edi, 11",
    "sbb eax, eax",
    "neg eax",
    "ret",
);
extern "sysv64" {
    fn control_borrow_11(x: u64) -> u64;
}

// Explicit CMP encodings keep the assembler from shortening wide operands.
// XOR / SETcc and SBB / NEG are independent ordinary assembly controls.
// SAFETY: the instructions only operate on the declared registers and flags,
// with no stack, memory, branch or OS operations. EDI is read-only.
// The blocks may change flags. The negative control uses a different SETcc.
macro_rules! body {
    ($word:expr, $before:literal, $op:literal, $n:expr, $after:literal, $x:expr, $old:expr) => {{
        let mut reg: u64 = $old;
        unsafe {
            asm!($before, $op, $after,
                 val=const $n, in("rdi") $x, inout("rax") reg,
                 options(nomem, nostack));
        }
        assert_eq!(reg, u64::from($word), "wrong output on {:#x}", $x);
    }};
}

fn exercise<const K: u32, const NEXT: u32>() -> (usize, usize) {
    // NEXT is ignored at the all-true boundary. Constant branches fold at -O.
    assert_eq!(NEXT, K.wrapping_add(1));
    let mut n = 0;
    let mut returns = 0;
    let mut seed = 0x864c975db34fee37u64;
    let special = [
        0,
        1,
        K.wrapping_sub(1),
        K,
        NEXT,
        0x7fff_ffff,
        0x8000_0000,
        u32::MAX,
    ];
    for i in 0..(4096 + special.len()) {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let input = special.get(i).copied().unwrap_or(seed as u32);
        let x = black_box((seed & !0xffff_ffff) | u64::from(input));
        let yes = input <= K;
        for old in [0, u64::MAX, seed.rotate_left(31)] {
            body!(
                yes,
                "xor eax, eax",
                ".byte 0x81, 0xff\n.long {val}",
                K,
                "setbe al",
                x,
                old
            );
            n += 1;
            if i8::try_from(K as i32).is_ok() {
                body!(
                    yes,
                    "xor eax, eax",
                    ".byte 0x83, 0xff, {val}",
                    { K as u8 },
                    "setbe al",
                    x,
                    old
                );
                n += 1;
            }
            if K != u32::MAX {
                body!(
                    yes,
                    "xor eax, eax",
                    ".byte 0x81, 0xff\n.long {val}",
                    NEXT,
                    "setb al",
                    x,
                    old
                );
                body!(
                    yes,
                    "",
                    ".byte 0x81, 0xff\n.long {val}",
                    NEXT,
                    "sbb eax, eax\nneg eax",
                    x,
                    old
                );
                n += 2;
                if i8::try_from(NEXT as i32).is_ok() {
                    body!(
                        yes,
                        "xor eax, eax",
                        ".byte 0x83, 0xff, {val}",
                        { NEXT as u8 },
                        "setb al",
                        x,
                        old
                    );
                    body!(
                        yes,
                        "",
                        ".byte 0x83, 0xff, {val}",
                        { NEXT as u8 },
                        "sbb eax, eax\nneg eax",
                        x,
                        old
                    );
                    n += 2;
                }
            }
        }
        if K == 10 {
            // SAFETY: this calls the fixed leaf function defined above, using
            // only the SysV integer registers and an ordinary matching RET.
            assert_eq!(unsafe { control_borrow_11(x) }, u64::from(yes));
            returns += 1;
        }
    }
    (n, returns)
}

fn main() {
    let mut checks = 0;
    let mut calls = 0;
    macro_rules! sample {
        ($($k:expr),+) => {$(let (a,b) = exercise::<$k,{($k as u32).wrapping_add(1)}>();
            checks += a; calls += b;)+};
    }
    sample!(
        0,
        1,
        10,
        126,
        127,
        128,
        255,
        256,
        0x7fff_ffff,
        0x8000_0000u32,
        0xff12_c300u32,
        0xffff_ff7eu32,
        0xffff_ff7fu32,
        0xffff_ff80u32,
        0xffff_fffeu32,
        0xffff_ffffu32
    );
    assert_eq!((checks, calls), (68 * 4104 * 3, 4104));

    // Deliberately signed control. The signed result has to disagree with u32.
    let x = black_box(u32::MAX);
    let reg: u64;
    unsafe {
        asm!("xor eax, eax","cmp edi, 10","setle al", in("rdi") u64::from(x),
             out("rax") reg, options(nomem,nostack));
    }
    assert_eq!(reg, 1);
    assert_ne!(reg, u64::from(x <= 10));
    println!("{checks} body cases, {calls} normal calls, signed control disagreed");
}
