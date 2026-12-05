//! Typed, safe access to native call arguments.
//!
//! In safe code [`Args`] can only be obtained from the SDK's trampolines.
//! [`Args::from_raw`] is the unsafe constructor those trampolines use; its
//! contract is upheld by the VM. Holding an `Args<'_>` proves that the
//! underlying [`AbiValue`]s and their pointers are valid for the lifetime of
//! the call, so string/byte accessors can be safe.
//!
//! ```ignore
//! fn my_fn(args: datacode_sdk::Args<'_>) -> datacode_sdk::AbiValue {
//!     let name = args.str(0).unwrap_or("world");
//!     datacode_sdk::abi_str(&format!("hello, {name}"))
//! }
//! ```

#![allow(unsafe_code)]

use std::ffi::CStr;

use crate::abi::{AbiValue, NativeHandle};
use crate::error::{Error, Result};

/// Borrowed view of the arguments passed to a native function.
#[derive(Clone, Copy)]
pub struct Args<'a> {
    raw: &'a [AbiValue],
}

impl<'a> Args<'a> {
    /// Build an argument view from a raw VM buffer.
    ///
    /// # Safety
    ///
    /// This must only be called from a `NativeAbiFn` trampoline (or an
    /// equivalent host callback) with the VM-provided pointers:
    ///
    /// * `ptr` is null when `len == 0`, otherwise it points to `len` initialized
    ///   [`AbiValue`]s.
    /// * The buffer and every pointer reachable from it stay valid for `'a`.
    pub unsafe fn from_raw(ptr: *const AbiValue, len: usize) -> Self {
        if ptr.is_null() || len == 0 {
            Self { raw: &[] }
        } else {
            Self {
                // SAFETY: the caller guarantees `ptr` points to `len`
                // initialized values valid for `'a`.
                raw: unsafe { std::slice::from_raw_parts(ptr, len) },
            }
        }
    }

    /// Number of arguments.
    #[must_use]
    pub fn len(&self) -> usize {
        self.raw.len()
    }

    /// `true` when no arguments were passed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    /// Borrow the raw argument slice.
    #[must_use]
    pub fn as_slice(&self) -> &'a [AbiValue] {
        self.raw
    }

    /// Borrow an argument by index.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&'a AbiValue> {
        self.raw.get(index)
    }

    /// Type name of an argument, or `None` when missing.
    #[must_use]
    pub fn kind(&self, index: usize) -> Option<&'static str> {
        self.get(index).map(AbiValue::tag_name)
    }

    /// Read an integer argument.
    #[must_use]
    pub fn int(&self, index: usize) -> Option<i64> {
        match self.get(index)? {
            AbiValue::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// Read a numeric argument as `f64` (accepts `Int` and `Float`).
    #[must_use]
    pub fn float(&self, index: usize) -> Option<f64> {
        match self.get(index)? {
            AbiValue::Int(v) => Some(*v as f64),
            AbiValue::Float(v) => Some(*v),
            _ => None,
        }
    }

    /// Read a boolean argument.
    #[must_use]
    pub fn bool(&self, index: usize) -> Option<bool> {
        match self.get(index)? {
            AbiValue::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// Read a UTF-8 string argument.
    ///
    /// The returned reference is valid for the duration of the native call.
    /// Invalid UTF-8 is reported as `None`; use [`Args::require_str`] to
    /// distinguish a missing argument, a type mismatch, and invalid UTF-8.
    #[must_use]
    pub fn str(&self, index: usize) -> Option<&'a str> {
        match self.get(index)? {
            AbiValue::Str(ptr) if !ptr.is_null() => {
                // SAFETY: `Args` guarantees VM-owned values and pointers valid
                // for `'a`; `Str` pointers are documented as NUL-terminated.
                unsafe { CStr::from_ptr(*ptr) }.to_str().ok()
            }
            _ => None,
        }
    }

    /// Copy a UTF-8 string argument into an owned `String`.
    #[must_use]
    pub fn string(&self, index: usize) -> Option<String> {
        self.str(index).map(str::to_owned)
    }

    /// Read a byte-buffer argument.
    #[must_use]
    pub fn bytes(&self, index: usize) -> Option<&'a [u8]> {
        match self.get(index)? {
            AbiValue::Bytes { len, .. } if *len == 0 => Some(&[]),
            AbiValue::Bytes { ptr, len } if !ptr.is_null() => {
                // SAFETY: `Args` guarantees a valid VM-owned buffer of `len`
                // bytes for `'a`.
                Some(unsafe { std::slice::from_raw_parts(*ptr, *len) })
            }
            _ => None,
        }
    }

    /// Read an opaque plugin handle.
    #[must_use]
    pub fn plugin_opaque(&self, index: usize) -> Option<(u8, u64)> {
        match self.get(index)? {
            AbiValue::PluginOpaque { tag, id } => Some((*tag, *id)),
            _ => None,
        }
    }

    /// Read a VM object handle.
    #[must_use]
    pub fn object(&self, index: usize) -> Option<NativeHandle> {
        match self.get(index)? {
            AbiValue::Object(handle) => Some(*handle),
            _ => None,
        }
    }

    /// Require an integer argument, returning a descriptive error.
    ///
    /// # Errors
    ///
    /// [`Error::MissingArgument`] or [`Error::TypeMismatch`].
    pub fn require_int(&self, index: usize) -> Result<i64> {
        self.int(index).ok_or_else(|| self.mismatch(index, "int"))
    }

    /// Require a numeric argument as `f64`.
    ///
    /// # Errors
    ///
    /// [`Error::MissingArgument`] or [`Error::TypeMismatch`].
    pub fn require_float(&self, index: usize) -> Result<f64> {
        self.float(index)
            .ok_or_else(|| self.mismatch(index, "float"))
    }

    /// Require a boolean argument.
    ///
    /// # Errors
    ///
    /// [`Error::MissingArgument`] or [`Error::TypeMismatch`].
    pub fn require_bool(&self, index: usize) -> Result<bool> {
        self.bool(index).ok_or_else(|| self.mismatch(index, "bool"))
    }

    /// Require a UTF-8 string argument.
    ///
    /// # Errors
    ///
    /// [`Error::MissingArgument`], [`Error::TypeMismatch`], or
    /// [`Error::InvalidUtf8`].
    pub fn require_str(&self, index: usize) -> Result<&'a str> {
        match self.get(index) {
            None => Err(Error::MissingArgument {
                index,
                expected: "str",
            }),
            Some(AbiValue::Str(ptr)) if !ptr.is_null() => {
                // SAFETY: see `Args::str`.
                unsafe { CStr::from_ptr(*ptr) }
                    .to_str()
                    .map_err(|_| Error::InvalidUtf8 { index })
            }
            Some(AbiValue::Str(_)) => Err(Error::InvalidUtf8 { index }),
            Some(other) => Err(Error::TypeMismatch {
                index,
                expected: "str",
                actual: other.tag_name(),
            }),
        }
    }

    /// Require a byte-buffer argument.
    ///
    /// # Errors
    ///
    /// [`Error::MissingArgument`] or [`Error::TypeMismatch`].
    pub fn require_bytes(&self, index: usize) -> Result<&'a [u8]> {
        self.bytes(index)
            .ok_or_else(|| self.mismatch(index, "bytes"))
    }

    fn mismatch(&self, index: usize, expected: &'static str) -> Error {
        match self.get(index) {
            None => Error::MissingArgument { index, expected },
            Some(actual) => Error::TypeMismatch {
                index,
                expected,
                actual: actual.tag_name(),
            },
        }
    }
}

impl std::ops::Deref for Args<'_> {
    type Target = [AbiValue];

    fn deref(&self) -> &Self::Target {
        self.raw
    }
}

impl std::fmt::Debug for Args<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.raw.iter().map(AbiValue::tag_name))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args_from(values: &[AbiValue]) -> Args<'_> {
        // SAFETY: the test slice is initialized and outlives the `Args`.
        unsafe { Args::from_raw(values.as_ptr(), values.len()) }
    }

    #[test]
    fn typed_accessors() {
        let values = [AbiValue::Int(42), AbiValue::Bool(true)];
        let args = args_from(&values);
        assert_eq!(args.len(), 2);
        assert_eq!(args.int(0), Some(42));
        assert_eq!(args.float(0), Some(42.0));
        assert_eq!(args.bool(1), Some(true));
        assert_eq!(args.kind(0), Some("Int"));
        assert_eq!(args.kind(9), None);
    }

    #[test]
    fn require_reports_missing_vs_mismatch() {
        let values = [AbiValue::Bool(false)];
        let args = args_from(&values);
        assert_eq!(
            args.require_int(0),
            Err(Error::TypeMismatch {
                index: 0,
                expected: "int",
                actual: "Bool"
            })
        );
        assert_eq!(
            args.require_int(1),
            Err(Error::MissingArgument {
                index: 1,
                expected: "int"
            })
        );
    }

    #[test]
    fn invalid_utf8_is_reported() {
        let bad = [0xffu8, 0u8];
        let values = [AbiValue::Str(bad.as_ptr().cast())];
        let args = args_from(&values);
        assert_eq!(args.str(0), None);
        assert_eq!(args.require_str(0), Err(Error::InvalidUtf8 { index: 0 }));
    }

    #[test]
    fn null_bytes_with_nonzero_len_are_rejected() {
        let values = [AbiValue::Bytes {
            ptr: std::ptr::null(),
            len: 3,
        }];
        let args = args_from(&values);
        assert_eq!(args.bytes(0), None);
        assert_eq!(
            args.require_bytes(0),
            Err(Error::TypeMismatch {
                index: 0,
                expected: "bytes",
                actual: "Bytes"
            })
        );
    }

    #[test]
    fn empty_bytes_are_supported() {
        let values = [AbiValue::Bytes {
            ptr: std::ptr::null(),
            len: 0,
        }];
        let args = args_from(&values);
        assert_eq!(args.bytes(0), Some(&[][..]));
        assert_eq!(args.require_bytes(0), Ok(&[][..]));
    }

    #[test]
    fn null_buffer_is_empty() {
        // SAFETY: null + zero length is the documented empty case.
        let args = unsafe { Args::from_raw(std::ptr::null(), 0) };
        assert!(args.is_empty());
        assert_eq!(args.int(0), None);
    }
}
