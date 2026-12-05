//! Compile-and-run test for callback registration (`define_module!`/`dc_fn!`).
//!
//! Uses a fake `VmContext` whose `register_native` callback records the export
//! name, mirroring what the DataCode loader does.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{c_char, CStr};

use datacode_sdk::abi::{AbiValue, DatacodeModule, NativeAbiFn, VmContext};
use datacode_sdk::{abi_int, dc_fn, define_module_current, ModuleContext};

fn mul(args: &[AbiValue]) -> AbiValue {
    let a = datacode_sdk::get_int(args, 0).unwrap_or(0);
    let b = datacode_sdk::get_int(args, 1).unwrap_or(0);
    abi_int(a * b)
}

extern "C" fn register(ctx: *mut VmContext) {
    // SAFETY: the VM guarantees a valid context for the register callback.
    let Some(wrapper) = (unsafe { ModuleContext::from_raw(ctx) }) else {
        return;
    };
    dc_fn!(wrapper, "mul", mul);
}

define_module_current!("macro_register_test", register);

thread_local! {
    static NAMES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_register(_ctx: *mut VmContext, name: *const c_char, _func: NativeAbiFn) {
    // SAFETY: the SDK leaks a NUL-terminated name for module lifetime.
    let name = unsafe { CStr::from_ptr(name) }
        .to_string_lossy()
        .into_owned();
    NAMES.with(|n| n.borrow_mut().push(name));
}

extern "C" fn noop_alloc(_size: usize) -> *mut u8 {
    std::ptr::null_mut()
}
extern "C" fn noop_throw(_code: datacode_sdk::abi::DatacodeError, _msg: *const c_char) {}
extern "C" fn noop_permission(_key: *const c_char) -> bool {
    true
}
extern "C" fn noop_path(path: *const c_char) -> *const c_char {
    path
}
extern "C" fn noop_json(_value: *const AbiValue) -> *const c_char {
    std::ptr::null()
}

#[test]
fn callback_module_declares_current_abi_and_registers_exports() {
    // SAFETY: static descriptor built by the macro.
    let descriptor: &DatacodeModule = unsafe { &*datacode_module() };
    assert_eq!(
        descriptor.abi_version.minor,
        datacode_sdk::abi::DATACODE_ABI_VERSION.minor
    );
    assert!(descriptor.export_table.is_null());
    let register = descriptor.register.expect("register callback present");

    let mut ctx = VmContext {
        alloc: noop_alloc,
        throw_error: noop_throw,
        register_native: record_register,
        check_permission: noop_permission,
        resolve_write_path: noop_path,
        to_json: noop_json,
    };
    register(&mut ctx as *mut VmContext);
    NAMES.with(|n| assert_eq!(n.borrow().as_slice(), &["mul".to_string()]));
}
