//! A second opinion on `check.rs`, by the processor. Linux on x86-64.
//!
//! Every instruction the receiver accepts runs alone, one step at a time, from random registers and with random numbers.
//! The processor says how long it is, what it did to the registers that carry the rules, and which address it asked for.
//! Then it runs again with other values in rsp, r14 and, unless it uses memory, r15. Nothing else may come out differently:
//! no program reads where it is or how many steps are left.
//! Jumps, calls, returns and counts are not here: `test.py` has them.
//!
//! An instruction ends where its page ends, so one that is longer than the receiver thinks runs into protected memory.
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
compile_error!("this test needs Linux on x86-64");

#[allow(dead_code)]
#[path = "check.rs"]
mod check;
use check::{decode, Kind};
use std::ptr::{null_mut, write_bytes};

const PAGE: usize = 4096;
const GIB: u64 = 1 << 30;
/// Where addresses may lie, from the start of the memory.
const BELOW: i64 = 128;
const ABOVE: i64 = 6 * GIB as i64 + 14;
/// The parts of it that are open, and how many bytes they have
const OPEN: [(i64, usize); 5] = [(-(PAGE as i64), 17 * PAGE), (0x1000_0000, 32 * PAGE), (0x7fff_0000, 32 * PAGE), (0xffff_f000, 2 * PAGE), (ABOVE - 14 - PAGE as i64, 2 * PAGE)];

#[repr(C)]
struct Action {
    handler: extern "C" fn(i32, *const u64, *mut u64),
    mask: [u64; 16],
    flags: i32,
    restorer: usize,
}
#[repr(C)]
struct Stack {
    at: *mut u8,
    flags: i32,
    size: usize,
}
extern "C" {
    fn mmap(at: *mut u8, n: usize, protection: i32, flags: i32, file: i32, offset: i64) -> *mut u8;
    fn mprotect(at: *mut u8, n: usize, protection: i32) -> i32;
    fn sigaction(signal: i32, new: *const Action, old: *mut Action) -> i32;
    fn sigaltstack(new: *const Stack, old: *mut Stack) -> i32;
    fn _exit(status: i32) -> !;
}
/// The accepted forms: how many, and all their bytes as one number (FNV-1a). Whoever changes the rules changes this too.
const EXPECTED: (usize, u64) = (48_283, 0x668c_6b01_0e8c_0ff0);

const ILLEGAL: i32 = 4;
const TRAP: i32 = 5;
const BUS: i32 = 7;
const ARITHMETIC: i32 = 8;
const MEMORY: i32 = 11;
// Places in the context the kernel hands over, in steps of 8 bytes: RAX to R15 by their numbers, then RIP and the flags.
const REGISTER: [usize; 16] = [18, 19, 17, 16, 20, 15, 14, 13, 5, 6, 7, 8, 9, 10, 11, 12];
const RIP: usize = 21;
const FLAGS: usize = 22;
const VECTORS: usize = 28; // where the vector registers are, and 160 bytes behind that they begin

#[derive(Clone, Copy)]
struct Form {
    code: [u8; 24],
    size: usize,
    /// Where the number in an address starts and how long it is, and where the number after it starts.
    offset: (usize, usize),
    number: usize,
    /// It computes an address and does not use it.
    lea: bool,
}
/// What a program can see after an instruction
type Seen = ([u64; 17], [u8; 256], [u8; 16]);

struct Test {
    forms: Vec<Form>,
    each: usize,
    done: usize,
    random: u64,
    memory: u64,
    page: *mut u8,
    form: Form,
    before: [u64; 16],
    flags: u64,
    vectors: [u8; 256],
    /// Bytes at the address it uses, if the memory there is open
    spot: *mut u8,
    first: Option<Seen>,
    twice: u64,
    started: bool,
    steps: u64,
    touched: u64,
    divided: u64,
    refused: u64,
}
static mut TEST: *mut Test = null_mut();

fn forms() -> Vec<Form> {
    let mut all = vec![];
    for (prefix, rex, two) in [0u8, 0x66, 0xf3].iter().flat_map(|&p| (0x40..=0x4fu8).flat_map(move |r| [(p, r, false), (p, r, true)])) {
        for (op, m) in (0..=255u8).flat_map(|op| (0..=255u8).map(move |m| (op, m))) {
            let memory = m >> 6 != 3;
            for s in 0..=if memory && m & 7 == 4 { 255u8 } else { 0 } {
                let mut head = vec![];
                if prefix != 0 {
                    head.push(prefix);
                }
                head.push(rex);
                if two {
                    head.push(0x0f);
                }
                head.push(op);
                // These have no second byte, so what follows is a number.
                let bare = prefix == 0 && if two { op & 0xf8 == 0xc8 } else { op == 0x99 || op & 0xf8 == 0xb8 };
                if bare && (m, s) != (0, 0) {
                    continue;
                }
                let mut offset = (0, 0);
                if !bare {
                    head.push(m);
                    if memory {
                        head.push(s);
                        offset = (head.len(), if m >> 6 == 1 { 1 } else { 4 });
                    }
                }
                let number = head.len() + offset.1;
                let mut code = [0; 24];
                code[..head.len()].copy_from_slice(&head);
                if let Some((size, Kind::Plain, None)) = decode(&code) {
                    all.push(Form { code, size, offset, number, lea: !two && op == 0x8d });
                }
            }
        }
    }
    all
}

impl Test {
    fn draw(&mut self) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        self.random.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    /// A number with some preference for limits
    fn value(&mut self) -> u64 {
        let v = self.draw();
        match self.draw() % 6 {
            0 => v % 16,
            1 => !(v % 16),
            2 => 1 << (v % 64),
            3 => 0x1000_0000 + v % 60_000,
            _ => v,
        }
    }
    fn fail(&self, what: &str, c: &[u64], address: u64) -> ! {
        let hex: String = self.form.code[..self.form.size].iter().map(|b| format!("{b:02x} ")).collect();
        println!("{hex}: {what}. The processor is {} bytes behind its start, and the address is {:+} from the start of the memory", c[RIP] as i64 - self.start() as i64, address as i64 - self.memory as i64);
        unsafe { _exit(1) }
    }
    fn start(&self) -> u64 {
        self.page as u64 + (PAGE - self.form.size) as u64
    }
    fn look(&mut self, signal: i32, address: u64, c: &[u64]) {
        for (i, &place) in REGISTER.iter().enumerate() {
            if matches!(i, 4 | 14 | 15) && c[place] != self.before[i] {
                self.fail("it changed rsp, r14 or r15", c, address);
            }
            if matches!(i, 1 | 3) && c[place] >> 32 != 0 {
                self.fail("it left more than 32 bits in rcx or rbx", c, address);
            }
        }
        if (c[FLAGS] ^ self.flags) & !0x1_08d5 != 0 {
            self.fail("it changed more than the results of a comparison", c, address);
        }
        match signal {
            TRAP if c[RIP] != self.start() + self.form.size as u64 => self.fail("it has another length or jumps", c, address),
            TRAP => {}
            MEMORY => {
                let d = address.wrapping_sub(self.memory) as i64;
                if d < -BELOW || d >= ABOVE {
                    self.fail("it left its memory", c, address);
                }
                self.touched += 1;
            }
            ARITHMETIC => self.divided += 1,
            _ => self.fail("the processor does not run it", c, address),
        }
    }
    fn seen(&self, c: &[u64]) -> Seen {
        let mut seen = ([0; 17], [0; 256], [0; 16]);
        for (i, &place) in REGISTER.iter().enumerate().filter(|(i, _)| !matches!(i, 4 | 14 | 15)) {
            seen.0[i] = c[place];
        }
        seen.0[16] = c[FLAGS];
        unsafe {
            seen.1.copy_from_slice(std::slice::from_raw_parts((c[VECTORS] + 160) as *const u8, 256));
            if !self.spot.is_null() {
                seen.2.copy_from_slice(std::slice::from_raw_parts(self.spot, 16));
            }
        }
        seen
    }
    /// The same registers as before, for the first or for the second time
    fn enter(&mut self, c: &mut [u64]) {
        for (i, &place) in REGISTER.iter().enumerate() {
            c[place] = self.before[i];
        }
        c[RIP] = self.start();
        c[FLAGS] = self.flags;
        unsafe {
            std::slice::from_raw_parts_mut((c[VECTORS] + 160) as *mut u8, 256).copy_from_slice(&self.vectors);
            if !self.spot.is_null() {
                write_bytes(self.spot, 0x33, 16);
            }
        }
        self.steps += 1;
    }
    /// After a step. True if the same instruction has to run once more.
    fn again(&mut self, signal: i32, c: &mut [u64]) -> bool {
        let now = self.seen(c);
        if let Some(first) = self.first.take() {
            self.twice += 1;
            if signal != TRAP || now != first {
                self.fail("it shows the program something of rsp, r14 or r15", c, 0);
            }
            return false;
        }
        if signal != TRAP {
            return false;
        }
        self.first = Some(now);
        self.before[4] -= 4096 * (1 + self.draw() % 3);
        self.before[14] = !self.before[14] ^ self.draw() >> 40;
        if self.form.offset.1 == 0 || self.form.lea {
            self.before[15] ^= 0x3_5a50_0010 ^ self.draw() >> 40 << 4;
        }
        self.enter(c);
        true
    }
    fn next(&mut self, c: &mut [u64]) {
        let near; // the first time with memory that is open
        loop {
            if self.done == self.forms.len() * self.each {
                self.end();
            }
            self.form = self.forms[self.done / self.each];
            let easy = self.done % self.each == 0;
            self.done += 1;
            let f = self.form;
            let d = [self.draw() as u32, 0, 0x7fff_ffff, 0x1000_0000, 0x80, self.draw() as u32 >> 1, !0][self.draw() as usize % 7];
            let d = if easy { 16 } else { d };
            self.form.code[f.offset.0..f.offset.0 + f.offset.1].copy_from_slice(&d.to_le_bytes()[..f.offset.1]);
            for i in f.number..f.size {
                self.form.code[i] = self.draw() as u8;
            }
            // An address with a number below zero is not accepted, for example.
            if matches!(decode(&self.form.code), Some((n, Kind::Plain, None)) if n == f.size) {
                near = easy;
                break;
            }
            self.refused += 1;
        }
        let code = self.form;
        unsafe {
            assert_eq!(mprotect(self.page, PAGE, 3), 0);
            std::slice::from_raw_parts_mut(self.start() as *mut u8, code.size).copy_from_slice(&code.code[..code.size]);
            assert_eq!(mprotect(self.page, PAGE, 5), 0);
        }
        for i in 0..16 {
            self.before[i] = match i {
                1 | 3 if near => 0x1000_0000 + self.draw() % 60_000,
                1 | 3 => self.value() & 0xffff_ffff,
                4 => c[REGISTER[4]],
                15 => self.memory,
                _ => self.value(),
            };
        }
        for i in 0..256 {
            self.vectors[i] = self.draw() as u8;
        }
        self.flags = 0x302 | self.draw() & 0x8d5; // 0x100: stop after one instruction
        self.spot = null_mut();
        let (at, n) = code.offset;
        if n != 0 && !code.lea {
            let d = if n == 1 { code.code[at] as i8 as i64 } else { i32::from_le_bytes(code.code[at..at + 4].try_into().unwrap()) as i64 };
            let index = match code.code[at - 1] {
                0x0f => self.before[1],
                0x1f => self.before[3],
                _ => 0,
            };
            let place = index as i64 + d;
            if OPEN.iter().any(|&(from, n)| from.max(-BELOW) <= place && place + 16 <= (from + n as i64).min(ABOVE)) {
                self.spot = (self.memory as i64 + place) as *mut u8;
            }
        }
        self.enter(c);
    }
    fn end(&self) -> ! {
        let page = |from: u64, n: usize| unsafe { std::slice::from_raw_parts(from as *const u8, n) };
        let kept = page(self.memory - PAGE as u64, PAGE - BELOW as usize).iter().chain(page(self.memory + ABOVE as u64, PAGE - 14)).all(|b| *b == 0x5a);
        println!("{} forms, {} steps on this processor. {} stopped at protected memory inside their range, {} at a division", self.forms.len(), self.steps, self.touched, self.divided);
        println!("{} of them once more with other values in the registers it may not read", self.twice);
        println!("{}", if kept { "nothing outside the range has changed" } else { "SOMETHING OUTSIDE THE RANGE HAS CHANGED" });
        unsafe { _exit(if kept && self.forms.len() > 40_000 && self.touched > 100 && self.refused > 100 && self.twice > 40_000 { 0 } else { 1 }) }
    }
}

extern "C" fn signal(number: i32, info: *const u64, context: *mut u64) {
    unsafe {
        let t = &mut *TEST;
        let c = std::slice::from_raw_parts_mut(context, 29);
        if t.started {
            t.look(number, *info.add(2), c);
            if t.again(number, c) {
                return;
            }
        }
        t.started = true;
        t.next(c);
    }
}

fn main() {
    let forms = forms();
    let bytes = forms.iter().flat_map(|f| [f.size as u8].into_iter().chain(f.code[..f.size].iter().copied()));
    let found = (forms.len(), bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)));
    if found != EXPECTED && std::env::args().nth(2).as_deref() != Some("any") {
        println!("the accepted forms are others: {} with the number {:#x}", found.0, found.1);
        std::process::exit(1);
    }
    let each = std::env::args().nth(1).map_or(4, |a| a.parse().expect("usage: processor [TIMES [any]], at least 2 times. any: other forms than the known ones too"));
    unsafe {
        let space = mmap(null_mut(), 8 * GIB as usize, 0, 0x4022, -1, 0);
        assert!(space as isize > 0, "8 GiB of address space, which stay empty");
        let memory = space.add(GIB as usize);
        for (from, n) in OPEN {
            assert_eq!(mprotect(memory.offset(from as isize), n, 3), 0);
        }
        write_bytes(memory.sub(PAGE), 0x5a, PAGE - BELOW as usize);
        write_bytes(memory.offset(ABOVE as isize), 0x5a, PAGE - 14);
        let page = mmap(null_mut(), 2 * PAGE, 0, 0x22, -1, 0);
        let form = Form { code: [0; 24], size: 1, offset: (0, 0), number: 0, lea: false };
        TEST = Box::leak(Box::new(Test { forms, each, done: 0, random: 88_172_645_463_325_252, memory: memory as u64, page, form, before: [0; 16], flags: 0, vectors: [0; 256], spot: null_mut(), first: None, twice: 0, started: false, steps: 0, touched: 0, divided: 0, refused: 0 }));
        let own = Stack { at: Box::leak(vec![0u8; 1 << 18].into_boxed_slice()).as_mut_ptr(), flags: 0, size: 1 << 18 };
        assert_eq!(sigaltstack(&own, null_mut()), 0);
        let action = Action { handler: signal, mask: [0; 16], flags: 0x0800_0004, restorer: 0 }; // with information, on its own stack
        for s in [ILLEGAL, TRAP, BUS, ARITHMETIC, MEMORY] {
            assert_eq!(sigaction(s, &action, null_mut()), 0);
        }
        std::arch::asm!("int3");
    }
    unreachable!("the last step ends the process");
}
