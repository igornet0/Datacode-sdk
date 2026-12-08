# DataCode ABI

Стабильный контракт, совместимый с C, между виртуальной машиной DataCode и
нативными модулями (`.so` / `.dylib` / `.dll`).

**Источник правды:** крейт [`datacode_abi`](../../crates/datacode_abi/). VM
реэкспортирует его как `data_code::abi`. Не дублируйте раскладку вручную.

## Версия

ABI версионируется как **major.minor**. При загрузке модуля VM проверяет
совместимость через `abi_compatible` / `check_compatibility`:

- **major** должен совпадать;
- **minor модуля должен быть ≤ minor VM** (например, VM 1.16 принимает модули
  1.0 … 1.16 и отклоняет 1.17).

Текущий контракт: `datacode_abi::DATACODE_ABI_VERSION` = **1.16**
(`DATACODE_ABI_MAJOR = 1`, `DATACODE_ABI_MINOR = 16`).

Увеличение minor — аддитивные изменения (новые варианты `AbiValue`, поля
дескрипторов, callback'и контекста). Major повышают только при несовместимых
изменениях раскладки или семантики.

### Предупреждение о прямой совместимости

Модуль компилируется с теми вариантами enum, которые существовали на его minor.
Если загрузчик принимает `module.minor < vm.minor`, он **не должен** передавать
значения, появившиеся позже minor модуля. Старый Rust-модуль увидит неизвестный
дискриминант enum — это неопределённое поведение.

Используйте:

```rust
value.is_supported_by(module_minor)
value.abi_minor()
```

SDK не может обеспечить это изнутри модуля; фильтрация — обязанность runtime.

## Типы

### AbiVersion

```c
typedef struct {
    uint16_t major;
    uint16_t minor;
} DatacodeAbiVersion;
```

### AbiValue

`#[repr(C)]` enum в `datacode_abi::value::Value`, реэкспортируется как
`AbiValue`. Его C ABI — C enum-тег, за которым следует union полезной нагрузки:

```
struct { DatacodeValueTag tag; union { ... } u; };
```

На 64-битных таргетах тег занимает 4 байта, payload начинается со смещения 8, а
весь `DatacodeValue` — 48 байт. C-заголовок проверяет это статически, а
`crates/datacode_abi/tests/c_header_layout.rs` сравнивает с Rust.

Варианты:

| Вариант | С версии | Payload |
|---|---|---|
| `Int(i64)` | 1.0 | целое |
| `Float(f64)` | 1.0 | float |
| `Bool(bool)` | 1.0 | только 0 или 1 |
| `Str(*const c_char)` | 1.0 | UTF-8 с NUL в конце |
| `Null` | 1.0 | — |
| `Array(*mut Value, usize)` | 1.0 | элементы только для чтения |
| `Object(NativeHandle)` | 1.0 | объект/словарь VM |
| `PluginOpaque { tag: u8, id: u64 }` | 1.3 | непрозрачный handle плагина |
| `Table { headers, headers_len, cells, rows, cols }` | 1.4 | заголовки + ячейки row-major |
| `Bytes { ptr: *const u8, len: usize }` | 1.6 | буфер только для чтения |
| `Date { secs: i64, nanos: u32, offset_secs: i32 }` | 1.8 | момент времени |
| `Duration { secs: i64, nanos: i32 }` | 1.9 | знаковый интервал |
| `Json(*const c_char)` | 1.11 | UTF-8 JSON, парсится сразу |

Указатели действительны только на время одного нативного вызова. Не освобождайте
их и не изменяйте массивы, таблицы и байтовые буферы.

### VmContext

Непрозрачный контекст, передаваемый в `register` и нативные callback'и. Содержит
указатели на функции (minor ABI в скобках):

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

Указатели, возвращённые `resolve_write_path` / `to_json`, действительны до
следующего вызова VM в том же потоке; копируйте их сразу (SDK так и делает).

### Ошибки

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

`args` может быть null при `argc == 0`. Буфер и все достижимые указатели
действительны на время вызова.

## Точки входа

1. **Предпочтительно (ABI 1.2+):** экспорт **`datacode_module_entry`**
   (`DATACODE_MODULE_ENTRY_SYMBOL`), возвращающий `*const AbiModuleDescriptor`.
   VM читает `abi_version` и статические таблицы из дескриптора.

2. **Переходный вариант:** **`datacode_module`** (`DATACODE_MODULE_SYMBOL`),
   возвращающий `DatacodeModule`. Для minor 0 VM читает legacy-раскладку из
   трёх полей (`DatacodeModuleLegacy`). Для minor ≥ 1 читается
   `DatacodeModule` из четырёх полей: ненулевой `export_table` авторитетен и
   `register` игнорируется; иначе вызывается `register`, а регистрации
   собираются через контекст.

Макросы SDK:

| Макрос | Точка входа | Стиль |
|---|---|---|
| `define_module_entry!` / `define_module_entry_current!` | `datacode_module_entry` | статическая таблица, `fn(&[AbiValue])` |
| `define_module_entry_args!` / `define_module_entry_args_current!` | `datacode_module_entry` | статическая таблица, `fn(Args<'_>)` |
| `define_module_descriptor!` / `define_module_descriptor_current!` | `datacode_module` | статическая таблица экспорта |
| `define_module!` / `define_module_current!` | `datacode_module` | callback `register` |

Варианты `*_current!` объявляют `DATACODE_ABI_VERSION` автоматически и
рекомендуются для нового кода.

## Раскладка дескриптора

`AbiModuleDescriptor` начинается с восьми полей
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

ABI 1.5+ добавляет:

```c
const AbiNativeParamMeta *native_param_metas;
size_t native_param_metas_len;
const AbiPluginHooksDescriptor *plugin_hooks;
const AbiOpaqueTypeDescriptor *opaque_types;
size_t opaque_types_len;
```

Модуль с `minor < 5` должен читаться только через префикс V4. Все имена и
таблицы должны оставаться валидными на время жизни загруженного модуля.

## Схема загрузки

1. VM разрешает импорт и открывает библиотеку.
2. Находит `datacode_module_entry` или `datacode_module`, проверяет ABI.
3. Копирует имена и читает таблицы дескриптора либо вызывает `register`.
4. Модуль становится доступен пользовательскому коду DataCode.

## C-заголовок (`include/datacode.h`)

Заголовок соответствует ABI 1.16: тег/union значения, коды ошибок, полный
`VmContext`, дескрипторы экспорта/классов/глобалов/параметров/плагинов/opaque,
обе раскладки модуля и корневой дескриптор. Он содержит статические проверки
размеров и смещений, стабильных на поддерживаемых таргетах.

`crates/datacode_abi/tests/c_header_layout.rs` компилирует C-пробу против заголовка и
сравнивает каждый размер/смещение с Rust. Если меняете `#[repr(C)]`-тип,
обновите заголовок и выполните:

```bash
cargo test -p datacode_abi
```

## Память и потоки

- Входные указатели принадлежат VM и живут один вызов.
- Возвращённые строки/байты копируются SDK в thread-local двойную арену; VM
  копирует их сразу.
- Дескрипторы — неизменяемые таблицы данных; они намеренно не `Send`/`Sync`,
  потому что содержат сырые указатели.
- Нативный вызов остаётся в одном потоке. Не переносите `ModuleContext` или
  `Args` между потоками.

**English:** [en/ABI.md](../en/ABI.md)
