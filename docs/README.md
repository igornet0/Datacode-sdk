# Документация DataCode SDK

Документация по **ABI**, архитектуре, написанию **нативных модулей** и
**примерам** для пакета `datacode_sdk`.

## Русская документация

| Раздел | Описание |
|--------|----------|
| [Архитектура (RU)](ru/architecture.md) | Крейты, владение, потоки, паники, версионирование, тесты |
| [ABI (RU)](ru/ABI.md) | Версии, `AbiValue`, `VmContext`, дескрипторы, загрузка, C-заголовок |
| [Нативные модули (RU)](ru/modules.md) | Rust и C: `cdylib`, регистрация, `Args`, builder, ошибки |
| [Примеры (RU)](ru/examples.md) | `hello_module`, скрипты `.dc`, заготовки |

## English documentation

🇺🇸 Index: **[en/README.md](en/README.md)** (short overview: [ENREADME.md](ENREADME.md)).

- [Architecture (EN)](en/architecture.md)
- [ABI (EN)](en/ABI.md)
- [Native modules (EN)](en/modules.md)
- [Examples (EN)](en/examples.md)

## Где искать код

- Крейт **ABI (источник правды):** [`datacode_abi/`](../../datacode_abi/)
- **SDK:** [`src/`](../../src/) (`args`, `context`, `macros`, `module_builder`, `types`)
- **C-заголовок:** [`include/datacode.h`](../../include/datacode.h)
- **Примеры:** [`examples/`](../../examples/)
- **Сборка:** [`tools/build_abi.sh`](../../tools/build_abi.sh)

Текущая версия контракта — `datacode_abi::DATACODE_ABI_VERSION` (**1.15**).
Версия SDK, версия ABI и версия runtime независимы; см. раздел «Версия» в
[ru/ABI.md](ru/ABI.md).
