//! Optional read-only diagnostic for the fixed, offline PBOS test only.
//! QEMU 11.1 TCG plugin API 7, GLib, x86-64 host, one vCPU. Do not load
//! plugins from untrusted sources. No guest register or memory writes.
#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering::Relaxed};

type Ptr = *mut c_void;
type Event = extern "C" fn(u32, Ptr);
const READ_REGS: i32 = 1;
const CEILING: usize = 2048;
const SAMPLE: usize = 16;

#[repr(C)]
struct Array {
    data: *mut u8,
    len: u32,
}

#[repr(C)]
struct Descriptor {
    handle: Ptr,
    name: *const c_char,
    feature: *const c_char,
    readonly: u8,
}

extern "C" {
    fn qemu_plugin_register_vcpu_init_cb(id: u64, cb: Event, data: Ptr);
    fn qemu_plugin_register_vcpu_tb_trans_cb(id: u64, cb: extern "C" fn(Ptr, Ptr), data: Ptr);
    fn qemu_plugin_tb_n_insns(tb: Ptr) -> usize;
    fn qemu_plugin_tb_get_insn(tb: Ptr, i: usize) -> Ptr;
    fn qemu_plugin_insn_vaddr(insn: Ptr) -> u64;
    fn qemu_plugin_register_vcpu_insn_exec_cb(insn: Ptr, cb: Event, flags: i32, data: Ptr);
    fn qemu_plugin_get_registers() -> *mut Array;
    fn qemu_plugin_read_register(reg: Ptr, buf: *mut Array) -> bool;
    fn qemu_plugin_read_memory_vaddr(addr: u64, buf: *mut Array, size: usize) -> bool;
    fn qemu_plugin_outs(text: *const c_char);
    fn g_array_get_element_size(a: *mut Array) -> u32;
    fn g_array_free(a: *mut Array, free_data: i32) -> Ptr;
    fn g_byte_array_new() -> *mut Array;
    fn g_byte_array_free(a: *mut Array, free_data: i32) -> Ptr;
}

static RSP: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static CS: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static SS: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static DS: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static ARMED: AtomicBool = AtomicBool::new(false);
static NEXT: AtomicBool = AtomicBool::new(false);
static LEFT: AtomicUsize = AtomicUsize::new(0);
static LINES: AtomicUsize = AtomicUsize::new(0);

fn record(line: String) {
    if LINES.fetch_add(1, Relaxed) >= CEILING {
        return;
    }
    if let Ok(c) = CString::new(line + "\n") {
        // SAFETY: QEMU consumes a NUL-terminated string within this call.
        unsafe { qemu_plugin_outs(c.as_ptr()) };
    }
}

#[no_mangle]
pub static qemu_plugin_version: i32 = 7;

#[no_mangle]
pub extern "C" fn qemu_plugin_install(id: u64, _: Ptr, _: i32, _: Ptr) -> i32 {
    // SAFETY: callbacks have the API 7 signatures and static lifetime.
    unsafe {
        qemu_plugin_register_vcpu_init_cb(id, init, null_mut());
        qemu_plugin_register_vcpu_tb_trans_cb(id, translate, null_mut());
    }
    0
}

extern "C" fn init(cpu: u32, _: Ptr) {
    if cpu != 0 {
        record("unexpected CPU".into());
        return;
    }
    // SAFETY: the API hands the init callback a temporary descriptor array.
    // Validate the ABI stride and bound before reading its elements. Only
    // QEMU's opaque register handles survive the lifetime of the array.
    unsafe {
        let a = qemu_plugin_get_registers();
        if a.is_null() {
            record("no registers".into());
            return;
        }
        if g_array_get_element_size(a) as usize == std::mem::size_of::<Descriptor>()
            && (*a).len <= 4096
            && !(*a).data.is_null()
        {
            for i in 0..(*a).len as usize {
                let d = &*(*a).data.cast::<Descriptor>().add(i);
                if d.name.is_null() {
                    continue;
                }
                let target = match CStr::from_ptr(d.name).to_bytes() {
                    b"rsp" | b"esp" => &RSP,
                    b"cs" => &CS,
                    b"ss" => &SS,
                    b"ds" => &DS,
                    _ => continue,
                };
                target.store(d.handle, Relaxed);
            }
        }
        g_array_free(a, 1);
    }
    if [&RSP, &CS, &SS, &DS]
        .iter()
        .any(|p| p.load(Relaxed).is_null())
    {
        record("register access unavailable".into());
    }
}

extern "C" fn translate(tb: Ptr, _: Ptr) {
    // SAFETY: translation-block and instruction handles are used only inside
    // this callback. User data encodes a numeric PC, never a dereferenced pointer.
    unsafe {
        for i in 0..qemu_plugin_tb_n_insns(tb) {
            let insn = qemu_plugin_tb_get_insn(tb, i);
            let pc = qemu_plugin_insn_vaddr(insn) as usize;
            if i == 0 || matches!(pc, 0x7c0a | 0x7c1d | 0x7c1f | 0x7cb3 | 0x7cb5) {
                qemu_plugin_register_vcpu_insn_exec_cb(insn, before, READ_REGS, pc as Ptr);
            }
        }
    }
}

// Copy the low 16 bits of a register, or the three return-frame words.
// The only inspected memory window is the monitor's reserved stack.
fn words(register: Option<&AtomicPtr<c_void>>, address: u64) -> Option<[u16; 3]> {
    // SAFETY: called on CPU 0 in a register-readable execution callback.
    // GLib owns the temporary data until we free it below. Never borrow the
    // bytes across an API call, and never read past the reported length.
    unsafe {
        let buf = g_byte_array_new();
        if buf.is_null() {
            return None;
        }
        let (read, n) = if let Some(handle) = register {
            let p = handle.load(Relaxed);
            (!p.is_null() && qemu_plugin_read_register(p, buf), 1usize)
        } else {
            (
                (0x7bf0..=0x7bfa).contains(&address)
                    && qemu_plugin_read_memory_vaddr(address, buf, 6),
                3usize,
            )
        };
        let mut dst = [0; 3];
        let ok = read && !(*buf).data.is_null() && (*buf).len as usize >= 2 * n;
        if ok {
            let data = std::slice::from_raw_parts((*buf).data, 2 * n);
            for (slot, pair) in dst.iter_mut().zip(data.chunks_exact(2)) {
                *slot = u16::from_le_bytes([pair[0], pair[1]]);
            }
        }
        g_byte_array_free(buf, 1);
        ok.then_some(dst)
    }
}

fn sample(kind: char, pc: usize) -> Option<()> {
    let read = |reg| words(Some(reg), 0).map(|x| x[0]);
    let (ss, sp, cs, ds) = (read(&SS)?, read(&RSP)?, read(&CS)?, read(&DS)?);
    let mut line = format!("{kind} {pc:x} {ss:x} {sp:x} {cs:x} {ds:x}");
    if kind == 'V' {
        let [ip, code, flags] = words(None, 16 * u64::from(ss) + u64::from(sp))?;
        line.push_str(&format!(" {ip:x} {code:x} {flags:x}"));
    }
    record(line);
    Some(())
}

extern "C" fn before(cpu: u32, data: Ptr) {
    if cpu != 0 || LINES.load(Relaxed) >= CEILING {
        return;
    }
    let pc = data as usize;
    let kind = if !ARMED.load(Relaxed) {
        if pc != 0x7c0a {
            return;
        }
        ARMED.store(true, Relaxed);
        'A'
    } else if NEXT.swap(false, Relaxed) {
        'V'
    } else if matches!(pc, 0x7c1d | 0x7cb3) {
        NEXT.store(true, Relaxed);
        LEFT.store(SAMPLE, Relaxed);
        'I'
    } else if matches!(pc, 0x7c1f | 0x7cb5) {
        LEFT.store(0, Relaxed);
        'R'
    } else if LEFT.load(Relaxed) > 0 {
        LEFT.fetch_sub(1, Relaxed);
        'B'
    } else {
        return;
    };
    if sample(kind, pc).is_none() {
        record(format!("unavailable {kind} {pc:x}"));
    }
}
