//! The only unsafe code in Trueline: text goes in and out of WebAssembly memory as a pointer and a length.
#![allow(unsafe_code)]

fn leak(bytes: Vec<u8>) -> (*mut u8, usize) {
    let bytes = Box::leak(bytes.into_boxed_slice());
    (bytes.as_mut_ptr(), bytes.len())
}

/// Room for `len` bytes, to write the input of `call` to.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    leak(vec![0; len]).0
}

/// # Safety
/// `ptr` and `len` belong to an answer of `call` that was not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free(ptr: *mut u8, len: usize) {
    // SAFETY: the caller hands back what `leak` gave out, once.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
}

/// Runs the command at `ptr` and frees it. The answer has its address in the high half and its length in
/// the low half.
///
/// # Safety
/// `ptr` comes from `alloc(len)` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(ptr: *mut u8, len: usize) -> u64 {
    // SAFETY: as in `free`.
    let input = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    let (ptr, len) = leak(crate::run(&input));
    (ptr as u64) << 32 | len as u64
}
