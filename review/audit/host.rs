//! Runs accepted images on this processor, with protected pages around code, input, output and tables.
//! Everything a caller may rely on is compared: the answer, the registers a function has to keep, the
//! stack of the caller, the vector registers and the direction flag. Linux on x86-64 only.
//! The images are the ones this audit makes itself.
#![allow(dead_code)]
use std::arch::global_asm;
#[repr(C)]
pub struct Ctx {
    pub regs: [u64; 16],
    pub out: [u64; 16],
    pub flags: u64,
    pub rsp: [u64; 2],
    pub shadow: [u64; 4],
    pub shadow_out: [u64; 4],
    pub xmm: [u8; 256],
    pub xmm_out: [u8; 256],
}
// Registers by their numbers: rax rcx rdx rbx (rsp) rbp rsi rdi r8 to r15
global_asm!(
    r#"
.globl audit_call
audit_call:
 push rbx
 push rbp
 push r12
 push r13
 push r14
 push r15
 sub rsp, 56
 mov [rsp+32], rdi
 mov [rsp+40], rsi
 mov rax, rdi
 mov [rax+264], rsp
 .irp i,0,1,2,3
 mov rcx, [rax+280+8*\i]
 mov [rsp+8*\i], rcx
 .endr
 .irp i,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
 movdqu xmm\i, [rax+344+16*\i]
 .endr
 mov rcx, [rax+8]
 mov rdx, [rax+16]
 mov rbx, [rax+24]
 mov rbp, [rax+40]
 mov rsi, [rax+48]
 mov rdi, [rax+56]
 mov r8, [rax+64]
 mov r9, [rax+72]
 mov r10, [rax+80]
 mov r11, [rax+88]
 mov r12, [rax+96]
 mov r13, [rax+104]
 mov r14, [rax+112]
 mov r15, [rax+120]
 mov rax, [rax]
 call qword ptr [rsp+40]
 mov [rsp+48], rax
 mov rax, [rsp+32]
 mov [rax+128+8], rcx
 mov rcx, [rsp+48]
 mov [rax+128], rcx
 mov [rax+128+16], rdx
 mov [rax+128+24], rbx
 mov [rax+128+40], rbp
 mov [rax+128+48], rsi
 mov [rax+128+56], rdi
 mov [rax+128+64], r8
 mov [rax+128+72], r9
 mov [rax+128+80], r10
 mov [rax+128+88], r11
 mov [rax+128+96], r12
 mov [rax+128+104], r13
 mov [rax+128+112], r14
 mov [rax+128+120], r15
 mov [rax+272], rsp
 pushfq
 pop rcx
 mov [rax+256], rcx
 cld
 .irp i,0,1,2,3
 mov rcx, [rsp+8*\i]
 mov [rax+312+8*\i], rcx
 .endr
 .irp i,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
 movdqu [rax+600+16*\i], xmm\i
 .endr
 add rsp, 56
 pop r15
 pop r14
 pop r13
 pop r12
 pop rbp
 pop rbx
 ret
"#
);
extern "sysv64" {
    fn audit_call(c: *mut Ctx, f: *const u8);
}
extern "C" {
    fn mmap(a: *mut u8, n: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut u8;
    fn mprotect(a: *mut u8, n: usize, p: i32) -> i32;
    pub fn alarm(s: u32) -> u32;
}
pub use crate::programs::Rng;
/// n usable bytes with an inaccessible page on both sides
pub struct Page {
    pub at: *mut u8,
    pub n: usize,
}
impl Page {
    pub fn new(n: usize) -> Page {
        unsafe {
            let n = (n + 4095) & !4095;
            let p = mmap(std::ptr::null_mut(), n + 8192, 0, 0x22, -1, 0);
            assert!(p as isize > 0);
            let at = p.add(4096);
            assert_eq!(mprotect(at, n, 3), 0);
            Page { at, n }
        }
    }
    pub fn set(&self, prot: i32) {
        unsafe { assert_eq!(mprotect(self.at, self.n, prot), 0) }
    }
    pub fn put(&self, off: usize, d: &[u8]) -> *mut u8 {
        assert!(off + d.len() <= self.n);
        unsafe {
            std::ptr::copy_nonoverlapping(d.as_ptr(), self.at.add(off), d.len());
            self.at.add(off)
        }
    }
    pub fn tail(&self, d: &[u8]) -> *mut u8 {
        self.put(self.n - d.len(), d)
    }
    pub fn bytes(&self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.at, self.n) }
    }
}
pub struct Cpu {
    code: Page,
    end: bool,
}
impl Cpu {
    pub fn new() -> Cpu {
        let code = Page::new(4096);
        code.set(7);
        Cpu { code, end: true }
    }
    /// Place the image at the end of its page, so running past RET faults. Everything else is a trap.
    pub fn load(&mut self, image: &[u8]) -> *const u8 {
        self.code.bytes().fill(0xcc);
        self.end = !self.end;
        if self.end {
            self.code.tail(image)
        } else {
            self.code.put(0, image)
        }
    }
    /// a = integer arguments in ABI order, already with whatever the caller left in the unused bits
    pub fn call(&self, f: *const u8, win: bool, a: &[u64], r: &mut Rng) -> u64 {
        let mut c: Ctx = unsafe { std::mem::zeroed() };
        for x in c.regs.iter_mut() {
            *x = r.w()
        }
        for x in c.shadow.iter_mut() {
            *x = r.w()
        }
        for x in c.xmm.iter_mut() {
            *x = r.b()
        }
        let order: &[usize] = if win {
            &[1, 2, 8, 9]
        } else {
            &[7, 6, 2, 1, 8, 9]
        };
        for (i, v) in a.iter().enumerate() {
            c.regs[order[i]] = *v
        }
        unsafe { audit_call(&mut c, f) }
        let kept: &[usize] = if win {
            &[3, 5, 6, 7, 12, 13, 14, 15]
        } else {
            &[3, 5, 6, 7, 12, 13, 14, 15]
        };
        for &k in kept {
            assert_eq!(c.regs[k], c.out[k], "register {k} not preserved")
        }
        assert_eq!(c.rsp[0], c.rsp[1], "stack pointer");
        assert_eq!(c.flags & 0x400, 0, "direction flag");
        assert_eq!(c.shadow, c.shadow_out, "caller's stack written");
        assert_eq!(c.xmm, c.xmm_out, "vector registers");
        c.out[0]
    }
}
