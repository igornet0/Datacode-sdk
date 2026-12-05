# DataCode SDK — documentation (English)

Documentation for the **ABI**, architecture, native modules, and examples.

## English pages

| Topic | File |
|--------|------|
| Architecture, ownership, threads, versioning, tests | [en/architecture.md](en/architecture.md) |
| ABI contract (versions, types, descriptors, C header) | [en/ABI.md](en/ABI.md) |
| Writing native modules (Rust / C, macros, builder) | [en/modules.md](en/modules.md) |
| Examples (`hello_module`, sample `.dc` files) | [en/examples.md](en/examples.md) |

## Russian

The same material is available in Russian under [ru/](ru/) — see the Russian
index [README.md](README.md).

## Source of truth

- Rust ABI crate: [`datacode_abi/`](../../datacode_abi/) (`no_std`, no unsafe code)
- SDK: [`src/`](../../src/)
- C header: [`include/datacode.h`](../../include/datacode.h)

Current contract: `DATACODE_ABI_VERSION` = **1.15**.
