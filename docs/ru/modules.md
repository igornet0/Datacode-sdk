# Нативные модули

Как реализовать нативный модуль DataCode на Rust или C.

## Жизненный цикл вызова (VM → ABI)

Нативный вызов проходит этапы:

1. VM разрешает нативный экспорт.
2. Формирует непрерывный буфер аргументов `AbiValue` на время вызова.
3. Вызывает `NativeAbiFn(ctx, args, argc)`.
4. Трамплин SDK оборачивает аргументы в `Args<'_>`, перехватывает паники и
   вызывает вашу функцию.
5. Возвращённый `AbiValue` немедленно конвертируется VM. Строки, JSON и байты,
   возвращённые SDK, копируются из thread-local арены.

Полная реализация со стороны VM находится в репозитории runtime DataCode.
Контракт ABI описан в [ABI.md](ABI.md) и [architecture.md](architecture.md).

## Rust (с `datacode_sdk`)

### 1. Создайте `cdylib`

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
datacode_sdk = { path = "..." }
```

### 2. Реализуйте и зарегистрируйте функции

```rust
use datacode_sdk::abi::{AbiValue, VmContext};
use datacode_sdk::{abi_int, dc_fn_args, define_module_current, Args, ModuleContext};

fn increment(args: Args<'_>) -> AbiValue {
    match args.require_int(0) {
        Ok(x) => abi_int(x + 1),
        Err(err) => {
            // Ожидаемая ошибка: сообщаем и возвращаем Null. Если нужен
            // `Error::throw`, используйте `dc_fn_ctx!` — `Args` не хранит
            // контекст.
            eprintln!("increment: {err}");
            AbiValue::Null
        }
    }
}

#[allow(unsafe_code)]
extern "C" fn register(ctx: *mut VmContext) {
    // SAFETY: VM передаёт валидный контекст на время callback `register`.
    let Some(wrapper) = (unsafe { ModuleContext::from_raw(ctx) }) else {
        return;
    };
    dc_fn_args!(wrapper, "increment", increment);
}

define_module_current!("my_module", register);
```

Выбор макроса:

| Макрос | Сигнатура цели | Когда использовать |
|---|---|---|
| `dc_fn!` | `fn(&[AbiValue]) -> AbiValue` | низкий уровень, без типизированного токена |
| `dc_fn_args!` | `fn(Args<'_>) -> AbiValue` | рекомендуется |
| `dc_fn_ctx!` | `fn(*mut VmContext, &[AbiValue]) -> AbiValue` | сервисы VM / `Error::throw` |

Статические варианты:

| Макрос | Сигнатура экспорта |
|---|---|
| `define_module_entry_current!` | `fn(&[AbiValue]) -> AbiValue` |
| `define_module_entry_args_current!` | `fn(Args<'_>) -> AbiValue` |
| `dc_trampoline!` / `dc_trampoline_args!` / `dc_trampoline_ctx!` | возвращают `NativeAbiFn` для `ModuleBuilder` |

`dc_trampoline_*!` определяют фиксированное имя функции, поэтому используйте не
больше одного такого макроса каждого вида на модуль; макросы
`define_module_entry*!` генерируют уникальные имена для каждого экспорта.

Все сгенерированные трамплины перехватывают паники.
`define_module_current!` автоматически объявляет текущий minor ABI.

### 3. Сборка

```bash
cargo build --release --lib
```

Результат: `target/release/lib<имя>.dylib` (macOS) или
`target/release/lib<имя>.so` (Linux).

Либо helper:

```bash
./tools/build_abi.sh путь/к/вашему_модулю [каталог_вывода]
```

Скрипт предпочитает `[lib] name`, а не имя пакета.

### 4. Использование из DataCode

Положите библиотеку в каталог скрипта или текущий рабочий каталог. Затем:

```dc
from my_module import increment
print(increment(41))   # 42
```

## Builder дескриптора (классы, глобалы, hooks)

`ModuleBuilder` покрывает то, что не выражают плоские макросы:

```rust
use datacode_sdk::{abi_null, dc_trampoline, AbiModuleDescriptor, ModuleBuilder};

fn get(_args: &[datacode_sdk::AbiValue]) -> datacode_sdk::AbiValue {
    abi_null()
}

static DESCRIPTOR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

fn module_descriptor() -> *const AbiModuleDescriptor {
    let p = *DESCRIPTOR.get_or_init(|| {
        ModuleBuilder::new("my_module", 1, 15)
            .function("get", dc_trampoline!(get))
            .class("Thing", &[("get", dc_trampoline!(get))])
            .global("VERSION", dc_trampoline!(get))
            .opaque_type(7, "dataset")
            .native_plugin_call("plugin_call")
            .cleanup("cleanup")
            .build() as usize
    });
    p as *const AbiModuleDescriptor
}

#[unsafe(no_mangle)]
pub extern "C" fn datacode_module_entry() -> *const AbiModuleDescriptor {
    module_descriptor()
}
```

`build()` «утекает» дескриптор и таблицы один раз — это требуется, потому что
ABI допускает хранение указателей загрузчиком на всё время жизни модуля.
Вызывайте из `OnceLock`, как выше, а не на каждый вызов.

## Безопасное чтение аргументов

`Args<'_>` создаётся только трамплинами SDK и гарантирует валидность указателей
на время вызова:

```rust
fn sum(args: datacode_sdk::Args<'_>) -> datacode_sdk::AbiValue {
    match (args.require_int(0), args.require_int(1)) {
        (Ok(a), Ok(b)) => datacode_sdk::abi_int(a + b),
        _ => datacode_sdk::AbiValue::Null,
    }
}
```

Доступны `int`, `float`, `bool`, `str`, `string`, `bytes`, `plugin_opaque`,
`object` и их `require_*`-версии. `require_*` различает отсутствующий аргумент,
неверный тип и невалидный UTF-8.

Старые свободные функции (`get_int`, `get_float`, `get_bool`, `get_str`, …)
сохранены. `get_str`, `get_string`, `get_bytes` — `unsafe`, потому что
разыменовывают указатели VM из обычного среза.

## Ошибки и паники

- Возвращайте `datacode_sdk::Error` через `require_*` или создавайте напрямую.
- В `dc_fn_ctx!` вызывайте `err.throw(ctx)`, чтобы сообщить типизированную
  ошибку VM.
- Паника в нативе перехватывается трамплином и превращается в
  `DatacodeError::Panic`; вызов возвращает `Null`. Не используйте паники как
  обычный управляющий поток.

## C

1. Подключите `include/datacode.h`.
2. Экспортируйте `datacode_module_entry`, возвращающий статический
   `DatacodeAbiModuleDescriptor`, **или** переходный `datacode_module` со
   статическим `DatacodeModule`.
3. Для callback-стиля вызывайте `register_native(ctx, "имя", func)` из
   `DatacodeModule.register_fn`.
4. Сигнатура нативной функции:

   ```c
   DatacodeValue your_fn(DatacodeVmContext *ctx,
                         const DatacodeValue *args,
                         size_t argc);
   ```

5. Соберите разделяемую библиотеку с выбранным символом входа.

C-заголовок проверяет раскладку значения статически. C-производитель обязан
выдавать ровно `0`/`1` для `bool` и только документированные `DatacodeValueTag`.

## Поиск библиотеки

VM ищет нативный модуль:

1. в **базовом пути** (обычно каталог скрипта);
2. в **текущем рабочем каталоге**.

Для `import hello_module` ожидается `libhello_module.dylib` (или `.so`).

**English:** [en/modules.md](../en/modules.md)

## Миграция со старого API SDK

| Было | Стало |
|---|---|
| `ModuleContext::new(ctx)` | `unsafe { ModuleContext::from_raw(ctx) }` → `Option<ModuleContext<'_>>` |
| `register_fn(&mut self, …)` | `register_fn(&self, …)` или `try_register_fn` |
| безопасные `get_str` / `get_string` / `get_bytes` | `unsafe`-функции; предпочтительно `Args::str` / `string` / `bytes` |
| `abi_str` навсегда утекал `CString` | копирует в thread-local арену с двумя поколениями |
| `DatacodeModule` / `DatacodeModuleLegacy` были `Send`/`Sync` | больше не `Send`/`Sync`; держите дескрипторы в потоке загрузки |
| C `DatacodeValue.tag` был `uint8_t` | тег теперь C enum (`DatacodeValueTag`, 4 байта); пересоберите C-модули с новым заголовком |
| MSRV был ниже | MSRV — Rust **1.82**, потому что точки входа используют `#[unsafe(no_mangle)]` |

Вызовы макросов `dc_fn!`/`dc_fn_args!`/`dc_fn_ctx!` и `define_module*!`
совместимы по исходному коду, кроме создания контекста и `unsafe` для чтения
сырых строк/байтов.
