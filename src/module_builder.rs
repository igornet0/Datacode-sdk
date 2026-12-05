//! Runtime builder for [`AbiModuleDescriptor`] (ABI 1.5+ fields included).
//!
//! The static macros cover flat export tables. Modules that also need classes,
//! globals, `opaque_types`, or `plugin_hooks` can build the descriptor with
//! [`ModuleBuilder`].
//!
//! # Allocation model
//!
//! [`ModuleBuilder::try_build_static`] intentionally **leaks** the descriptor,
//! its C strings, and its tables. The ABI requires them to remain valid for the
//! lifetime of the loaded module, and a module descriptor is built once per
//! process. Call it from a `OnceLock` (or let the returned pointer be reused)
//! rather than on every call.
//!
//! ```
//! use datacode_sdk::{abi_null, dc_trampoline, AbiModuleDescriptor, ModuleBuilder};
//!
//! fn hello(_args: &[datacode_sdk::AbiValue]) -> datacode_sdk::AbiValue {
//!     abi_null()
//! }
//!
//! static DESCRIPTOR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
//!
//! fn module_descriptor() -> *const AbiModuleDescriptor {
//!     let p = *DESCRIPTOR.get_or_init(|| {
//!         ModuleBuilder::new("hello_module", 1, 15)
//!             .function("hello", dc_trampoline!(hello))
//!             .build() as usize
//!     });
//!     p as *const AbiModuleDescriptor
//! }
//! # let _ = module_descriptor();
//! ```

#![allow(unsafe_code)]

use std::ffi::CString;
use std::fmt;
use std::os::raw::c_char;
use std::ptr;

use crate::abi::{
    AbiClassDescriptor, AbiExport, AbiGlobalDescriptor, AbiModuleDescriptor, AbiNativeParamMeta,
    AbiOpaqueTypeDescriptor, AbiPluginHooksDescriptor, AbiVersion, NativeAbiFn,
};

/// Plugin hook export names (UTF-8, null-terminated). `None` = hook not provided.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginHooks {
    /// Export name used as the tag-routed `native_plugin_call` hook.
    pub native_plugin_call: Option<&'static str>,
    /// Legacy `opaque_type_name` hook export name.
    pub opaque_type_name: Option<&'static str>,
    /// Legacy `opaque_display` hook export name.
    pub opaque_display: Option<&'static str>,
    /// Legacy `dataset_len` hook export name.
    pub dataset_len: Option<&'static str>,
    /// Legacy `opaque_binop` hook export name.
    pub opaque_binop: Option<&'static str>,
    /// Run-teardown `cleanup` hook export name (ABI 1.14+).
    pub cleanup: Option<&'static str>,
}

/// Error returned by [`ModuleBuilder`] when a declaration cannot be
/// represented across the C ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ModuleBuildError {
    /// A name contained an interior NUL byte.
    InteriorNul {
        /// Field or declaration kind that was invalid.
        field: &'static str,
    },
}

impl fmt::Display for ModuleBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InteriorNul { field } => write!(f, "{field} contains an interior NUL byte"),
        }
    }
}

impl std::error::Error for ModuleBuildError {}

#[derive(Default)]
struct ClassSpec {
    name: &'static str,
    methods: Vec<(&'static str, NativeAbiFn)>,
}

struct GlobalSpec {
    name: &'static str,
    getter: NativeAbiFn,
    flags: u32,
}

/// Builds a root [`AbiModuleDescriptor`] for `datacode_module_entry`.
///
/// `minor` should be at least `5` when opaque types or hooks are used. New
/// modules should use [`crate::abi::DATACODE_ABI_VERSION`] (or the `*_current!`
/// macros) so the declared minor matches the value variants the SDK was
/// compiled against.
pub struct ModuleBuilder {
    name: &'static str,
    major: u16,
    minor: u16,
    functions: Vec<(&'static str, NativeAbiFn)>,
    classes: Vec<ClassSpec>,
    globals: Vec<GlobalSpec>,
    opaque_types: Vec<(u8, &'static str)>,
    plugin_hooks: PluginHooks,
}

impl ModuleBuilder {
    /// Start a descriptor.
    #[must_use]
    pub fn new(name: &'static str, major: u16, minor: u16) -> Self {
        Self {
            name,
            major,
            minor,
            functions: Vec::new(),
            classes: Vec::new(),
            globals: Vec::new(),
            opaque_types: Vec::new(),
            plugin_hooks: PluginHooks::default(),
        }
    }

    /// Add a flat function export (`browser.open`, `native_plugin_call`, …).
    #[must_use]
    pub fn function(mut self, name: &'static str, func: NativeAbiFn) -> Self {
        self.functions.push((name, func));
        self
    }

    /// Add a class with methods. Method names are relative to the class.
    #[must_use]
    pub fn class(mut self, name: &'static str, methods: &[(&'static str, NativeAbiFn)]) -> Self {
        self.classes.push(ClassSpec {
            name,
            methods: methods.to_vec(),
        });
        self
    }

    /// Add a module-level global getter.
    #[must_use]
    pub fn global(mut self, name: &'static str, getter: NativeAbiFn) -> Self {
        self.globals.push(GlobalSpec {
            name,
            getter,
            flags: 0,
        });
        self
    }

    /// Declare an opaque `PluginOpaque` tag and the type name returned by
    /// `typeof`.
    #[must_use]
    pub fn opaque_type(mut self, tag: u8, type_name: &'static str) -> Self {
        self.opaque_types.push((tag, type_name));
        self
    }

    /// Set the export name used as the tag-routed `native_plugin_call` hook.
    #[must_use]
    pub fn native_plugin_call(mut self, export_name: &'static str) -> Self {
        self.plugin_hooks.native_plugin_call = Some(export_name);
        self
    }

    /// Set the legacy `opaque_type_name` hook export name.
    #[must_use]
    pub fn opaque_type_name(mut self, export_name: &'static str) -> Self {
        self.plugin_hooks.opaque_type_name = Some(export_name);
        self
    }

    /// Set the legacy `opaque_display` hook export name.
    #[must_use]
    pub fn opaque_display(mut self, export_name: &'static str) -> Self {
        self.plugin_hooks.opaque_display = Some(export_name);
        self
    }

    /// Set the legacy `dataset_len` hook export name.
    #[must_use]
    pub fn dataset_len(mut self, export_name: &'static str) -> Self {
        self.plugin_hooks.dataset_len = Some(export_name);
        self
    }

    /// Set the legacy `opaque_binop` hook export name.
    #[must_use]
    pub fn opaque_binop(mut self, export_name: &'static str) -> Self {
        self.plugin_hooks.opaque_binop = Some(export_name);
        self
    }

    /// Set the run-teardown `cleanup` hook export name (ABI 1.14+).
    #[must_use]
    pub fn cleanup(mut self, export_name: &'static str) -> Self {
        self.plugin_hooks.cleanup = Some(export_name);
        self
    }

    /// Build and leak the descriptor.
    ///
    /// Returns a null pointer when a name contains an interior NUL, so an FFI
    /// entry point that uses this method never panics. Use
    /// [`ModuleBuilder::try_build`] when you want the error.
    #[must_use]
    pub fn build(self) -> *const AbiModuleDescriptor {
        self.try_build_static()
            .map_or(ptr::null(), |d| d as *const AbiModuleDescriptor)
    }

    /// Build and leak the descriptor, returning the allocation error.
    ///
    /// # Errors
    ///
    /// [`ModuleBuildError::InteriorNul`] when a name contains a NUL byte.
    pub fn try_build(self) -> Result<*const AbiModuleDescriptor, ModuleBuildError> {
        self.try_build_static()
            .map(|d| d as *const AbiModuleDescriptor)
    }

    /// Build and leak the descriptor, returning a `'static` reference.
    ///
    /// # Errors
    ///
    /// [`ModuleBuildError::InteriorNul`] when a name contains a NUL byte.
    pub fn try_build_static(self) -> Result<&'static AbiModuleDescriptor, ModuleBuildError> {
        // Validate every name before leaking anything, so a failed build does
        // not leak a partial descriptor.
        CString::new(self.name).map_err(|_| ModuleBuildError::InteriorNul {
            field: "module name",
        })?;
        for (name, _) in &self.functions {
            validate(name, "function export name")?;
        }
        for class in &self.classes {
            validate(class.name, "class name")?;
            for (name, _) in &class.methods {
                validate(name, "class method name")?;
            }
        }
        for global in &self.globals {
            validate(global.name, "global name")?;
        }
        for (_, name) in &self.opaque_types {
            validate(name, "opaque type name")?;
        }
        for (field, name) in hook_names(&self.plugin_hooks) {
            if let Some(name) = name {
                validate(name, field)?;
            }
        }

        let name = leak_cstr(self.name);

        let exports = self
            .functions
            .iter()
            .map(|(n, f)| AbiExport {
                name: leak_cstr(n),
                func: *f,
                arity: 0,
                flags: 0,
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let exports = Box::leak(exports);
        let (functions_ptr, functions_len) = (exports.as_ptr(), exports.len());

        let classes = self
            .classes
            .iter()
            .map(|class| {
                let methods = class
                    .methods
                    .iter()
                    .map(|(n, f)| AbiExport {
                        name: leak_cstr(n),
                        func: *f,
                        arity: 0,
                        flags: 0,
                    })
                    .collect::<Vec<_>>()
                    .into_boxed_slice();
                let methods = Box::leak(methods);
                AbiClassDescriptor {
                    name: leak_cstr(class.name),
                    methods: methods.as_ptr(),
                    methods_len: methods.len(),
                }
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let classes = Box::leak(classes);
        let (classes_ptr, classes_len) = (classes.as_ptr(), classes.len());

        let globals = self
            .globals
            .iter()
            .map(|global| AbiGlobalDescriptor {
                name: leak_cstr(global.name),
                getter: global.getter,
                flags: global.flags,
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let globals = Box::leak(globals);
        let (globals_ptr, globals_len) = (globals.as_ptr(), globals.len());

        let opaque = self
            .opaque_types
            .iter()
            .map(|(tag, type_name)| AbiOpaqueTypeDescriptor {
                type_tag: *tag,
                type_name: leak_cstr(type_name),
                methods: ptr::null(),
                methods_len: 0,
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let opaque = Box::leak(opaque);
        let (opaque_ptr, opaque_len) = (opaque.as_ptr(), opaque.len());

        let hooks_ptr = if hook_names(&self.plugin_hooks)
            .iter()
            .any(|(_, name)| name.is_some())
        {
            let hooks = AbiPluginHooksDescriptor {
                native_plugin_call: opt_cstr(self.plugin_hooks.native_plugin_call),
                opaque_type_name: opt_cstr(self.plugin_hooks.opaque_type_name),
                opaque_display: opt_cstr(self.plugin_hooks.opaque_display),
                dataset_len: opt_cstr(self.plugin_hooks.dataset_len),
                opaque_binop: opt_cstr(self.plugin_hooks.opaque_binop),
                cleanup: opt_cstr(self.plugin_hooks.cleanup),
            };
            Box::leak(Box::new(hooks)) as *const AbiPluginHooksDescriptor
        } else {
            ptr::null()
        };

        let descriptor = AbiModuleDescriptor {
            abi_version: AbiVersion {
                major: self.major,
                minor: self.minor,
            },
            name,
            functions: functions_ptr,
            functions_len,
            classes: classes_ptr,
            classes_len,
            globals: globals_ptr,
            globals_len,
            native_param_metas: ptr::null::<AbiNativeParamMeta>(),
            native_param_metas_len: 0,
            plugin_hooks: hooks_ptr,
            opaque_types: opaque_ptr,
            opaque_types_len: opaque_len,
        };
        Ok(Box::leak(Box::new(descriptor)))
    }
}

fn validate(name: &str, field: &'static str) -> Result<(), ModuleBuildError> {
    CString::new(name)
        .map(|_| ())
        .map_err(|_| ModuleBuildError::InteriorNul { field })
}

fn leak_cstr(s: &str) -> *const c_char {
    CString::new(s)
        .expect("name was validated before leaking")
        .into_raw()
        .cast_const()
}

fn opt_cstr(s: Option<&'static str>) -> *const c_char {
    s.map_or(ptr::null(), leak_cstr)
}

fn hook_names(hooks: &PluginHooks) -> [(&'static str, Option<&'static str>); 6] {
    [
        ("plugin hook `native_plugin_call`", hooks.native_plugin_call),
        ("plugin hook `opaque_type_name`", hooks.opaque_type_name),
        ("plugin hook `opaque_display`", hooks.opaque_display),
        ("plugin hook `dataset_len`", hooks.dataset_len),
        ("plugin hook `opaque_binop`", hooks.opaque_binop),
        ("plugin hook `cleanup`", hooks.cleanup),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::AbiValue;
    use std::ffi::CStr;

    extern "C" fn nop(
        _ctx: *mut crate::abi::VmContext,
        _args: *const AbiValue,
        _argc: usize,
    ) -> AbiValue {
        AbiValue::Null
    }

    #[test]
    fn builds_full_descriptor() {
        let d = ModuleBuilder::new("m", 1, 15)
            .function("f", nop)
            .class("C", &[("m", nop)])
            .global("g", nop)
            .opaque_type(7, "dataset")
            .native_plugin_call("plugin_call")
            .cleanup("cleanup")
            .try_build_static()
            .expect("valid names");

        assert_eq!(d.abi_version, AbiVersion::new(1, 15));
        assert_eq!(d.functions_len, 1);
        assert_eq!(d.classes_len, 1);
        assert_eq!(d.globals_len, 1);
        assert_eq!(d.opaque_types_len, 1);
        assert!(!d.plugin_hooks.is_null());
        assert_eq!(d.native_param_metas_len, 0);

        // SAFETY: the builder leaked these tables for 'static.
        unsafe {
            assert_eq!(CStr::from_ptr(d.name).to_str().unwrap(), "m");
            let f = &*d.functions;
            assert_eq!(CStr::from_ptr(f.name).to_str().unwrap(), "f");
            let c = &*d.classes;
            assert_eq!(CStr::from_ptr(c.name).to_str().unwrap(), "C");
            let g = &*d.globals;
            assert_eq!(CStr::from_ptr(g.name).to_str().unwrap(), "g");
            let o = &*d.opaque_types;
            assert_eq!(o.type_tag, 7);
            let h = &*d.plugin_hooks;
            assert_eq!(
                CStr::from_ptr(h.native_plugin_call).to_str().unwrap(),
                "plugin_call"
            );
            assert_eq!(CStr::from_ptr(h.cleanup).to_str().unwrap(), "cleanup");
            assert!(h.opaque_display.is_null());
        }
    }

    #[test]
    fn interior_nul_returns_error_and_null() {
        let err = ModuleBuilder::new("bad\0name", 1, 15)
            .try_build_static()
            .expect_err("invalid module name");
        assert_eq!(
            err,
            ModuleBuildError::InteriorNul {
                field: "module name"
            }
        );
        assert!(ModuleBuilder::new("bad\0name", 1, 15).build().is_null());
    }

    #[test]
    fn empty_builder_is_valid() {
        let d = ModuleBuilder::new("empty", 1, 15)
            .try_build_static()
            .expect("valid");
        assert_eq!(d.functions_len, 0);
        assert!(d.plugin_hooks.is_null());
    }
}
