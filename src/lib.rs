//! # DataCode SDK
//!
//! Safe, ergonomic toolkit for writing DataCode native modules and plugins.
//!
//! The SDK wraps the low-level [`datacode_abi`] contract:
//!
//! * [`abi`] re-exports the C ABI types and version constants.
//! * [`ModuleContext`] exposes safe registration and host services.
//! * [`Args`] gives typed, safe access to native call arguments.
//! * [`ModuleBuilder`] builds root descriptors with classes, globals, opaque
//!   types, and plugin hooks.
//! * Macros ([`crate::define_module_entry!`], [`crate::define_module!`],
//!   [`crate::dc_fn!`], …) generate entry points, trampolines, and panic
//!   containment. The `*_args!` variants pass [`Args`] to exports.
//!
//! ## Quick start
//!
//! ```toml
//! [lib]
//! crate-type = ["cdylib"]
//!
//! [dependencies]
//! datacode_sdk = { path = "../datacode_sdk" }
//! ```
//!
//! ```ignore
//! use datacode_sdk::{abi_int, define_module_entry, AbiValue};
//!
//! fn add(args: &[AbiValue]) -> AbiValue {
//!     abi_int(datacode_sdk::get_int(args, 0).unwrap_or(0) + datacode_sdk::get_int(args, 1).unwrap_or(0))
//! }
//!
//! define_module_entry!("math_module", 1, 15; "add" => add);
//! ```
//!
//! Build with `cargo build --release --lib` and load `libmath_module` from
//! DataCode. The VM checks the ABI version declared by the entry point against
//! its own [`abi::DATACODE_ABI_VERSION`].
//!
//! ## Memory ownership
//!
//! * Values passed **into** a native (`args`) are borrowed for the call. Strings
//!   and byte buffers point into VM memory; do not free them. Copy data you need
//!   to keep.
//! * Values returned **from** a native are converted by the VM immediately after
//!   the call. [`abi_str`], [`abi_json`], and [`abi_bytes`] copy into a
//!   thread-local return buffer that stays valid through the next native call.
//! * Descriptor tables and export names must live for the loaded module's
//!   lifetime. The macros and [`ModuleBuilder`] leak their `'static` tables once
//!   per process, by design.
//!
//! ## Panics and errors
//!
//! Every generated trampoline catches panics and reports
//! [`abi::DatacodeError::Panic`] instead of unwinding into the VM. Prefer
//! returning [`Error`] via the typed helpers ([`Args::require_int`], …) or call
//! [`Error::throw`] explicitly.
//!
//! ## Thread safety
//!
//! [`ModuleContext`] and [`Args`] are `!Send`/`!Sync`: VM contexts and argument
//! buffers are valid only on the thread that supplied them. The return buffer is
//! thread-local. Native functions may be called from different threads over
//! time, but a single call (and everything borrowed from it) stays on one
//! thread.
//!
//! ## Versioning
//!
//! The SDK crate version, the ABI version ([`abi::DATACODE_ABI_VERSION`]), and
//! the runtime version are independent:
//!
//! * same ABI **major** is required;
//! * a module may target an older **minor** than the VM;
//! * additive value variants are only safe when the VM does not send them to
//!   modules built for an older minor (see [`AbiValue::is_supported_by`]).
//!
//! New modules should use [`crate::define_module_entry_current!`] (or
//! [`crate::define_module_entry_args_current!`]) so the declared ABI matches the
//! SDK build.

#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod abi;
pub mod args;
pub mod context;
mod error;
mod ffi;
pub mod macros;
pub mod module_builder;
/// Environment variable and path macros for artifact directories.
///
/// `DATACODE_DIST` is a **rustc** environment variable (`env!`), not an OS
/// variable. Set it from your `build.rs` before compiling code that uses
/// [`crate::dist_rel_path!`] or [`crate::dist_root!`].
pub mod module_dist;
pub mod types;

pub use abi::*;
pub use args::Args;
pub use context::{check_permission, to_json, ModuleContext};
pub use error::{value_kind, Error, Result};
pub use module_builder::{ModuleBuildError, ModuleBuilder, PluginHooks};
pub use types::*;

// Used by macro expansions. Not part of the stable public API.
#[doc(hidden)]
pub mod __private {
    pub use crate::args::Args;
    pub use crate::ffi::{begin_native_call, catch_native, store_bytes, store_str};
}

// Macros use paste internally; re-export so macro expansions resolve.
#[doc(hidden)]
pub use paste;
