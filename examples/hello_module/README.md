# hello_module

Example native module for the DataCode SDK. It exports `hello`, `add`, and
`greet` and uses the recommended callback-registration style
(`define_module_current!` + `dc_fn!` / `dc_fn_args!`).

## Build

```bash
# From the repository root. Declares the SDK's current ABI (1.16).
cargo build --release --manifest-path examples/hello_module/Cargo.toml
```

For the released DataCode VM v2.4.11 (ABI 1.9):

```bash
cargo build --release --features abi-1-9 \
  --manifest-path examples/hello_module/Cargo.toml
```

Artifact: `examples/hello_module/target/release/libhello_module.dylib`
(macOS) or `libhello_module.so` (Linux).

## Run

```bash
# Explicit library path
datacode examples/hello_world.dc \
  --lib examples/hello_module/target/release/libhello_module.dylib

# Or copy the library next to the script
cp examples/hello_module/target/release/libhello_module.dylib examples/
datacode examples/hello_world.dc
```

Expected output:

```
Hello from DataCode SDK!
42
Hello, DataCode!
```

`hello_world_minimal.dc` checks `import` without calling anything. The VM looks
for the library in the script directory, the working directory, DPM packages,
and next to the `datacode` executable; `--lib` overrides the search.
