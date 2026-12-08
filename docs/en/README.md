# DataCode SDK — English documentation

Start here for the ABI, architecture, module authoring, and examples.

| Topic | Page |
|---|---|
| Architecture, ownership, threading, versioning | [architecture.md](architecture.md) |
| ABI contract, values, descriptors, C header | [ABI.md](ABI.md) |
| Writing Rust/C modules, macros, builder, errors | [modules.md](modules.md) |
| `hello_module` and `.dc` samples | [examples.md](examples.md) |

## Source of truth

- ABI crate: [`datacode_abi`](../../crates/datacode_abi/) (`no_std`, no unsafe code).
- SDK: [`src/`](../../src/).
- C header: [`include/datacode.h`](../../include/datacode.h).

## Current ABI

`datacode_abi::DATACODE_ABI_VERSION` = **1.16**.

Russian index: [../ru/README.md](../ru/README.md).
