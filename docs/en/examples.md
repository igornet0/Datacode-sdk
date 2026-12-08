# SDK examples

## hello_module (Rust)

Location: `examples/hello_module/`.

A `cdylib` that demonstrates the recommended callback-registration style. It
exports:

| Export | Signature | Behaviour |
|---|---|---|
| `hello` | `&[AbiValue]` | returns `"Hello from DataCode SDK!"` |
| `add` | `Args<'_>` | returns the sum of two integers |
| `greet` | `Args<'_>` | returns `"Hello, <name>!"` |

`register` wraps the VM context with the unsafe `ModuleContext::from_raw` and
uses `dc_fn!` / `dc_fn_args!`. `define_module_current!` declares the SDK's ABI
minor automatically.

Build:

```bash
cargo build --release --manifest-path examples/hello_module/Cargo.toml
# or
./tools/build_abi.sh examples/hello_module out
```

Output: `examples/hello_module/target/release/libhello_module.dylib` (or `.so`).

### ABI compatibility with released VMs

The SDK currently declares **ABI 1.16**. The released DataCode VM v2.4.11 embeds
**ABI 1.9** and rejects newer module minors, so a default build of the example
cannot be loaded by that binary. For testing against v2.4.11, build the
compatibility variant (same exports, declared minor 1.9):

```bash
cargo build --release --features abi-1-9 \
  --manifest-path examples/hello_module/Cargo.toml
```

A VM built against ABI 1.16 (the current SDK) accepts the default build.

Usage:

```dc
from hello_module import hello, add, greet

print(hello())             # Hello from DataCode SDK!
print(add(20, 22))         # 42
print(greet("DataCode"))   # Hello, DataCode!
```

Or keep the namespace:

```dc
import hello_module

print(hello_module.add(20, 22))
```

## hello_world.dc

Imports `hello_module` and calls its exports. Run it in one of two ways:

```bash
# 1. Point the VM at the library explicitly
datacode examples/hello_world.dc \
  --lib examples/hello_module/target/release/libhello_module.dylib

# 2. Put the library next to the script (or in the working directory)
cp examples/hello_module/target/release/libhello_module.dylib examples/
datacode examples/hello_world.dc
```

`hello_world_minimal.dc` is the `import`-only version and is useful for checking
that module discovery works before calling anything.

## math_module.dc

Placeholder for a native `math` module exporting `add`, `mul`, etc. The
`hello_module` example already shows how to implement `add`; adapt the entry
point when you build a dedicated math module.

## telegram_bot.dc

Placeholder for a Telegram bot backed by a native module. The real integration
may live in `datacode_lib/gram_api` or a separate ABI module; this file shows the
intended usage pattern.

## Manual bindings

A `.dc` file that re-exports or wraps native functions can be written by hand.
`tools/gen_bindings.rs` is an intentional placeholder and is not required for
building modules.
