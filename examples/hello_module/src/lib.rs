//! Example native module demonstrating the SDK.
//!
//! Build it with:
//!
//! ```sh
//! cargo build --release --manifest-path examples/hello_module/Cargo.toml
//! ```
//!
//! The released DataCode VM v2.4.11 embeds ABI 1.9 and rejects newer module
//! minors. To load this example into that VM, build the compatibility variant:
//!
//! ```sh
//! cargo build --release --features abi-1-9 \
//!   --manifest-path examples/hello_module/Cargo.toml
//! ```
//!
//! The resulting `libhello_module.dylib` / `.so` exports
//! `datacode_module`, which the DataCode runtime loads.
#![deny(unsafe_code)]

use datacode_sdk::abi::{AbiValue, VmContext};
use datacode_sdk::{abi_int, abi_str, dc_fn, Args, ModuleContext};

/// Returns a greeting, demonstrating the slice-based export signature.
fn hello(_args: &[AbiValue]) -> AbiValue {
    abi_str("Hello from DataCode SDK!")
}

/// Adds two integers, demonstrating typed argument access.
fn add(args: Args<'_>) -> AbiValue {
    match (args.require_int(0), args.require_int(1)) {
        (Ok(a), Ok(b)) => abi_int(a + b),
        (Err(err), _) | (_, Err(err)) => {
            eprintln!("add: {err}");
            AbiValue::Null
        }
    }
}

/// Greets a name, demonstrating string returns.
fn greet(args: Args<'_>) -> AbiValue {
    let name = args.str(0).unwrap_or("world");
    abi_str(&format!("Hello, {name}!"))
}

#[allow(unsafe_code)]
extern "C" fn register(ctx: *mut VmContext) {
    // SAFETY: the VM supplies a valid context for the register callback and it
    // stays alive until registration returns.
    let Some(wrapper) = (unsafe { ModuleContext::from_raw(ctx) }) else {
        return;
    };
    dc_fn!(wrapper, "hello", hello);
    datacode_sdk::dc_fn_args!(wrapper, "add", add);
    datacode_sdk::dc_fn_args!(wrapper, "greet", greet);
}

// Default: declare the ABI minor this SDK was compiled against.
#[cfg(not(feature = "abi-1-9"))]
datacode_sdk::define_module_current!("hello_module", register);

// Compatibility build for the released DataCode VM v2.4.11 (ABI 1.9).
// The exported functions are identical; only the declared minor differs.
#[cfg(feature = "abi-1-9")]
datacode_sdk::define_module!("hello_module", 1, 9, register);
