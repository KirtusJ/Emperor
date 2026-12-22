//! Private pages in this process only. Any protection or coherency error
//! rejects the new version. Never change the process mitigation policy.
use super::{Error, NonNull};
use std::ffi::c_void;
type Ptr = *mut c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualAlloc(address: Ptr, size: usize, kind: u32, protect: u32) -> Ptr;
    fn VirtualProtect(address: Ptr, size: usize, protect: u32, previous: *mut u32) -> i32;
    fn VirtualFree(address: Ptr, size: usize, kind: u32) -> i32;
    fn GetCurrentProcess() -> Ptr;
    fn FlushInstructionCache(process: Ptr, address: *const c_void, size: usize) -> i32;
}

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_RELEASE: u32 = 0x8000;
const RW: u32 = 0x04;
const RX: u32 = 0x20;
pub(super) fn allocate(len: usize) -> Result<NonNull<u8>, Error> {
    // SAFETY: reserve and commit an OS-selected private allocation.
    let p = unsafe { VirtualAlloc(std::ptr::null_mut(), len, MEM_COMMIT | MEM_RESERVE, RW) };
    NonNull::new(p.cast()).ok_or(Error::Allocation)
}
pub(super) unsafe fn seal(p: NonNull<u8>, len: usize) -> Result<(), Error> {
    let mut old = 0;
    let addr = p.as_ptr().cast();
    // SAFETY: caller owns this entire committed region. Failure includes
    // processes whose configured policy forbids dynamic code.
    if unsafe { VirtualProtect(addr, len, RX, &mut old) } == 0 || old != RW {
        return Err(Error::Protection);
    }
    if unsafe { FlushInstructionCache(GetCurrentProcess(), addr, len) } == 0 {
        return Err(Error::Protection);
    }
    Ok(())
}
pub(super) unsafe fn free(p: NonNull<u8>, _: usize) -> bool {
    // SAFETY: exact reservation base. MEM_RELEASE requires a zero length.
    unsafe { VirtualFree(p.as_ptr().cast(), 0, MEM_RELEASE) != 0 }
}

#[cfg(test)]
pub(super) fn is_rx(p: NonNull<u8>, len: usize) -> bool {
    #[repr(C)]
    #[derive(Default)]
    struct Info {
        base: usize,
        allocation: usize,
        initial: u32,
        partition: u16,
        size: usize,
        state: u32,
        protect: u32,
        kind: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualQuery(address: *const u8, info: *mut Info, size: usize) -> usize;
    }
    let mut info = Info::default();
    let n = std::mem::size_of::<Info>();
    let copied = unsafe { VirtualQuery(p.as_ptr(), &mut info, n) };
    copied == n
        && info.base == p.as_ptr() as usize
        && info.allocation == info.base
        && info.size >= len
        && info.state == MEM_COMMIT
        && info.initial == RW
        && info.protect == RX
}
