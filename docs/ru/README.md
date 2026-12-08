# DataCode SDK — документация (RU)

Начните здесь: ABI, архитектура, написание модулей и примеры.

| Тема | Страница |
|---|---|
| Архитектура, владение, потоки, версионирование | [architecture.md](architecture.md) |
| Контракт ABI, значения, дескрипторы, C-заголовок | [ABI.md](ABI.md) |
| Написание модулей на Rust/C, макросы, builder, ошибки | [modules.md](modules.md) |
| `hello_module` и примеры `.dc` | [examples.md](examples.md) |

## Источник правды

- Крейт ABI: [`datacode_abi`](../../crates/datacode_abi/) (`no_std`, без unsafe).
- SDK: [`src/`](../../src/).
- C-заголовок: [`include/datacode.h`](../../include/datacode.h).

## Текущий ABI

`datacode_abi::DATACODE_ABI_VERSION` = **1.16**.

English index: [../en/README.md](../en/README.md).
