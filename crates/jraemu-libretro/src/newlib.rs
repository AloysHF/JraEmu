//! Nintendo Switch 1 (libnx) C-runtime compatibility shims.
//!
//! The libnx build links Rust's std against newlib; a handful of glibc
//! symbols that std expects are supplied here. This module is compiled only
//! for the `libnx` feature on `aarch64-unknown-linux-gnu`.

#[no_mangle]
pub extern "C" fn __errno_location() -> *mut i32 {
    static mut ERRNO: i32 = 0;
    // SAFETY: single-threaded core; libretro calls are serialized.
    unsafe { std::ptr::addr_of_mut!(ERRNO) }
}
