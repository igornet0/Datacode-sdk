//! Compile-and-run test for `define_module_entry_args!` (typed static table).
#![allow(unsafe_code)]

use datacode_sdk::abi::AbiValue;
use datacode_sdk::{abi_int, define_module_entry_args_current, Args};

fn sub(args: Args<'_>) -> AbiValue {
    let a = args.int(0).unwrap_or(0);
    let b = args.int(1).unwrap_or(0);
    abi_int(a - b)
}

fn panic_on_purpose(_args: Args<'_>) -> AbiValue {
    panic!("typed static entry panic");
}

define_module_entry_args_current!(
    "macro_entry_args_test";
    "sub" => sub,
    "panic" => panic_on_purpose,
);

fn call(name: &str, args: &[AbiValue]) -> AbiValue {
    // SAFETY: the descriptor is leaked by the macro and lives for the process.
    unsafe {
        let descriptor = &*datacode_module_entry();
        let exports = std::slice::from_raw_parts(descriptor.functions, descriptor.functions_len);
        let export = exports
            .iter()
            .find(|e| {
                // SAFETY: names are leaked NUL-terminated strings.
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
fn typed_static_table_works() {
    let out = call("sub", &[AbiValue::Int(50), AbiValue::Int(8)]);
    assert!(matches!(out, AbiValue::Int(42)));
}

#[test]
fn typed_static_table_contains_panics() {
    let out = call("panic", &[]);
    assert!(matches!(out, AbiValue::Null));
}
