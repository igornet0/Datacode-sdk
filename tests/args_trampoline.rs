//! Compile-and-run test for the typed `Args` trampoline helper.
#![allow(unsafe_code)]

use datacode_sdk::abi::{AbiValue, NativeAbiFn};
use datacode_sdk::{abi_int, dc_trampoline_args, Args};

fn sum(args: Args<'_>) -> AbiValue {
    let a = args.int(0).unwrap_or(0);
    let b = args.int(1).unwrap_or(0);
    abi_int(a + b)
}

fn panic_on_purpose(_args: Args<'_>) -> AbiValue {
    panic!("typed trampoline panic");
}

static SUM: NativeAbiFn = dc_trampoline_args!(sum);
static PANIC: NativeAbiFn = dc_trampoline_args!(panic_on_purpose);

#[test]
fn typed_trampoline_passes_args_through() {
    let args = [AbiValue::Int(3), AbiValue::Int(4)];
    let out = SUM(std::ptr::null_mut(), args.as_ptr(), args.len());
    assert!(matches!(out, AbiValue::Int(7)));
}

#[test]
fn typed_trampoline_contains_panics() {
    let out = PANIC(std::ptr::null_mut(), std::ptr::null(), 0);
    assert!(matches!(out, AbiValue::Null));
}
