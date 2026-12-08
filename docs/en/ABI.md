# DataCode ABI

Stable, C-compatible contract between the DataCode VM and native modules
(`.so` / `.dylib` / `.dll`).

**Source of truth:** the [`datacode_abi`](../../crates/datacode_abi/) crate. The VM
re-exports it as `data_code::abi`. Do not duplicate layouts by hand.

## Version

The ABI is versioned as **major.minor**. The VM checks compatibility when
loading a module with `abi_compatible` / `check_compatibility`:

- the **major** must match;
- the **module minor must be ≤ the VM minor** (for example, VM 1.16 accepts
  modules 1.0 … 1.16 and rejects 1.17).

Current contract: `datacode_abi::DATACODE_ABI_VERSION` = **1.16**
(`DATACODE_ABI_MAJOR = 1`, `DATACODE_ABI_MINOR = 16`).

Minor bumps are additive (new `AbiValue` variants, descriptor fields, context
callbacks). Major bumps are reserved for breaking layout or semantic changes.

### Forward-compatibility warning

A module is compiled with the enum variants that existed at its ABI minor. If a
loader accepts `module.minor < vm.minor`, it **must not** pass values introduced
after the module's minor. An older Rust module would observe an unknown enum
discriminant, which is undefined behaviour.

Use:

```rust
value.is_supported_by(module_minor)
value.abi_minor()
```

The SDK cannot enforce this from inside the module; gating belongs in the
runtime.

## Types

### AbiVersion

```c
typedef struct {
    uint16_t major;
    uint16_t minor;
} DatacodeAbiVersion;
```

### AbiValue

`#[repr(C)]` enum in `datacode_abi::value::Value`, re-exported as `AbiValue`.
Its C ABI is a C enum tag followed by a union of payloads:

```
struct { DatacodeValueTag tag; union { ... } u; };
```

On 64-bit targets the tag is 4 bytes, the payload starts at offset 8, and the
whole value is 48 bytes. The C header asserts these sizes at compile time, and
`crates/datacode_abi/tests/c_header_layout.rs` compares them with Rust.

Variants:

| Variant | Since | Payload |
|---|---|---|
| `Int(i64)` | 1.0 | integer |
| `Float(f64)` | 1.0 | float |
| `Bool(bool)` | 1.0 | 0 or 1 only |
| `Str(*const c_char)` | 1.0 | NUL-terminated UTF-8 |
| `Null` | 1.0 | — |
| `Array(*mut Value, usize)` | 1.0 | read-only elements |
| `Object(NativeHandle)` | 1.0 | VM object/dict handle |
| `PluginOpaque { tag: u8, id: u64 }` | 1.3 | plugin-defined handle |
| `Table { headers, headers_len, cells, rows, cols }` | 1.4 | headers + row-major cells |
| `Bytes { ptr: *const u8, len: usize }` | 1.6 | read-only byte buffer |
| `Date { secs: i64, nanos: u32, offset_secs: i32 }` | 1.8 | wall-clock instant |
| `Duration { secs: i64, nanos: i32 }` | 1.9 | signed span |
| `Json(*const c_char)` | 1.11 | UTF-8 JSON text, parsed immediately |

Pointers are borrowed for the duration of one native call. Never free them and
never mutate arrays, tables, or byte buffers.

### VmContext

Opaque context passed to `register` and native callbacks. It contains function
pointers (ABI minors in parentheses):

```c
struct DatacodeVmContext {
    uint8_t *(*alloc)(size_t size);
    void (*throw_error)(DatacodeError code, const char *msg);
    void (*register_native)(DatacodeVmContext *ctx,
                            const char *name,
                            DatacodeNativeFn func);
    bool (*check_permission)(const char *permission);      /* 1.10+ */
    const char *(*resolve_write_path)(const char *path);   /* 1.12+ */
    const char *(*to_json)(const DatacodeValue *value);    /* 1.13+ */
};
```

Treat pointers returned by `resolve_write_path` / `to_json` as valid until the
next VM call on the same thread, and copy them immediately (the SDK does).

### Errors

```c
typedef enum DatacodeError {
    DatacodeErrorOk = 0,
    DatacodeErrorTypeError = 1,
    DatacodeErrorRuntimeError = 2,
    DatacodeErrorPanic = 3,
    DatacodeErrorValueError = 4,
    DatacodeErrorIOError = 5,
    DatacodeErrorKeyError = 6,
    DatacodeErrorPermissionError = 7
} DatacodeError;
```

### NativeAbiFn

```c
AbiValue (*NativeAbiFn)(VmContext *ctx, const AbiValue *args, size_t argc);
```

`args` may be null when `argc == 0`. The buffer and all reachable pointers are
valid for the call.

## Entry points

1. **Preferred (ABI 1.2+):** export **`datacode_module_entry`**
   (`DATACODE_MODULE_ENTRY_SYMBOL`) returning `*const AbiModuleDescriptor`.
   The VM reads `abi_version` and the static tables from the descriptor.

2. **Transitional:** **`datacode_module`** (`DATACODE_MODULE_SYMBOL`) returning
   `DatacodeModule`. For minor 0 the VM reads the legacy three-field layout
   (`DatacodeModuleLegacy`). For minor ≥ 1 it reads the four-field
   `DatacodeModule`: a non-null `export_table` is authoritative and `register`
   is ignored; otherwise `register` is called and registrations are captured.

SDK macros:

| Macro | Entry point | Style |
|---|---|---|
| `define_module_entry!` / `define_module_entry_current!` | `datacode_module_entry` | static table, `fn(&[AbiValue])` |
| `define_module_entry_args!` / `define_module_entry_args_current!` | `datacode_module_entry` | static table, `fn(Args<'_>)` |
| `define_module_descriptor!` / `define_module_descriptor_current!` | `datacode_module` | static export table |
| `define_module!` / `define_module_current!` | `datacode_module` | `register` callback |

The `*_current!` variants declare `DATACODE_ABI_VERSION` automatically and are
recommended for new code.

## Descriptor layout

`AbiModuleDescriptor` starts with the eight fields of
`AbiModuleDescriptorV4`:

```c
DatacodeAbiVersion abi_version;
const char *name;
const AbiExport *functions;
size_t functions_len;
const AbiClassDescriptor *classes;
size_t classes_len;
const AbiGlobalDescriptor *globals;
size_t globals_len;
```

ABI 1.5+ appends:

```c
const AbiNativeParamMeta *native_param_metas;
size_t native_param_metas_len;
const AbiPluginHooksDescriptor *plugin_hooks;
const AbiOpaqueTypeDescriptor *opaque_types;
size_t opaque_types_len;
```

A module declaring `minor < 5` must be read through the V4 prefix only. All
names and tables must remain valid for the loaded module's lifetime.

## Loading flow

1. The VM resolves the import and opens the library.
2. It resolves `datacode_module_entry` or `datacode_module` and checks the ABI.
3. It copies names and reads descriptor tables, or calls `register`.
4. The module becomes visible to DataCode user code.

## C header (`include/datacode.h`)

The header mirrors ABI 1.16: the value tag/payload union, error codes, the full
`VmContext`, export/class/global/param/plugin/opaque descriptors, both module
layouts, and the root descriptor. It contains static assertions for the sizes
and offsets that are stable across the supported targets.

`crates/datacode_abi/tests/c_header_layout.rs` compiles a C probe against the header
and compares every size/offset with the Rust definitions. If you change a
`#[repr(C)]` type, update the header and run:

```bash
cargo test -p datacode_abi
```

## Memory and threading

- Input pointers belong to the VM and live for one call.
- Returned strings/bytes are copied by the SDK into a thread-local,
  double-buffered arena; the VM copies them immediately.
- Descriptors are immutable data tables; they are intentionally not
  `Send`/`Sync` because they contain raw pointers.
- A native call stays on one thread. Do not move `ModuleContext` or `Args`
  across threads.
