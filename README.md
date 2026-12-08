# DataCode SDK

SDK for writing **DataCode native modules and plugins** with the DataCode ABI.
Implement extensions in Rust (or C) without depending on VM internals.

The repository contains two crates:

| Crate | Purpose |
|---|---|
| `datacode_sdk` | Safe Rust API, macros, `ModuleBuilder`, argument/return helpers |
| `datacode_abi` | `no_std`, dependency-free, `#![forbid(unsafe_code)]` ABI source of truth |

`datacode_abi` is a git submodule; the root crate re-exports it as `datacode_sdk::abi`.

## Features

- **Stable C ABI** — `#[repr(C)]` values and descriptors, verified against
  `include/datacode.h` by an automated C/Rust layout test.
- **Safe Rust surface** — `Args<'_>` gives typed access to call arguments;
  `ModuleContext` wraps registration and host services.
- **Panic containment** — every generated trampoline catches unwinds and reports
  `DatacodeError::Panic` instead of crossing the FFI boundary.
- **Flexible descriptors** — static macros for flat export tables and
  `ModuleBuilder` for classes, globals, opaque types, and plugin hooks.
- **Explicit ownership** — borrowed input values, a documented return buffer,
  and `'static` descriptor tables leaked once per process.
- **Versioning helpers** — `AbiVersion`, `check_compatibility`,
  `AbiValue::is_supported_by` for forward-compatibility gating.
- **C support** — `include/datacode.h` mirrors the Rust layout for ABI 1.16.
- **Examples and tooling** — `examples/hello_module`, `.dc` samples, and
  `tools/build_abi.sh`.

## Quick start (Rust module)

`Cargo.toml`:

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
datacode_sdk = { path = "../datacode_sdk" }
```

`src/lib.rs`:

```rust
use datacode_sdk::abi::{AbiValue, VmContext};
use datacode_sdk::{
    abi_int, define_module_current, Args, ModuleContext,
};

fn add(args: Args<'_>) -> AbiValue {
    match (args.require_int(0), args.require_int(1)) {
        (Ok(a), Ok(b)) => abi_int(a + b),
        _ => AbiValue::Null,
    }
}

#[allow(unsafe_code)]
extern "C" fn register(ctx: *mut VmContext) {
    // SAFETY: the VM supplies a valid context for the register callback.
    let Some(wrapper) = (unsafe { ModuleContext::from_raw(ctx) }) else {
        return;
    };
    datacode_sdk::dc_fn_args!(wrapper, "add", add);
}

define_module_current!("my_module", register);
```

Build:

```bash
cargo build --release --lib
# or
./tools/build_abi.sh path/to/your_module [output_dir]
```

The artifact is `target/release/lib<name>.dylib` (macOS) or
`target/release/lib<name>.so` (Linux). Put it in the script directory or the
current working directory, then:

```dc
import my_module
print(my_module.add(20, 22))   # 42
```

For a static export table (no `register` callback), use the typed
`define_module_entry_args_current!`:

```rust
use datacode_sdk::{abi_int, define_module_entry_args_current, Args};

fn add(args: Args<'_>) -> datacode_sdk::AbiValue {
    match (args.require_int(0), args.require_int(1)) {
        (Ok(a), Ok(b)) => abi_int(a + b),
        _ => datacode_sdk::AbiValue::Null,
    }
}

define_module_entry_args_current!("math_module"; "add" => add);
```

`define_module_entry_current!` is the same thing for
`fn(&[AbiValue]) -> AbiValue` exports.

## Artifact directory (`DATACODE_DIST`)

The SDK does not embed a fixed `dist/` path. Your module's `build.rs` sets the
**rustc** environment variable (the name is in
`datacode_sdk::module_dist::DIST_RUSTC_ENV`, usually `DATACODE_DIST`):

```toml
[build-dependencies]
datacode_sdk = { path = "..." }
```

```rust
fn main() {
    println!(
        "cargo:rustc-env={}=dist",
        datacode_sdk::module_dist::DIST_RUSTC_ENV
    );
    println!("cargo:rerun-if-changed=build.rs");
}
```

Then in library code (expanded in **your** crate, not in the SDK):

```rust
use datacode_sdk::{dist_rel_path, dist_root};

const DATA: &str = dist_rel_path!("/datasets/mnist/train-images.idx3-ubyte");
```

Copy datasets into `{manifest_dir}/{value}/...` in your Makefile or CI step.

## Memory, panics, and threads

- **Input values** (`args`) are borrowed for the duration of the native call.
  Strings and byte buffers point into VM memory; never free them, and copy what
  you need to keep.
- **Return values** (`abi_str`, `abi_json`, `abi_bytes`) are copied into a
  thread-local, double-buffered arena. The VM copies them immediately after the
  native returns; the pointer stays valid through the next native call on the
  same thread.
- **Descriptor names and tables** must live for the loaded module. The macros
  and `ModuleBuilder` satisfy this by leaking `'static` tables once.
- **Panics** are caught at the trampoline and reported as
  `DatacodeError::Panic`. Use `Error`/`Result` for expected failures.
- **Threading**: `ModuleContext` and `Args` are `!Send`/`!Sync`; a VM context
  and its argument buffer are valid only on the thread that supplied them.
  Descriptors contain raw pointers and are plain immutable data tables; sharing
  them requires the pointed-to data to be immutable and process-lifetime (as
  the SDK macros guarantee).

## ABI versioning

The SDK version, the ABI version (`datacode_abi::DATACODE_ABI_VERSION`), and the
runtime version are independent:

- the ABI **major** must match (`1` today);
- a module may target an older **minor** than the VM;
- **forward-compatibility caveat:** additive `AbiValue` variants are only safe
  when the runtime does not pass a newer variant to a module built for an older
  minor. A loader that accepts `module.minor < vm.minor` must gate values with
  `AbiValue::abi_minor()` / `is_supported_by(module_minor)`.

Current contract version: **ABI 1.16**. New modules should use
`define_module_entry_current!`, `define_module_descriptor_current!`, or
`define_module_current!` so the declared minor tracks the SDK build.

## Repository layout

- `src/` — `abi` re-exports, `args`, `context`, `error`, `ffi`, `macros`,
  `module_builder`, `module_dist`, `types`.
- `crates/datacode_abi/` — ABI crate (submodule): values, descriptors, versioning.
- `include/datacode.h` — C header for ABI 1.16.
- `examples/hello_module/` — Rust cdylib example.
- `examples/*.dc` — script samples.
- `tools/build_abi.sh` — build helper (picks `[lib] name` when present).
- `docs/` — EN/RU documentation index.

### Updating a clone from the pre-`crates/` layout

The ABI submodule moved from `datacode_abi/` to `crates/datacode_abi/` in
`2c8e0df`, and its `.gitmodules` section was renamed to `crates/datacode_abi`
so new checkouts get their own gitdir instead of reusing the legacy one. Git
does not delete the old submodule worktree when an existing clone checks out a
newer commit, so it can stay on disk as an untracked `datacode_abi/` directory
next to `crates/`. The build does not use it; remove it once:

```bash
tools/remove-legacy-abi-worktree.sh --force
# or, equivalently:
rm -rf datacode_abi
```

Run `git submodule sync --recursive` once in a clone that was initialized
before the section rename. Do **not** delete `.git/modules/datacode_abi`: it
belongs to the legacy worktree and may still be used by a clone that was
initialized before the rename.

## Documentation

- [docs/README.md](docs/README.md) — Russian index with links to English pages.
- [docs/ENREADME.md](docs/ENREADME.md) — English index.
- English: [architecture](docs/en/architecture.md), [ABI](docs/en/ABI.md),
  [modules](docs/en/modules.md), [examples](docs/en/examples.md).
- Russian: [architecture](docs/ru/architecture.md), [ABI](docs/ru/ABI.md),
  [modules](docs/ru/modules.md), [examples](docs/ru/examples.md).

## Development checks

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets --all-features
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo build --release --manifest-path examples/hello_module/Cargo.toml
```

The C header test requires a `cc` compiler on `PATH`; it is skipped with a
diagnostic when none is available.

## License

MIT.
