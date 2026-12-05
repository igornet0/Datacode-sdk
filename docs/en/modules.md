# Writing native modules

How to implement a DataCode native module in Rust or C.

## Call lifecycle (VM → ABI)

A native call goes through these stages:

1. The VM resolves the native export.
2. It builds a contiguous `AbiValue` argument buffer for the call.
3. It invokes `NativeAbiFn(ctx, args, argc)`.
4. The SDK trampoline wraps the arguments in `Args<'_>`, catches panics, and
   calls your function.
5. The returned `AbiValue` is converted by the VM immediately. Strings, JSON,
   and bytes returned by the SDK are copied from a thread-local arena.

The full VM-side implementation lives in the DataCode runtime repository. The
ABI contract is documented in [ABI.md](ABI.md) and
[architecture.md](architecture.md).

## Rust (with `datacode_sdk`)

### 1. Create a `cdylib`

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
datacode_sdk = { path = "..." }
```

### 2. Implement and register functions

```rust
use datacode_sdk::abi::{AbiValue, VmContext};
use datacode_sdk::{abi_int, dc_fn_args, define_module_current, Args, ModuleContext};

fn increment(args: Args<'_>) -> AbiValue {
    match args.require_int(0) {
        Ok(x) => abi_int(x + 1),
        Err(err) => {
            // Expected failure: report it and return Null. The VM turns the
            // registered error into a DataCode exception.
            // `Args` does not carry the context; use `dc_fn_ctx!` if you need
            // `Error::throw` here.
            eprintln!("increment: {err}");
            AbiValue::Null
        }
    }
}

#[allow(unsafe_code)]
extern "C" fn register(ctx: *mut VmContext) {
    // SAFETY: the VM supplies a valid context for the register callback and
    // keeps it alive until registration returns.
    let Some(wrapper) = (unsafe { ModuleContext::from_raw(ctx) }) else {
        return;
    };
    dc_fn_args!(wrapper, "increment", increment);
}

define_module_current!("my_module", register);
```

Macro choices:

| Macro | Target signature | Use |
|---|---|---|
| `dc_fn!` | `fn(&[AbiValue]) -> AbiValue` | lowest-level, no typed token |
| `dc_fn_args!` | `fn(Args<'_>) -> AbiValue` | recommended |
| `dc_fn_ctx!` | `fn(*mut VmContext, &[AbiValue]) -> AbiValue` | host services / `Error::throw` |

Static-table variants:

| Macro | Export signature |
|---|---|
| `define_module_entry_current!` | `fn(&[AbiValue]) -> AbiValue` |
| `define_module_entry_args_current!` | `fn(Args<'_>) -> AbiValue` |
| `dc_trampoline!` / `dc_trampoline_args!` / `dc_trampoline_ctx!` | produce a `NativeAbiFn` for `ModuleBuilder` |

The `dc_trampoline_*!` helpers define a fixed function name, so use at most one
of each per module; the `define_module_entry*!` macros generate unique names
per export.

All generated trampolines contain panics. `define_module_current!` declares the
current ABI minor automatically.

### 3. Build

```bash
cargo build --release --lib
```

Output: `target/release/lib<name>.dylib` (macOS) or
`target/release/lib<name>.so` (Linux).

Or use the helper:

```bash
./tools/build_abi.sh path/to/your_module [output_dir]
```

The script prefers the `[lib] name` over the package name.

### 4. Use from DataCode

Place the library in the script directory or the current working directory.
Then:

```dc
from my_module import increment
print(increment(41))   # 42
```

## Descriptor builder (classes, globals, hooks)

`ModuleBuilder` covers descriptors that the flat macros cannot express:

```rust
use datacode_sdk::{abi_null, dc_trampoline, AbiModuleDescriptor, ModuleBuilder};

fn get(_args: &[datacode_sdk::AbiValue]) -> datacode_sdk::AbiValue {
    abi_null()
}

static DESCRIPTOR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

fn module_descriptor() -> *const AbiModuleDescriptor {
    let p = *DESCRIPTOR.get_or_init(|| {
        ModuleBuilder::new("my_module", 1, 15)
            .function("get", dc_trampoline!(get))
            .class("Thing", &[("get", dc_trampoline!(get))])
            .global("VERSION", dc_trampoline!(get))
            .opaque_type(7, "dataset")
            .native_plugin_call("plugin_call")
            .cleanup("cleanup")
            .build() as usize
    });
    p as *const AbiModuleDescriptor
}

#[unsafe(no_mangle)]
pub extern "C" fn datacode_module_entry() -> *const AbiModuleDescriptor {
    module_descriptor()
}
```

`build()` leaks the descriptor and its tables once, which is required because
the ABI permits the loader to keep pointers for the module lifetime. Call it
from `OnceLock` as above, never per invocation.

## Reading arguments safely

`Args<'_>` is created only by the SDK trampolines. It guarantees that argument
pointers are valid for the call:

```rust
fn sum(args: datacode_sdk::Args<'_>) -> datacode_sdk::AbiValue {
    match (args.require_int(0), args.require_int(1)) {
        (Ok(a), Ok(b)) => datacode_sdk::abi_int(a + b),
        _ => datacode_sdk::AbiValue::Null,
    }
}
```

Available accessors include `int`, `float`, `bool`, `str`, `string`, `bytes`,
`plugin_opaque`, `object`, and their `require_*` counterparts. `require_*`
distinguishes missing arguments, type mismatches, and invalid UTF-8.

The legacy free functions (`get_int`, `get_float`, `get_bool`, `get_str`, …)
remain available. `get_str`, `get_string`, and `get_bytes` are `unsafe` because
they dereference VM pointers from a plain slice.

## Errors and panics

- Return `datacode_sdk::Error` through the `require_*` helpers or construct it
  directly.
- With `dc_fn_ctx!`, call `err.throw(ctx)` to report a typed VM error.
- A panic in a native is caught by the trampoline and reported as
  `DatacodeError::Panic`; the call returns `Null`. Do not use panics for normal
  control flow.

## C

1. Include `include/datacode.h`.
2. Export `datacode_module_entry` returning a static
   `DatacodeAbiModuleDescriptor`, **or** the transitional
   `datacode_module` returning a static `DatacodeModule`.
3. For the callback style, call `register_native(ctx, "name", func)` from
   `DatacodeModule.register_fn`.
4. Native signature:

   ```c
   DatacodeValue your_fn(DatacodeVmContext *ctx,
                         const DatacodeValue *args,
                         size_t argc);
   ```

5. Build a shared library exporting the chosen entry symbol.

The C header asserts the value layout at compile time. C producers must emit
exactly `0`/`1` for `bool` and only the documented `DatacodeValueTag` values.

## Finding the library

The VM looks for the native module in:

1. the **base path** (usually the script directory);
2. the **current working directory**.

For `import hello_module` it looks for `libhello_module.dylib` (or `.so`).

## Migrating from the earlier SDK API

| Old | New |
|---|---|
| `ModuleContext::new(ctx)` | `unsafe { ModuleContext::from_raw(ctx) }` → `Option<ModuleContext<'_>>` |
| `register_fn(&mut self, …)` | `register_fn(&self, …)` or `try_register_fn` |
| safe `get_str` / `get_string` / `get_bytes` | `unsafe` free functions; prefer `Args::str` / `string` / `bytes` |
| `abi_str` permanently leaked its `CString` | it copies into a thread-local two-generation arena |
| `DatacodeModule` / `DatacodeModuleLegacy` were `Send`/`Sync` | no longer `Send`/`Sync`; keep descriptors on the loading thread |
| C `DatacodeValue.tag` was a `uint8_t` | the tag is now a C enum (`DatacodeValueTag`, 4 bytes); rebuild C modules against the new header |
| MSRV was lower | MSRV is Rust **1.82** because generated entry points use `#[unsafe(no_mangle)]` |

The `dc_fn!`/`dc_fn_args!`/`dc_fn_ctx!` and `define_module*!` macro call sites are
source-compatible apart from the context construction and the `unsafe` on raw
string/byte readers.
