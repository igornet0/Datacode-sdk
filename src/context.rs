//! Ergonomic wrapper over [`VmContext`] for registering native functions and
//! using host services.
//!
//! # Safety model
//!
//! A [`VmContext`] pointer is supplied by the VM for the duration of a
//! callback. Safe Rust cannot prove that an arbitrary pointer is valid, so the
//! only constructor is [`ModuleContext::from_raw`], which is `unsafe` and must
//! be called from a `register` callback (or an equivalent host callback) with
//! the pointer the VM passed in. The resulting wrapper is `!Send`/`!Sync` and
//! borrows the context for at most the callback.
#![allow(unsafe_code)]

use std::ffi::CString;
use std::marker::PhantomData;

use crate::abi::{AbiValue, DatacodeError, NativeAbiFn, VmContext};
use crate::error::{Error, Result};
use crate::ffi::cstr_to_string;

/// Context wrapper that exposes safe registration and host-service helpers.
///
/// The wrapper deliberately does not implement `Send`/`Sync`: VM callbacks are
/// thread-local and a context must not escape the callback that received it.
pub struct ModuleContext<'a> {
    /// The exact pointer the VM supplied. It is passed back to
    /// `register_native` unchanged; the VM may store state beyond the
    /// `VmContext` prefix in the same allocation.
    raw: *mut VmContext,
    _borrow: PhantomData<&'a VmContext>,
    _not_send: PhantomData<*mut ()>,
}

impl<'a> ModuleContext<'a> {
    /// Wrap a raw VM context pointer.
    ///
    /// # Safety
    ///
    /// `ctx` must be null or a pointer supplied by the VM to the current
    /// `register`/native callback. It must remain valid for `'a`, and `'a` must
    /// not outlive that callback. The pointer must point to a fully initialized
    /// [`VmContext`] (the VM always provides one).
    ///
    /// Returns `None` for a null pointer.
    #[must_use]
    pub unsafe fn from_raw(ctx: *mut VmContext) -> Option<ModuleContext<'a>> {
        if ctx.is_null() {
            return None;
        }
        // No dereference here: the pointer is only asserted to be valid for
        // `'a`, and it is handed back to the VM unchanged.
        Some(Self {
            raw: ctx,
            _borrow: PhantomData,
            _not_send: PhantomData,
        })
    }

    /// Borrow the underlying VM context.
    ///
    /// The reference is valid for the callback that supplied the context.
    #[must_use]
    pub fn context(&self) -> &'a VmContext {
        // SAFETY: `from_raw` requires the pointer to be valid for `'a`.
        unsafe { &*self.raw }
    }

    /// Register a native function.
    ///
    /// The export name is copied into a leaked C string so it remains valid for
    /// the lifetime of the loaded module (the ABI permits loaders to retain
    /// names). This is a one-time allocation per export.
    ///
    /// # Errors
    ///
    /// [`Error::InteriorNul`] when `name` contains a NUL byte.
    pub fn try_register_fn(&self, name: &str, trampoline: NativeAbiFn) -> Result<()> {
        let cname = CString::new(name).map_err(|_| Error::InteriorNul {
            what: "native export name",
        })?;
        let ptr = cname.into_raw().cast_const();
        // SAFETY: `self.raw` is the exact pointer supplied by the VM and is
        // valid for the callback (constructor contract). The VM may store
        // registration state beyond the `VmContext` prefix.
        let register = self.context().register_native;
        register(self.raw, ptr, trampoline);
        Ok(())
    }

    /// Register a native function, ignoring invalid names.
    ///
    /// Prefer [`ModuleContext::try_register_fn`] when you want diagnostics. This
    /// method is kept for compatibility with the original SDK API and for the
    /// `dc_fn!` macro, whose names are compile-time literals.
    pub fn register_fn(&self, name: &str, trampoline: NativeAbiFn) {
        let _ = self.try_register_fn(name, trampoline);
    }

    /// Ask the VM whether a permission key (for example `"net.browser"`) is
    /// allowed.
    ///
    /// Returns `false` when no VM is attached or the key is not representable.
    #[must_use]
    pub fn check_permission(&self, permission: &str) -> bool {
        check_permission(self.context(), permission)
    }

    /// Resolve a user-supplied write path through the host sandbox.
    ///
    /// Returns `None` when writing is denied or the path is invalid.
    #[must_use]
    pub fn resolve_write_path(&self, path: &str) -> Option<String> {
        let cpath = CString::new(path).ok()?;
        let resolve = self.context().resolve_write_path;
        let ptr = resolve(cpath.as_ptr());
        // SAFETY: the VM guarantees the returned pointer is NUL-terminated and
        // valid until the next VM call; we copy it immediately.
        unsafe { cstr_to_string(ptr) }
    }

    /// Serialize an ABI value (including VM object handles) to JSON.
    ///
    /// Returns `None` when the value is not serializable.
    #[must_use]
    pub fn to_json(&self, value: &AbiValue) -> Option<String> {
        to_json(self.context(), value)
    }

    /// Report an error through this context.
    pub fn throw_error(&self, code: DatacodeError, message: &str) {
        let c = match CString::new(message) {
            Ok(c) => c,
            Err(_) => CString::new("datacode_sdk: message contained an interior NUL")
                .expect("static message is NUL-free"),
        };
        let throw = self.context().throw_error;
        throw(code, c.as_ptr());
    }
}

/// Ask the VM for a permission key.
///
/// Returns `false` when the key contains an interior NUL or the policy denies
/// it.
#[must_use]
pub fn check_permission(ctx: &VmContext, permission: &str) -> bool {
    let Ok(cname) = CString::new(permission) else {
        return false;
    };
    (ctx.check_permission)(cname.as_ptr())
}

/// Serialize an ABI value to JSON using the VM's converter.
///
/// The result is copied immediately; the VM-owned buffer is not retained.
#[must_use]
pub fn to_json(ctx: &VmContext, value: &AbiValue) -> Option<String> {
    let ptr = (ctx.to_json)(value as *const AbiValue);
    // SAFETY: see `ModuleContext::resolve_write_path`.
    unsafe { cstr_to_string(ptr) }
}

/// Copy a string-like ABI value (`Str` or `Json`) into an owned `String`.
///
/// # Safety
///
/// The pointer inside `value` must be null or valid for the duration of the
/// call, as guaranteed by [`crate::Args`] or by the VM.
#[must_use]
pub unsafe fn value_to_string(value: &AbiValue) -> Option<String> {
    match value {
        AbiValue::Str(p) | AbiValue::Json(p) => {
            // SAFETY: forwarded from the caller.
            unsafe { cstr_to_string(*p) }
        }
        _ => None,
    }
}

/// Deprecated alias for [`value_to_string`].
///
/// # Safety
///
/// See [`value_to_string`].
#[deprecated(
    since = "1.2.0",
    note = "use `value_to_string` or `Args::string` instead"
)]
#[must_use]
pub unsafe fn abi_str(value: &AbiValue) -> Option<String> {
    // SAFETY: forwarded from the caller.
    unsafe { value_to_string(value) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::{c_char, CStr};

    thread_local! {
        static REGISTERED: RefCell<Option<String>> = const { RefCell::new(None) };
        static THROWN: RefCell<Option<(DatacodeError, String)>> = const { RefCell::new(None) };
    }

    extern "C" fn noop_native(
        _ctx: *mut VmContext,
        _args: *const AbiValue,
        _argc: usize,
    ) -> AbiValue {
        AbiValue::Null
    }

    extern "C" fn record_register(_ctx: *mut VmContext, name: *const c_char, _func: NativeAbiFn) {
        // SAFETY: the test passes a leaked, NUL-terminated C string.
        let name = unsafe { CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned();
        REGISTERED.with(|r| *r.borrow_mut() = Some(name));
    }

    extern "C" fn record_throw(code: DatacodeError, msg: *const c_char) {
        // SAFETY: the SDK passes a live C string.
        let msg = unsafe { CStr::from_ptr(msg) }
            .to_string_lossy()
            .into_owned();
        THROWN.with(|t| *t.borrow_mut() = Some((code, msg)));
    }

    extern "C" fn allow(_key: *const c_char) -> bool {
        true
    }
    extern "C" fn deny(_key: *const c_char) -> bool {
        false
    }
    extern "C" fn fake_alloc(_size: usize) -> *mut u8 {
        std::ptr::null_mut()
    }
    extern "C" fn identity_path(path: *const c_char) -> *const c_char {
        path
    }
    extern "C" fn null_json(_value: *const AbiValue) -> *const c_char {
        std::ptr::null()
    }

    fn fake_ctx(permission: extern "C" fn(*const c_char) -> bool) -> VmContext {
        VmContext {
            alloc: fake_alloc,
            throw_error: record_throw,
            register_native: record_register,
            check_permission: permission,
            resolve_write_path: identity_path,
            to_json: null_json,
        }
    }

    #[test]
    fn registration_forwards_name_and_trampoline() {
        let ctx = fake_ctx(allow);
        // SAFETY: `ctx` is a live, fully initialized local.
        let wrapper =
            unsafe { ModuleContext::from_raw(&ctx as *const VmContext as *mut VmContext) }
                .expect("non-null context");
        wrapper
            .try_register_fn("my_fn", noop_native)
            .expect("valid name");
        REGISTERED.with(|r| assert_eq!(r.borrow().as_deref(), Some("my_fn")));
    }

    #[test]
    fn interior_nul_is_reported() {
        let ctx = fake_ctx(allow);
        // SAFETY: local valid context.
        let wrapper =
            unsafe { ModuleContext::from_raw(&ctx as *const VmContext as *mut VmContext) }
                .expect("non-null context");
        assert_eq!(
            wrapper.try_register_fn("bad\0name", noop_native),
            Err(Error::InteriorNul {
                what: "native export name"
            })
        );
    }

    #[test]
    fn permission_and_error_callbacks() {
        let ctx = fake_ctx(deny);
        // SAFETY: local valid context.
        let wrapper =
            unsafe { ModuleContext::from_raw(&ctx as *const VmContext as *mut VmContext) }
                .expect("non-null context");
        assert!(!wrapper.check_permission("net.http"));
        wrapper.throw_error(DatacodeError::PermissionError, "nope");
        THROWN.with(|t| {
            assert_eq!(
                t.borrow().as_ref(),
                Some(&(DatacodeError::PermissionError, "nope".to_owned()))
            );
        });
    }

    #[test]
    fn null_context_yields_none() {
        // SAFETY: null is explicitly allowed and handled.
        assert!(unsafe { ModuleContext::from_raw(std::ptr::null_mut()) }.is_none());
    }
}
