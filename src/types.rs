//! Type aliases and helpers for working with [`AbiValue`].
//!
//! # Reading arguments
//!
//! Prefer [`crate::Args`], which makes pointer validity a type-level invariant.
//! The free functions here remain for compatibility and for cases where only
//! non-pointer values are read. [`get_str`], [`get_string`], and [`get_bytes`]
//! are `unsafe` because they dereference VM pointers that cannot be validated
//! from a plain slice.
//!
//! # Building return values
//!
//! [`abi_str`], [`abi_json`], and [`abi_bytes`] copy data into the SDK's
//! thread-local return buffer. The VM reads the returned value immediately
//! after the native returns. The buffer keeps two generations alive, so a
//! pointer stays valid through the next native call on the same thread; do not
//! retain it beyond that.
#![allow(unsafe_code)]

use std::ffi::CStr;

use crate::abi::AbiValue;
use crate::error::{Error, Result};

/// DataCode integer (ABI: `i64`).
pub type DCInt = i64;

/// DataCode float (ABI: `f64`).
pub type DCFloat = f64;

// --- Reading from args (valid only for the duration of the native call) ---

/// Get argument at `index` as `i64`, or `None` if missing or of another type.
#[inline]
#[must_use]
pub fn get_int(args: &[AbiValue], index: usize) -> Option<i64> {
    match args.get(index) {
        Some(AbiValue::Int(n)) => Some(*n),
        _ => None,
    }
}

/// Get argument at `index` as `f64`, accepting `Int` and `Float`.
#[inline]
#[must_use]
pub fn get_float(args: &[AbiValue], index: usize) -> Option<f64> {
    match args.get(index) {
        Some(AbiValue::Int(n)) => Some(*n as f64),
        Some(AbiValue::Float(f)) => Some(*f),
        _ => None,
    }
}

/// Get argument at `index` as `bool`.
#[inline]
#[must_use]
pub fn get_bool(args: &[AbiValue], index: usize) -> Option<bool> {
    match args.get(index) {
        Some(AbiValue::Bool(b)) => Some(*b),
        _ => None,
    }
}

/// Type name of the argument at `index`.
#[inline]
#[must_use]
pub fn get_kind(args: &[AbiValue], index: usize) -> Option<&'static str> {
    args.get(index).map(AbiValue::tag_name)
}

/// Get argument at `index` as `&str`.
///
/// Returns `None` if the argument is missing, null, or not valid UTF-8.
///
/// # Safety
///
/// `args` must come from a live VM native call, so that every `Str` pointer is
/// NUL-terminated and valid for the borrow. The returned reference points into
/// VM-owned memory and must not outlive the call.
#[inline]
#[must_use]
pub unsafe fn get_str(args: &[AbiValue], index: usize) -> Option<&str> {
    match args.get(index) {
        Some(AbiValue::Str(ptr)) if !ptr.is_null() => {
            // SAFETY: the caller guarantees VM-provided argument pointers.
            unsafe { CStr::from_ptr(*ptr) }.to_str().ok()
        }
        _ => None,
    }
}

/// Copy argument at `index` into an owned `String`.
///
/// # Safety
///
/// Same contract as [`get_str`].
#[inline]
#[must_use]
pub unsafe fn get_string(args: &[AbiValue], index: usize) -> Option<String> {
    // SAFETY: forwarded from the caller.
    unsafe { get_str(args, index) }.map(str::to_owned)
}

/// Get argument at `index` as a byte slice.
///
/// # Safety
///
/// `args` must come from a live VM native call. The `Bytes` buffer must contain
/// at least `len` initialized bytes for the duration of the borrow.
#[inline]
#[must_use]
pub unsafe fn get_bytes(args: &[AbiValue], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(AbiValue::Bytes { len, .. }) if *len == 0 => Some(&[]),
        Some(AbiValue::Bytes { ptr, len }) if !ptr.is_null() => {
            // SAFETY: the caller guarantees VM-provided argument pointers.
            Some(unsafe { std::slice::from_raw_parts(*ptr, *len) })
        }
        _ => None,
    }
}

// --- Building return values ---

/// Build an integer return value.
#[inline]
#[must_use]
pub fn abi_int(value: i64) -> AbiValue {
    AbiValue::Int(value)
}

/// Build a float return value.
#[inline]
#[must_use]
pub fn abi_float(value: f64) -> AbiValue {
    AbiValue::Float(value)
}

/// Build a boolean return value.
#[inline]
#[must_use]
pub fn abi_bool(value: bool) -> AbiValue {
    AbiValue::Bool(value)
}

/// Build a null return value.
#[inline]
#[must_use]
pub fn abi_null() -> AbiValue {
    AbiValue::Null
}

/// Build a UTF-8 string return value.
///
/// The string is copied into the SDK return buffer; the VM copies it again into
/// its own value immediately after the call. An interior NUL cannot be
/// represented in the C ABI and yields [`AbiValue::Null`]; use
/// [`try_abi_str`] to surface the error instead.
#[must_use]
pub fn abi_str(value: &str) -> AbiValue {
    let ptr = crate::ffi::store_str(value);
    if ptr.is_null() {
        AbiValue::Null
    } else {
        AbiValue::Str(ptr)
    }
}

/// Build a string return value, reporting interior NUL bytes.
///
/// # Errors
///
/// [`Error::InteriorNul`] when `value` contains a NUL byte.
pub fn try_abi_str(value: &str) -> Result<AbiValue> {
    let ptr = crate::ffi::store_str(value);
    if ptr.is_null() {
        Err(Error::InteriorNul {
            what: "return string",
        })
    } else {
        Ok(AbiValue::Str(ptr))
    }
}

/// Build a JSON return value (ABI 1.11+).
///
/// The VM parses the JSON immediately after the native returns. Prefer this for
/// composite values (objects/arrays) that cannot be expressed as a single
/// [`AbiValue`] without a VM object handle.
///
/// Returns [`AbiValue::Null`] when `json` contains an interior NUL.
#[must_use]
pub fn abi_json(json: &str) -> AbiValue {
    let ptr = crate::ffi::store_str(json);
    if ptr.is_null() {
        AbiValue::Null
    } else {
        AbiValue::Json(ptr)
    }
}

/// Build a JSON return value, reporting interior NUL bytes.
///
/// # Errors
///
/// [`Error::InteriorNul`] when `json` contains a NUL byte.
pub fn try_abi_json(json: &str) -> Result<AbiValue> {
    let ptr = crate::ffi::store_str(json);
    if ptr.is_null() {
        Err(Error::InteriorNul {
            what: "return JSON",
        })
    } else {
        Ok(AbiValue::Json(ptr))
    }
}

/// Build a byte-buffer return value (ABI 1.6+).
///
/// The bytes are copied into the SDK return buffer; the VM copies them again
/// immediately after the call.
#[must_use]
pub fn abi_bytes(bytes: &[u8]) -> AbiValue {
    AbiValue::Bytes {
        ptr: crate::ffi::store_bytes(bytes),
        len: bytes.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn scalar_getters() {
        let args = [
            AbiValue::Int(7),
            AbiValue::Float(1.5),
            AbiValue::Bool(true),
            AbiValue::Null,
        ];
        assert_eq!(get_int(&args, 0), Some(7));
        assert_eq!(get_float(&args, 0), Some(7.0));
        assert_eq!(get_float(&args, 1), Some(1.5));
        assert_eq!(get_bool(&args, 2), Some(true));
        assert_eq!(get_kind(&args, 3), Some("Null"));
        assert_eq!(get_int(&args, 4), None);
    }

    #[test]
    fn string_and_bytes_getters_copy_correctly() {
        crate::ffi::begin_native_call();
        let owned = CString::new("hello").unwrap();
        let data = [1u8, 2, 3];
        let args = [
            AbiValue::Str(owned.as_ptr()),
            AbiValue::Bytes {
                ptr: data.as_ptr(),
                len: data.len(),
            },
        ];
        // SAFETY: `owned` and `data` outlive the borrow.
        assert_eq!(unsafe { get_str(&args, 0) }, Some("hello"));
        // SAFETY: same.
        assert_eq!(unsafe { get_string(&args, 0) }.as_deref(), Some("hello"));
        // SAFETY: same.
        assert_eq!(unsafe { get_bytes(&args, 1) }, Some(data.as_slice()));
        // SAFETY: index 5 is out of bounds, so the pointer is never read.
        assert!(unsafe { get_str(&args, 5) }.is_none());
    }

    #[test]
    fn return_builders_use_the_arena() {
        crate::ffi::begin_native_call();
        let value = abi_str("hello");
        match value {
            AbiValue::Str(p) => {
                // SAFETY: the arena slot is live.
                assert_eq!(unsafe { CStr::from_ptr(p) }.to_str().unwrap(), "hello");
            }
            _ => panic!("expected Str"),
        }

        let json = abi_json(r#"{"a":1}"#);
        match json {
            AbiValue::Json(p) => {
                // SAFETY: the arena slot is live.
                assert_eq!(unsafe { CStr::from_ptr(p) }.to_str().unwrap(), r#"{"a":1}"#);
            }
            _ => panic!("expected Json"),
        }

        let bytes = abi_bytes(&[9, 8]);
        match bytes {
            AbiValue::Bytes { ptr, len } => {
                // SAFETY: the arena slot is live.
                assert_eq!(unsafe { std::slice::from_raw_parts(ptr, len) }, &[9, 8]);
            }
            _ => panic!("expected Bytes"),
        }
    }

    #[test]
    fn interior_nul_is_reported() {
        crate::ffi::begin_native_call();
        assert!(matches!(abi_str("a\0b"), AbiValue::Null));
        assert!(matches!(abi_json("a\0b"), AbiValue::Null));
        match try_abi_str("a\0b") {
            Err(Error::InteriorNul {
                what: "return string",
            }) => {}
            other => panic!("expected InteriorNul, got {other:?}"),
        }
    }
}
