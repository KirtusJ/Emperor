//! Diagnostic only. QEMU 11.1 TCG plugin API 7, x86-64 host, one vCPU.
//! Log instrumented real-mode stores after the first store by the monitor.
//! No guest memory is read or modified. No claim of DMA or helper coverage.

use std::ffi::{c_char, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
mod trace_limit;
type Ptr = *mut c_void;
type Trans = extern "C" fn(Ptr, Ptr);
type Store = extern "C" fn(u32, u32, u64, Ptr);
static LIVE: AtomicBool = AtomicBool::new(false);
static RECORDS: AtomicUsize = AtomicUsize::new(0);

extern "C" {
    fn qemu_plugin_register_vcpu_tb_trans_cb(id: u64, cb: Trans, user: Ptr);
    fn qemu_plugin_tb_n_insns(tb: Ptr) -> usize;
    fn qemu_plugin_tb_get_insn(tb: Ptr, n: usize) -> Ptr;
    fn qemu_plugin_insn_vaddr(insn: Ptr) -> u64;
    fn qemu_plugin_register_vcpu_mem_cb(insn: Ptr, cb: Store, flags: i32, rw: i32, user: Ptr);
    fn qemu_plugin_mem_size_shift(info: u32) -> u32;
    fn qemu_plugin_outs(text: *const c_char);
}

#[no_mangle]
pub static qemu_plugin_version: i32 = 7;

#[no_mangle]
pub extern "C" fn qemu_plugin_install(id: u64, _info: Ptr, _argc: i32, _argv: Ptr) -> i32 {
    unsafe { qemu_plugin_register_vcpu_tb_trans_cb(id, translate, std::ptr::null_mut()) }
    0
}

extern "C" fn translate(tb: Ptr, _: Ptr) {
    // The translation callback's instruction handles live only during this call.
    unsafe {
        for i in 0..qemu_plugin_tb_n_insns(tb) {
            let insn = qemu_plugin_tb_get_insn(tb, i);
            let pc = qemu_plugin_insn_vaddr(insn);
            // Store the instruction address as opaque data, never dereference it.
            qemu_plugin_register_vcpu_mem_cb(insn, observe, 0, 2, pc as usize as Ptr);
        }
    }
}

extern "C" fn observe(_: u32, info: u32, addr: u64, pc: Ptr) {
    let pc = pc as usize;
    if !LIVE.load(Relaxed) {
        if pc != 0x7c0d || addr != 0x7e00 {
            return;
        }
        LIVE.store(true, Relaxed);
    }
    // Limit the amount of diagnostic output even with a runaway guest.
    if !trace_limit::reserve(&RECORDS) {
        return;
    }
    unsafe {
        let shift = qemu_plugin_mem_size_shift(info);
        if let Ok(s) = CString::new(format!("{pc:x} {addr:x} {shift}\n")) {
            qemu_plugin_outs(s.as_ptr());
        }
    }
}
