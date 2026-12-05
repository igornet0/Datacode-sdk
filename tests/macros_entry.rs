//! Compile-and-run test for the production `datacode_module_entry` macro.
//!
//! This is an integration test crate, so macro expansion happens outside the
//! SDK crate — exactly as it does for an external module developer.
#![allow(unsafe_code)]

use datacode_sdk::abi::AbiValue;
use datacode_sdk::{abi_int, define_module_entry_current};

fn add(args: &[AbiValue]) -> AbiValue {
    let a = datacode_sdk::get_int(args, 0).unwrap_or(0);
    let b = datacode_sdk::get_int(args, 1).unwrap_or(0);
    abi_int(a + b)
}

fn join(args: &[AbiValue]) -> AbiValue {
    // SAFETY: the VM guarantees that string pointers in `args` are valid for
    // the duration of the call.
    match unsafe { datacode_sdk::get_str(args, 0) } {
        Some(s) => datacode_sdk::abi_str(s),
        None => AbiValue::Null,
    }
}

fn boom(_args: &[AbiValue]) -> AbiValue {
    panic!("intentional panic from a native");
}

define_module_entry_current!(
    "macro_entry_test";
    "add" => add,
    "join" => join,
    "boom" => boom,
);

fn call(name: &str, args: &[AbiValue]) -> AbiValue {
    // SAFETY: the descriptor is built and leaked by the macro; the export table
    // is static and valid for the process lifetime.
    unsafe {
        let descriptor = &*datacode_module_entry();
        assert_eq!(
            descriptor.abi_version.minor,
            datacode_sdk::abi::DATACODE_ABI_VERSION.minor
        );
        let exports = std::slice::from_raw_parts(descriptor.functions, descriptor.functions_len);
        let export = exports
            .iter()
            .find(|e| {
                // SAFETY: export names are leaked NUL-terminated C strings.
                let c = std::ffi::CStr::from_ptr(e.name);
                c.to_str().unwrap() == name
            })
            .expect("export exists");
        let ptr = if args.is_empty() {
            std::ptr::null()
        } else {
            args.as_ptr()
        };
        (export.func)(std::ptr::null_mut(), ptr, args.len())
    }
}

#[test]
fn descriptor_lists_exports_with_expected_minor() {
    // SAFETY: static descriptor returned by the macro.
    let descriptor = unsafe { &*datacode_module_entry() };
    assert_eq!(descriptor.abi_version.major, 1);
    assert!(descriptor.functions_len >= 3);
    assert!(!descriptor.name.is_null());
}

#[test]
fn arguments_and_return_values_round_trip() {
    let result = call("add", &[AbiValue::Int(20), AbiValue::Int(22)]);
    assert!(matches!(result, AbiValue::Int(42)));
}

#[test]
fn typed_args_macro_variant_works() {
    let result = call("join", &[datacode_sdk::abi_str("hi")]);
    match result {
        AbiValue::Str(p) => {
            // SAFETY: `abi_str` uses the live return buffer.
            let text = unsafe { std::ffi::CStr::from_ptr(p) }.to_str().unwrap();
            assert_eq!(text, "hi");
        }
        other => panic!("expected Str, got {other:?}"),
    }
}

#[test]
fn panic_is_contained_at_the_boundary() {
    let result = call("boom", &[]);
    assert!(matches!(result, AbiValue::Null));
}
