//! Macros for defining modules and registering functions.
//!
//! Every generated trampoline catches panics and reports them as
//! [`DatacodeError::Panic`](crate::abi::DatacodeError::Panic), so a panicking
//! module function cannot unwind into the VM.
//!
//! The generated entry point uses `#[unsafe(no_mangle)]`, which requires
//! Rust 1.82+ and works in both edition 2021 and 2024 crates.
//!
//! Module crates that set `#![forbid(unsafe_code)]` cannot use these macros
//! because the generated trampoline must call the SDK's unsafe
//! `Args::from_raw`. Use `#![deny(unsafe_code)]` (overridable per module) or the
//! default lint configuration instead.

/// Registers a native function. `$fn` must be a bare identifier naming a
/// function with signature `fn(&[AbiValue]) -> AbiValue`.
///
/// A trampoline is generated (with panic containment) and registered.
///
/// # Example
///
/// ```ignore
/// extern "C" fn register(ctx: *mut VmContext) {
///     let Some(mut wrapper) = (unsafe { ModuleContext::from_raw(ctx) }) else { return };
///     dc_fn!(wrapper, "hello", hello_fn);
/// }
/// ```
#[macro_export]
macro_rules! dc_fn {
    ($ctx:expr, $name:expr, $fn:ident) => {{
        $crate::paste::paste! {
            #[allow(unsafe_code)]
            #[allow(clippy::undocumented_unsafe_blocks)]
            extern "C" fn [< __dc_trampoline_ $fn >](
                ctx: *mut $crate::abi::VmContext,
                args_ptr: *const $crate::abi::AbiValue,
                argc: usize,
            ) -> $crate::abi::AbiValue {
                // SAFETY: the VM guarantees the argument buffer contract for a
                // `NativeAbiFn` call.
                let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
                // SAFETY: `ctx` is supplied by the VM for this callback.
                unsafe {
                    $crate::__private::catch_native(ctx, || $fn(args.as_slice()))
                }
            }
            $ctx.register_fn($name, [< __dc_trampoline_ $fn >]);
        }
    }};
}

/// Like [`crate::dc_fn!`], but the target receives [`Args`](crate::Args) instead of a
/// slice: `fn(Args<'_>) -> AbiValue`.
#[macro_export]
macro_rules! dc_fn_args {
    ($ctx:expr, $name:expr, $fn:ident) => {{
        $crate::paste::paste! {
            #[allow(unsafe_code)]
            #[allow(clippy::undocumented_unsafe_blocks)]
            extern "C" fn [< __dc_trampoline_args_ $fn >](
                ctx: *mut $crate::abi::VmContext,
                args_ptr: *const $crate::abi::AbiValue,
                argc: usize,
            ) -> $crate::abi::AbiValue {
                // SAFETY: see `dc_fn!`.
                let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
                // SAFETY: `ctx` is supplied by the VM for this callback.
                unsafe { $crate::__private::catch_native(ctx, || $fn(args)) }
            }
            $ctx.register_fn($name, [< __dc_trampoline_args_ $fn >]);
        }
    }};
}

/// Like [`crate::dc_fn!`], but the target receives the raw
/// [`VmContext`](crate::abi::VmContext) so it can call host services:
/// `fn(*mut VmContext, &[AbiValue]) -> AbiValue`.
#[macro_export]
macro_rules! dc_fn_ctx {
    ($ctx:expr, $name:expr, $fn:ident) => {{
        $crate::paste::paste! {
            #[allow(unsafe_code)]
            #[allow(clippy::undocumented_unsafe_blocks)]
            extern "C" fn [< __dc_trampoline_ctx_ $fn >](
                ctx: *mut $crate::abi::VmContext,
                args_ptr: *const $crate::abi::AbiValue,
                argc: usize,
            ) -> $crate::abi::AbiValue {
                // SAFETY: see `dc_fn!`.
                let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
                // SAFETY: `ctx` is supplied by the VM for this callback.
                unsafe {
                    $crate::__private::catch_native(ctx, || $fn(ctx, args.as_slice()))
                }
            }
            $ctx.register_fn($name, [< __dc_trampoline_ctx_ $fn >]);
        }
    }};
}

/// Builds a [`NativeAbiFn`](crate::abi::NativeAbiFn) trampoline for a
/// `fn(&[AbiValue]) -> AbiValue`. Useful with static export tables and
/// [`ModuleBuilder`](crate::ModuleBuilder).
#[macro_export]
macro_rules! dc_trampoline {
    ($func:ident) => {{
        #[allow(unsafe_code)]
        #[allow(clippy::undocumented_unsafe_blocks)]
        extern "C" fn __dc_trampoline_item(
            ctx: *mut $crate::abi::VmContext,
            args_ptr: *const $crate::abi::AbiValue,
            argc: usize,
        ) -> $crate::abi::AbiValue {
            // SAFETY: see `dc_fn!`.
            let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
            // SAFETY: `ctx` is supplied by the VM for this callback.
            unsafe { $crate::__private::catch_native(ctx, || $func(args.as_slice())) }
        }
        __dc_trampoline_item as $crate::abi::NativeAbiFn
    }};
}

/// Builds a trampoline for a `fn(Args<'_>) -> AbiValue`.
#[macro_export]
macro_rules! dc_trampoline_args {
    ($func:ident) => {{
        #[allow(unsafe_code)]
        #[allow(clippy::undocumented_unsafe_blocks)]
        extern "C" fn __dc_trampoline_args_item(
            ctx: *mut $crate::abi::VmContext,
            args_ptr: *const $crate::abi::AbiValue,
            argc: usize,
        ) -> $crate::abi::AbiValue {
            // SAFETY: see `dc_fn!`.
            let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
            // SAFETY: `ctx` is supplied by the VM for this callback.
            unsafe { $crate::__private::catch_native(ctx, || $func(args)) }
        }
        __dc_trampoline_args_item as $crate::abi::NativeAbiFn
    }};
}

/// Builds a trampoline for a
/// `fn(*mut VmContext, &[AbiValue]) -> AbiValue`.
#[macro_export]
macro_rules! dc_trampoline_ctx {
    ($func:ident) => {{
        #[allow(unsafe_code)]
        #[allow(clippy::undocumented_unsafe_blocks)]
        extern "C" fn __dc_trampoline_ctx_item(
            ctx: *mut $crate::abi::VmContext,
            args_ptr: *const $crate::abi::AbiValue,
            argc: usize,
        ) -> $crate::abi::AbiValue {
            // SAFETY: see `dc_fn!`.
            let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
            // SAFETY: `ctx` is supplied by the VM for this callback.
            unsafe { $crate::__private::catch_native(ctx, || $func(ctx, args.as_slice())) }
        }
        __dc_trampoline_ctx_item as $crate::abi::NativeAbiFn
    }};
}

/// Defines `datacode_module()` with **callback registration** (ABI 1.1+ layout).
///
/// The module uses `export_table = null` and `register = Some(...)`. Prefer
/// [`crate::define_module_descriptor!`] or [`crate::define_module_entry!`] when exports are
/// known at compile time.
///
/// `$minor = 0` is a compatibility spelling for "four-field ABI 1.1 layout with
/// effective minor 1" (the macro cannot generate the legacy three-field layout).
#[macro_export]
macro_rules! define_module {
    ($name:literal, $major:expr, $minor:expr, $register_fn:ident) => {
        #[doc = "DataCode module entry point (`datacode_module`) using callback registration."]
        #[unsafe(no_mangle)]
        pub extern "C" fn datacode_module() -> *const $crate::abi::DatacodeModule {
            static DESCRIPTOR: ::std::sync::OnceLock<usize> = ::std::sync::OnceLock::new();
            let ptr = *DESCRIPTOR.get_or_init(|| {
                #[allow(unsafe_code)]
                #[allow(clippy::undocumented_unsafe_blocks)]
                extern "C" fn register_guard(ctx: *mut $crate::abi::VmContext) {
                    // SAFETY: `ctx` is supplied by the VM for the register callback.
                    unsafe {
                        $crate::__private::catch_native(ctx, || {
                            $register_fn(ctx);
                            $crate::abi::AbiValue::Null
                        });
                    }
                }
                let module = $crate::abi::DatacodeModule {
                    abi_version: $crate::abi::AbiVersion {
                        major: $major,
                        minor: if $minor == 0 { 1 } else { $minor },
                    },
                    name: concat!($name, "\0").as_ptr() as *const ::std::os::raw::c_char,
                    export_table: ::std::ptr::null(),
                    register: ::std::option::Option::Some(register_guard),
                };
                ::std::boxed::Box::into_raw(::std::boxed::Box::new(module)) as usize
            });
            ptr as *const $crate::abi::DatacodeModule
        }
    };
}

/// Defines `datacode_module()` with a static export table (no `register`
/// callback). The VM reads [`AbiExportTable`](crate::abi::AbiExportTable) only.
///
/// # Example
///
/// ```ignore
/// define_module_descriptor!("hello_module", 1, 1; "hello" => hello_fn);
/// ```
#[macro_export]
macro_rules! define_module_descriptor {
    ($name:literal, $major:expr, $minor:expr; $($export_name:literal => $fn:ident),* $(,)?) => {
        $crate::paste::paste! {
            $(
                #[allow(unsafe_code)]
                #[allow(clippy::undocumented_unsafe_blocks)]
                extern "C" fn [< __dc_trampoline_desc_ $fn >](
                    ctx: *mut $crate::abi::VmContext,
                    args_ptr: *const $crate::abi::AbiValue,
                    argc: usize,
                ) -> $crate::abi::AbiValue {
                    // SAFETY: see `dc_fn!`.
                    let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
                    // SAFETY: `ctx` is supplied by the VM for this callback.
                    unsafe {
                        $crate::__private::catch_native(ctx, || $fn(args.as_slice()))
                    }
                }
            )*
        }

        const __DC_EXPORTS_DESC: &[$crate::abi::AbiExport] = &[
            $(
                $crate::abi::AbiExport {
                    name: concat!($export_name, "\0").as_ptr() as *const ::std::os::raw::c_char,
                    func: $crate::paste::paste! { [< __dc_trampoline_desc_ $fn >] },
                    arity: 0,
                    flags: 0,
                },
            )*
        ];

        #[doc = "DataCode module entry point (`datacode_module`) with a static export table."]
        #[unsafe(no_mangle)]
        pub extern "C" fn datacode_module() -> *const $crate::abi::DatacodeModule {
            static DESCRIPTOR: ::std::sync::OnceLock<usize> = ::std::sync::OnceLock::new();
            let ptr = *DESCRIPTOR.get_or_init(|| {
                let table = ::std::boxed::Box::into_raw(::std::boxed::Box::new(
                    $crate::abi::AbiExportTable {
                        exports: __DC_EXPORTS_DESC.as_ptr(),
                        exports_len: __DC_EXPORTS_DESC.len(),
                    },
                ));
                let module = $crate::abi::DatacodeModule {
                    abi_version: $crate::abi::AbiVersion {
                        major: $major,
                        minor: if $minor == 0 { 1 } else { $minor },
                    },
                    name: concat!($name, "\0").as_ptr() as *const ::std::os::raw::c_char,
                    export_table: table,
                    register: ::std::option::Option::None,
                };
                ::std::boxed::Box::into_raw(::std::boxed::Box::new(module)) as usize
            });
            ptr as *const $crate::abi::DatacodeModule
        }
    };
}

/// Production entry: **`datacode_module_entry()`** → `*const
/// AbiModuleDescriptor` (no [`DatacodeModule`](crate::abi::DatacodeModule)
/// wrapper).
///
/// Build with `[lib] crate-type = ["cdylib"]` for dynamic loading.
///
/// # Example
///
/// ```ignore
/// define_module_entry!("hello_module", 1, 2; "hello" => hello_fn);
/// ```
#[macro_export]
macro_rules! define_module_entry {
    ($name:literal, $major:expr, $minor:expr; $($export_name:literal => $fn:ident),* $(,)?) => {
        $crate::paste::paste! {
            $(
                #[allow(unsafe_code)]
                #[allow(clippy::undocumented_unsafe_blocks)]
                extern "C" fn [< __dc_trampoline_entry_ $fn >](
                    ctx: *mut $crate::abi::VmContext,
                    args_ptr: *const $crate::abi::AbiValue,
                    argc: usize,
                ) -> $crate::abi::AbiValue {
                    // SAFETY: see `dc_fn!`.
                    let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
                    // SAFETY: `ctx` is supplied by the VM for this callback.
                    unsafe {
                        $crate::__private::catch_native(ctx, || $fn(args.as_slice()))
                    }
                }
            )*
        }

        const __DC_EXPORTS_ENTRY: &[$crate::abi::AbiExport] = &[
            $(
                $crate::abi::AbiExport {
                    name: concat!($export_name, "\0").as_ptr() as *const ::std::os::raw::c_char,
                    func: $crate::paste::paste! { [< __dc_trampoline_entry_ $fn >] },
                    arity: 0,
                    flags: 0,
                },
            )*
        ];

        #[doc = "DataCode module entry point (`datacode_module_entry`) returning the root descriptor."]
        #[unsafe(no_mangle)]
        pub extern "C" fn datacode_module_entry() -> *const $crate::abi::AbiModuleDescriptor {
            static DESCRIPTOR: ::std::sync::OnceLock<usize> = ::std::sync::OnceLock::new();
            let ptr = *DESCRIPTOR.get_or_init(|| {
                let descriptor = $crate::abi::AbiModuleDescriptor {
                    abi_version: $crate::abi::AbiVersion {
                        major: $major,
                        minor: if $minor == 0 { 2 } else { $minor },
                    },
                    name: concat!($name, "\0").as_ptr() as *const ::std::os::raw::c_char,
                    functions: __DC_EXPORTS_ENTRY.as_ptr(),
                    functions_len: __DC_EXPORTS_ENTRY.len(),
                    classes: ::std::ptr::null(),
                    classes_len: 0,
                    globals: ::std::ptr::null(),
                    globals_len: 0,
                    native_param_metas: ::std::ptr::null(),
                    native_param_metas_len: 0,
                    plugin_hooks: ::std::ptr::null(),
                    opaque_types: ::std::ptr::null(),
                    opaque_types_len: 0,
                };
                ::std::boxed::Box::into_raw(::std::boxed::Box::new(descriptor)) as usize
            });
            ptr as *const $crate::abi::AbiModuleDescriptor
        }
    };
}

/// Like [`crate::define_module_entry!`], but each export takes
/// [`Args`](crate::Args): `fn(Args<'_>) -> AbiValue`.
///
/// This is the typed static-table counterpart of [`crate::dc_fn_args!`].
#[macro_export]
macro_rules! define_module_entry_args {
    ($name:literal, $major:expr, $minor:expr; $($export_name:literal => $fn:ident),* $(,)?) => {
        $crate::paste::paste! {
            $(
                #[allow(unsafe_code)]
                #[allow(clippy::undocumented_unsafe_blocks)]
                extern "C" fn [< __dc_trampoline_entry_args_ $fn >](
                    ctx: *mut $crate::abi::VmContext,
                    args_ptr: *const $crate::abi::AbiValue,
                    argc: usize,
                ) -> $crate::abi::AbiValue {
                    // SAFETY: see `dc_fn!`.
                    let args = unsafe { $crate::Args::from_raw(args_ptr, argc) };
                    // SAFETY: `ctx` is supplied by the VM for this callback.
                    unsafe {
                        $crate::__private::catch_native(ctx, || $fn(args))
                    }
                }
            )*
        }

        const __DC_EXPORTS_ENTRY_ARGS: &[$crate::abi::AbiExport] = &[
            $(
                $crate::abi::AbiExport {
                    name: concat!($export_name, "\0").as_ptr() as *const ::std::os::raw::c_char,
                    func: $crate::paste::paste! { [< __dc_trampoline_entry_args_ $fn >] },
                    arity: 0,
                    flags: 0,
                },
            )*
        ];

        #[doc = "DataCode module entry point (`datacode_module_entry`) with typed `Args` trampolines."]
        #[unsafe(no_mangle)]
        pub extern "C" fn datacode_module_entry() -> *const $crate::abi::AbiModuleDescriptor {
            static DESCRIPTOR: ::std::sync::OnceLock<usize> = ::std::sync::OnceLock::new();
            let ptr = *DESCRIPTOR.get_or_init(|| {
                let descriptor = $crate::abi::AbiModuleDescriptor {
                    abi_version: $crate::abi::AbiVersion {
                        major: $major,
                        minor: if $minor == 0 { 2 } else { $minor },
                    },
                    name: concat!($name, "\0").as_ptr() as *const ::std::os::raw::c_char,
                    functions: __DC_EXPORTS_ENTRY_ARGS.as_ptr(),
                    functions_len: __DC_EXPORTS_ENTRY_ARGS.len(),
                    classes: ::std::ptr::null(),
                    classes_len: 0,
                    globals: ::std::ptr::null(),
                    globals_len: 0,
                    native_param_metas: ::std::ptr::null(),
                    native_param_metas_len: 0,
                    plugin_hooks: ::std::ptr::null(),
                    opaque_types: ::std::ptr::null(),
                    opaque_types_len: 0,
                };
                ::std::boxed::Box::into_raw(::std::boxed::Box::new(descriptor)) as usize
            });
            ptr as *const $crate::abi::AbiModuleDescriptor
        }
    };
}

/// Like [`crate::define_module_entry_args!`], but declares the current
/// [`DATACODE_ABI_VERSION`](crate::abi::DATACODE_ABI_VERSION).
#[macro_export]
macro_rules! define_module_entry_args_current {
    ($name:literal; $($export_name:literal => $fn:ident),* $(,)?) => {
        $crate::define_module_entry_args!(
            $name,
            $crate::abi::DATACODE_ABI_VERSION.major,
            $crate::abi::DATACODE_ABI_VERSION.minor;
            $($export_name => $fn),*
        );
    };
}

/// Like [`crate::define_module_entry!`], but declares the current
/// [`DATACODE_ABI_VERSION`](crate::abi::DATACODE_ABI_VERSION). This is the
/// recommended form for new modules: it keeps the declared ABI minor in sync
/// with the value variants the SDK was compiled against.
#[macro_export]
macro_rules! define_module_entry_current {
    ($name:literal; $($export_name:literal => $fn:ident),* $(,)?) => {
        $crate::define_module_entry!(
            $name,
            $crate::abi::DATACODE_ABI_VERSION.major,
            $crate::abi::DATACODE_ABI_VERSION.minor;
            $($export_name => $fn),*
        );
    };
}

/// Like [`crate::define_module_descriptor!`], but declares the current
/// [`DATACODE_ABI_VERSION`](crate::abi::DATACODE_ABI_VERSION).
#[macro_export]
macro_rules! define_module_descriptor_current {
    ($name:literal; $($export_name:literal => $fn:ident),* $(,)?) => {
        $crate::define_module_descriptor!(
            $name,
            $crate::abi::DATACODE_ABI_VERSION.major,
            $crate::abi::DATACODE_ABI_VERSION.minor;
            $($export_name => $fn),*
        );
    };
}

/// Like [`crate::define_module!`], but declares the current
/// [`DATACODE_ABI_VERSION`](crate::abi::DATACODE_ABI_VERSION).
#[macro_export]
macro_rules! define_module_current {
    ($name:literal, $register_fn:ident) => {
        $crate::define_module!(
            $name,
            $crate::abi::DATACODE_ABI_VERSION.major,
            $crate::abi::DATACODE_ABI_VERSION.minor,
            $register_fn
        );
    };
}
