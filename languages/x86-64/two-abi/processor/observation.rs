//! Fixed local observation, Windows x64. No arguments or input files.
//! Inclusion is at build time. Neither receiver library links any of this.
#[cfg(not(all(target_arch = "x86_64", target_os = "windows")))]
compile_error!("the assembly wrapper uses the Windows x64 calling convention");

use std::arch::global_asm;
use std::mem::{offset_of, size_of};

global_asm!(include_str!("fixed.s"));

#[repr(C)]
#[derive(Default)]
struct Frame {
    // RAX, RCX, RDX, RBX, RBP, RSI, RDI, R8 .. R15. RSP is separate.
    entry: [u64; 15],
    after: [u64; 15],
    expected_position: u64,
    reached_position: u64,
    before_sp: u64,
    after_sp: u64,
    scratch: [u64; 4],
}

const _: () = {
    assert!(offset_of!(Frame, entry) == 0);
    assert!(offset_of!(Frame, after) == 120);
    assert!(offset_of!(Frame, expected_position) == 240);
    assert!(offset_of!(Frame, reached_position) == 248);
    assert!(offset_of!(Frame, before_sp) == 256);
    assert!(offset_of!(Frame, after_sp) == 264);
    assert!(offset_of!(Frame, scratch) == 272);
    assert!(size_of::<Frame>() == 304);
};

const GUARD: u64 = 0xa5a5_a5a5_a5a5_a5a5;
const WORDS: [u32; 13] = [
    0,
    1,
    9,
    10,
    11,
    127,
    128,
    255,
    256,
    0x7fff_ffff,
    0xffff_ff7f,
    0xffff_ff80,
    u32::MAX,
];
const DI: usize = 6;
const CX: usize = 1;

#[derive(Default)]
struct Observed {
    calls: usize,
    wrong: usize,
    alternate_wrong: usize,
    changed_gpr: usize,
    changed_memory: usize,
    position_error: usize,
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Case {
    Ten,
    OtherLimit(u32),
    Extra(usize),
    Writes(bool),
}

fn grid(mut read: impl FnMut(&mut Frame), name: &str, arg: usize, case: Case, wrong: usize) {
    let mut total = Observed::default();
    let limit = match case {
        Case::OtherLimit(n) => n,
        _ => 10,
    };
    for d in WORDS {
        for c in WORDS {
            for hd in [0, 0xa4b1_0001_0000_0000] {
                for hc in [0, 0x8142_0091_0000_0000] {
                    for old in [0, 1, 256, 1 << 32, u64::MAX] {
                        for salt in [0x1010_1111_abcd_fc9au64, 0xfede_21e9_465a_e8a1] {
                            let mut entry = std::array::from_fn(|i| salt.rotate_left(i as u32));
                            entry[0] = old;
                            entry[CX] = hc | u64::from(c);
                            entry[DI] = hd | u64::from(d);
                            let mut f = Frame {
                                entry,
                                ..Frame::default()
                            };
                            read(&mut f);
                            // No address is printed, even if an assertion fails.
                            assert!(f.entry == entry);
                            total.calls += 1;
                            let pos_error = f.expected_position == 0
                                || f.expected_position != f.reached_position
                                || f.before_sp == 0
                                || f.before_sp % 16 != 0
                                || f.before_sp != f.after_sp;
                            total.position_error += usize::from(pos_error);
                            let ref_result = |reg: usize| u64::from(entry[reg] as u32 <= limit);
                            total.wrong += usize::from(f.after[0] != ref_result(arg));
                            let other = if arg == DI { CX } else { DI };
                            total.alternate_wrong += usize::from(f.after[0] != ref_result(other));
                            total.changed_gpr += usize::from(f.after[1..] != entry[1..]);
                            let mut expect = entry;
                            if let Case::Extra(reg) = case {
                                expect[reg] = if reg == DI { u64::from(d) } else { 0 };
                            }
                            assert!(
                                f.after[1..] == expect[1..],
                                "{name} unexpected register effect"
                            );
                            total.changed_memory += usize::from(f.scratch != [GUARD; 4]);
                            let mut area = [GUARD; 4];
                            if case == Case::Writes(true) {
                                area[0] = (GUARD & !255) | 0x43;
                            }
                            assert!(f.scratch == area, "{name} unexpected scratch effect");
                        }
                    }
                }
            }
        }
    }
    let changed = match case {
        Case::Extra(DI) => 3380,
        Case::Extra(_) => 6760,
        _ => 0,
    };
    println!(
        "{name}\t{arg}\t{limit}\t{}\t{}\t{}\t{}\t{}\t{}",
        total.calls,
        total.wrong,
        total.alternate_wrong,
        total.changed_gpr,
        total.changed_memory,
        total.position_error
    );
    assert_eq!(total.calls, 6760);
    assert_eq!(total.wrong, wrong, "{name}");
    if wrong == 0 && limit == 10 {
        assert_eq!(total.alternate_wrong, 2880, "{name}");
    }
    if limit == u32::MAX {
        assert_eq!(total.alternate_wrong, 0);
    }
    assert_eq!(total.changed_gpr, changed, "{name}");
    assert_eq!(
        total.changed_memory,
        if case == Case::Writes(true) { 6760 } else { 0 }
    );
    assert_eq!(total.position_error, 0, "{name}");
}

// Each arm names one compiled caller. The caller preserves the host ABI, saves
// every nonvolatile it touches, and only accesses this Frame and its own stack.
// This is not a way to call an unknown function safely.
macro_rules! check {
    ($id:ident,$arg:expr,$mode:expr,$n:expr) => {{
        extern "win64" {
            #[link_name=concat!("observation_",stringify!($id))]
            fn run(p: *mut Frame);
        }
        grid(
            |p| {
                // SAFETY: p is a uniquely borrowed, initialized Frame for this call.
                // The static caller and named, returning leaf retain no pointers.
                unsafe { run(p) };
            },
            stringify!($id),
            $arg,
            $mode,
            $n,
        )
    }};
}

fn main() {
    use Case::*;
    println!("id\targument_index\tlimit\tcalls\twrong_result\twrong_if_other\tchanged_gpr\tchanged_scratch\tposition_error");
    check!(W01, DI, Ten, 0);
    check!(W02, CX, Ten, 0);
    check!(W03, DI, Ten, 0);
    check!(W04, CX, Ten, 0);
    check!(W05, DI, Ten, 0);
    check!(W06, CX, Ten, 0);
    check!(W07, DI, Ten, 0);
    check!(W08, CX, Ten, 0);
    check!(W09, DI, Ten, 0);
    check!(W10, CX, Ten, 0);
    check!(W11, DI, Ten, 520);
    check!(W12, CX, Ten, 1560);
    check!(W13, DI, Ten, 4056);
    check!(W14, CX, Ten, 1040);
    check!(W15, DI, Ten, 2080);
    check!(W16, CX, Extra(2), 0);
    check!(W18, DI, Extra(DI), 0);
    check!(X01, DI, Ten, 0);
    check!(X02, CX, Ten, 0);
    check!(X03, DI, Ten, 0);
    check!(X04, CX, Ten, 0);
    check!(X05, DI, OtherLimit(127), 2600);
    check!(X05, DI, OtherLimit(0xffff_ff7f), 0);
    check!(X06, DI, OtherLimit(127), 0);
    check!(X07, CX, OtherLimit(u32::MAX), 0);
    check!(X08, CX, Extra(3), 0);
    check!(X09, CX, Writes(true), 0);
    check!(X10, CX, Writes(false), 0);
}
