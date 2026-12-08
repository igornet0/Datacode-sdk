# Architecture

## Crates and dependency direction

```
┌─────────────────────────┐
│ consumer module crate   │  cdylib, exports datacode_module[_entry]
│  (e.g. hello_module)    │
└───────────┬─────────────┘
            │ depends on
┌───────────▼─────────────┐
│ datacode_sdk            │  safe API, macros, builder, FFI guards
└───────────┬─────────────┘
            │ re-exports
┌───────────▼─────────────┐
│ datacode_abi            │  no_std, no dependencies, no unsafe code
└─────────────────────────┘
```

`datacode_abi` is the single source of truth for the C layout. It must not
depend on the SDK or the VM. `datacode_sdk` adds the Rust ergonomics and is the
only place where raw pointers from the VM are dereferenced.

The VM (separate repository) consumes the same `datacode_abi` definitions and
loads modules through `datacode_module_entry` (preferred) or the transitional
`datacode_module`.

## Module loading sequence

1. The VM resolves the import and opens the platform library.
2. It looks up `datacode_module_entry` first, then `datacode_module`.
3. It reads the declared `AbiVersion` and applies
   `major == host.major && module.minor <= host.minor`.
4. It copies export names and keeps pointers to the descriptor tables.
5. For the descriptor path, `register` is not called. For the transitional
   path, the VM either reads `export_table` or calls `register` and captures
   registrations through `VmContext::register_native`.
6. Native calls pass `(ctx, args_ptr, argc)` and receive an `AbiValue`.

Names are copied during registration, but the ABI permits loaders to retain
them. The SDK therefore leaks export names for the module lifetime instead of
depending on the copy.

## Ownership and lifetimes

| Data | Owner | Lifetime |
|---|---|---|
| Input `AbiValue`s and their pointers | VM | one native call |
| Strings/bytes returned by a native | SDK return arena | until the slot is recycled (next-next call on the thread) |
| Descriptor names and tables | module | process / loaded module |
| `ModuleContext<'_>` | caller | at most the `register` callback |
| `Args<'_>` | caller | the native call |

`Args::from_raw` and `ModuleContext::from_raw` are `unsafe` because they assert
VM-provided pointer validity. Everything reached through them is then safe:
typed getters, string/byte slices, and registration helpers.

The return arena is thread-local and double-buffered. `begin_native_call()`
clears the slot used two calls ago, so the value returned by the previous call
remains readable while the next call runs. It is not a general-purpose
allocator: do not retain returned pointers beyond the documented window.

## Thread safety

- `ModuleContext<'_>` is `!Send`/`!Sync` via `PhantomData<*mut ()>`. A VM
  context is valid only on the callback thread.
- `Args<'_>` borrows a VM-owned slice and does not implement `Send`/`Sync`
  because it contains references and raw-pointer-bearing values.
- Descriptor structs are plain data with raw pointers. They are **not**
  `Send`/`Sync`; the old `unsafe impl Send/Sync` for `DatacodeModule` and
  `DatacodeModuleLegacy` was unsound and has been removed. A loader that shares
  descriptors across threads must guarantee that the pointed-to data is
  immutable and lives for the process, which the SDK does by leaking `'static`
  tables.

Native functions may be invoked from different threads over time. A single
call, its arguments, and its return buffer stay on one thread.

## Panic and error model

- Trampolines call `catch_unwind`; a panic is converted to a VM error with
  `DatacodeError::Panic` and the native returns `AbiValue::Null`.
- Expected failures use `datacode_sdk::Error` and `Result<T>`.
  `Args::require_*` distinguishes missing arguments, type mismatches, and
  invalid UTF-8.
- `Error::throw(&VmContext)` reports a message to the VM. Messages containing
  interior NUL bytes are replaced by a generic message.
- `ModuleBuilder` validates every name before leaking anything and returns
  `ModuleBuildError` on interior NUL bytes.

Panics during `register` are also contained, but an FFI panic must never be
used for control flow.

## Versioning and forward compatibility

`AbiVersion` is `{ u16 major, u16 minor }`. Compatibility is same major and
`module.minor <= host.minor`. Additive value variants are assigned a minor in
`AbiValue::abi_minor()`.

**Critical caveat:** a Rust module compiled against ABI 1.7 has no discriminant
for `Date` (1.8), `Duration` (1.9), or `Json` (1.11). If the VM passes one of
those values to such a module, the module observes an unknown enum discriminant,
which is undefined behaviour. The loader must gate values with
`AbiValue::is_supported_by(module_minor)` whenever it accepts an older module.
This is a runtime responsibility; the SDK exposes the helpers but cannot enforce
gating from inside the module.

## Testing strategy

- Layout tests in `datacode_abi` cover sizes, alignments, and offsets.
- `crates/datacode_abi/tests/c_header_layout.rs` compiles `include/datacode.h` and
  compares every size/offset with Rust on the host target, including a C++
  syntax check.
- SDK unit tests cover arguments, errors, the return arena, registration, and
  descriptor building.
- Integration tests expand the macros from an external crate, call generated
  trampolines, and verify panic containment.
- The example crate is built in release mode to prove an independent consumer
  can compile a `cdylib`.

Miri, ASan, TSan, and other dynamic tools are not part of the current test
suite; do not claim they were run.
