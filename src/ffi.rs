//! Narrow FFI helpers: C-string conversion, panic containment, and the
//! thread-local return arena.
//!
//! # Invariants
//!
//! * `args_ptr` is either null with `argc == 0`, or points to `argc` properly
//!   initialized [`AbiValue`]s that live for the duration of the native call.
//! * `ctx` is a non-null pointer to a VM-provided [`VmContext`] valid for the
//!   duration of the callback.
//! * Pointers returned by the VM (`resolve_write_path`, `to_json`) are valid
//!   until the next VM call on the same thread and are copied immediately.
//!
//! The trampoline macros construct [`crate::Args`] and call [`catch_native`];
//! they are the only supported entry points. Other SDK modules that read VM
//! pointers (`args`, `context`, `types`) document their own contracts and are
//! all `unsafe` at the boundary.
#![allow(unsafe_code)]

use std::any::Any;
use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use crate::abi::{AbiValue, DatacodeError, VmContext};

/// Convert a null-terminated C string to `&str`.
///
/// # Safety
///
/// `ptr` must be null or point to a valid, null-terminated byte string that
/// remains valid for `'a`. The returned reference must not outlive the owner of
/// the buffer.
pub(crate) unsafe fn cstr_to_str<'a>(ptr: *const std::ffi::c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: the caller guarantees a valid, NUL-terminated buffer for `'a`.
    let cstr = unsafe { CStr::from_ptr(ptr) };
    cstr.to_str().ok()
}

/// Copy a null-terminated C string into an owned `String`.
///
/// # Safety
///
/// `ptr` must be null or point to a valid, null-terminated UTF-8 string.
pub(crate) unsafe fn cstr_to_string(ptr: *const std::ffi::c_char) -> Option<String> {
    // SAFETY: forwarded from the caller.
    unsafe { cstr_to_str(ptr) }.map(str::to_owned)
}

/// Allocation arena for values returned from a native call.
///
/// The VM copies returned strings/bytes immediately after the trampoline
/// returns. To avoid an unbounded leak while still keeping the pointer valid
/// for that copy, the SDK uses two slots: each native call clears the slot used
/// two calls ago and writes into the other one. The previous call's slot stays
/// intact for the whole next call, which also makes nested native calls safe as
/// long as the nested call happens before the outer value is consumed.
struct Arena {
    strings: [Vec<CString>; 2],
    bytes: [Vec<Vec<u8>>; 2],
    slot: usize,
}

impl Arena {
    const fn new() -> Self {
        Self {
            strings: [Vec::new(), Vec::new()],
            bytes: [Vec::new(), Vec::new()],
            slot: 0,
        }
    }

    fn begin_call(&mut self) {
        let next = 1 - self.slot;
        self.strings[next].clear();
        self.bytes[next].clear();
        self.slot = next;
    }

    fn store_str(&mut self, s: &str) -> Option<*const std::ffi::c_char> {
        let c = CString::new(s).ok()?;
        let ptr = c.as_ptr();
        self.strings[self.slot].push(c);
        Some(ptr)
    }

    fn store_bytes(&mut self, b: &[u8]) -> *const u8 {
        let mut owned = Vec::with_capacity(b.len());
        owned.extend_from_slice(b);
        let ptr = if owned.is_empty() {
            ptr::null()
        } else {
            owned.as_ptr()
        };
        self.bytes[self.slot].push(owned);
        ptr
    }
}

thread_local! {
    static ARENA: RefCell<Arena> = const { RefCell::new(Arena::new()) };
}

/// Start a new native-call generation. Called by every trampoline.
#[doc(hidden)]
pub fn begin_native_call() {
    ARENA.with(|a| a.borrow_mut().begin_call());
}

/// Store a UTF-8 string for return to the VM.
///
/// Returns null when `s` contains an interior NUL. The pointer is valid until
/// the slot is recycled (two native calls later on the same thread).
#[doc(hidden)]
pub fn store_str(s: &str) -> *const std::ffi::c_char {
    ARENA
        .with(|a| a.borrow_mut().store_str(s))
        .unwrap_or(ptr::null())
}

/// Store a byte buffer for return to the VM. The pointer is valid for the same
/// window as [`store_str`].
#[doc(hidden)]
pub fn store_bytes(b: &[u8]) -> *const u8 {
    ARENA.with(|a| a.borrow_mut().store_bytes(b))
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "native module panicked with a non-string payload".to_owned()
    }
}

/// Run a native body, containing panics and starting a new return-buffer
/// generation.
///
/// # Safety
///
/// `ctx` must be null or a valid VM-provided [`VmContext`] for the current
/// callback. The closure must only borrow VM data for the duration of the call.
#[doc(hidden)]
pub unsafe fn catch_native<F>(ctx: *mut VmContext, body: F) -> AbiValue
where
    F: FnOnce() -> AbiValue,
{
    begin_native_call();
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(value) => value,
        Err(payload) => {
            let msg = panic_message(payload.as_ref());
            // SAFETY: the caller guarantees `ctx` is null or valid for this call.
            unsafe { report_error(ctx, DatacodeError::Panic, &msg) };
            AbiValue::Null
        }
    }
}

/// Report an error through a VM context pointer.
///
/// # Safety
///
/// `ctx` must be null or a valid VM-provided [`VmContext`].
pub(crate) unsafe fn report_error(ctx: *mut VmContext, code: DatacodeError, message: &str) {
    if ctx.is_null() {
        return;
    }
    let c = match CString::new(message) {
        Ok(c) => c,
        Err(_) => CString::new("native module error (message contained NUL)")
            .expect("static string is NUL-free"),
    };
    // SAFETY: the caller guarantees `ctx` is valid for this callback.
    let ctx = unsafe { &*ctx };
    (ctx.throw_error)(code, c.as_ptr());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_buffer_strings_are_stable_until_rotation() {
        begin_native_call();
        let a = store_str("alpha");
        assert!(!a.is_null());
        // SAFETY: `a` points into the live arena slot.
        assert_eq!(unsafe { CStr::from_ptr(a) }.to_str().unwrap(), "alpha");

        // Next call moves to the other slot; the previous slot is still alive.
        begin_native_call();
        let b = store_str("beta");
        // SAFETY: both slots are alive for this generation.
        assert_eq!(unsafe { CStr::from_ptr(a) }.to_str().unwrap(), "alpha");
        // SAFETY: `b` points into the live arena slot.
        assert_eq!(unsafe { CStr::from_ptr(b) }.to_str().unwrap(), "beta");
    }

    #[test]
    fn interior_nul_is_rejected() {
        begin_native_call();
        assert!(store_str("a\0b").is_null());
    }

    #[test]
    fn bytes_are_copied_and_empty_is_null() {
        begin_native_call();
        let data = [1u8, 2, 3];
        let p = store_bytes(&data);
        assert!(!p.is_null());
        // SAFETY: `p` points to a copied, live buffer of length 3.
        let slice = unsafe { std::slice::from_raw_parts(p, 3) };
        assert_eq!(slice, &data);
        assert!(store_bytes(&[]).is_null());
    }

    #[test]
    fn panic_payload_message_is_extracted() {
        let p: Box<dyn Any + Send> = Box::new("boom");
        assert_eq!(panic_message(p.as_ref()), "boom");
        let p: Box<dyn Any + Send> = Box::new(String::from("bang"));
        assert_eq!(panic_message(p.as_ref()), "bang");
    }
}
