//! Linux x86-64 only. No fallback to a writable executable mapping.
use super::{Error, NonNull};
use std::ffi::c_void;

unsafe extern "C" {
    fn mmap(
        address: *mut c_void,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(address: *mut c_void, length: usize) -> i32;
    fn mprotect(address: *mut c_void, length: usize, prot: i32) -> i32;
    fn personality(persona: usize) -> i32;
}
const PRIVATE_ANONYMOUS: i32 = 2 | 0x20;
const READ: i32 = 1;
const WRITE: i32 = 2;
const EXEC: i32 = 4;
const READ_IMPLIES_EXEC: i32 = 0x0400000;
pub(super) fn allocate(len: usize) -> Result<NonNull<u8>, Error> {
    // SAFETY: query only, never change the caller's execution domain.
    let flags = unsafe { personality(0xffff_ffff) };
    if flags < 0 || flags & READ_IMPLIES_EXEC != 0 {
        return Err(Error::Protection);
    }
    // SAFETY: no address request, no file descriptor or shared alias.
    let p = unsafe {
        mmap(
            std::ptr::null_mut(),
            len,
            READ | WRITE,
            PRIVATE_ANONYMOUS,
            -1,
            0,
        )
    };
    if p as usize == usize::MAX {
        return Err(Error::Allocation);
    }
    if let Some(base) = NonNull::new(p.cast()) {
        Ok(base)
    } else {
        // Address zero can be a successful mapping but is not usable here.
        unsafe { munmap(p, len) };
        Err(Error::Allocation)
    }
}
pub(super) unsafe fn seal(p: NonNull<u8>, len: usize) -> Result<(), Error> {
    // SAFETY: private page-aligned region. x86-64 has coherent instruction
    // and data caches. The mapping is never modified after this transition.
    if unsafe { mprotect(p.as_ptr().cast(), len, READ | EXEC) } != 0 {
        return Err(Error::Protection);
    }
    Ok(())
}
pub(super) unsafe fn free(p: NonNull<u8>, len: usize) -> bool {
    // SAFETY: caller supplies the original base and length.
    unsafe { munmap(p.as_ptr().cast(), len) == 0 }
}

#[cfg(test)]
pub(super) fn is_rx(p: NonNull<u8>, len: usize) -> bool {
    let base = p.as_ptr() as usize;
    std::fs::read_to_string("/proc/self/maps")
        .unwrap()
        .lines()
        .any(|line| {
            let mut fields = line.split_whitespace();
            let Some((start, end)) = fields.next().and_then(|r| r.split_once('-')) else {
                return false;
            };
            usize::from_str_radix(start, 16).is_ok_and(|x| x <= base)
                && usize::from_str_radix(end, 16).is_ok_and(|x| x >= base + len)
                && fields.next() == Some("r-xp")
        })
}
