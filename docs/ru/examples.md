# Примеры SDK

## hello_module (Rust)

Расположение: `examples/hello_module/`.

`cdylib`, демонстрирующий рекомендуемую регистрацию через callback. Экспортирует:

| Экспорт | Сигнатура | Поведение |
|---|---|---|
| `hello` | `&[AbiValue]` | возвращает `"Hello from DataCode SDK!"` |
| `add` | `Args<'_>` | возвращает сумму двух целых |
| `greet` | `Args<'_>` | возвращает `"Hello, <name>!"` |

`register` оборачивает контекст VM через unsafe `ModuleContext::from_raw` и
использует `dc_fn!` / `dc_fn_args!`. `define_module_current!` автоматически
объявляет minor ABI SDK.

Сборка:

```bash
cargo build --release --manifest-path examples/hello_module/Cargo.toml
# или
./tools/build_abi.sh examples/hello_module out
```

Результат: `examples/hello_module/target/release/libhello_module.dylib` (или
`.so`).

### Совместимость ABI с релизными VM

SDK сейчас объявляет **ABI 1.15**. Релизная DataCode VM v2.4.11 содержит
**ABI 1.9** и отклоняет модули с большим minor, поэтому обычная сборка примера
в неё не загрузится. Для тестов с v2.4.11 соберите совместимый вариант (те же
экспорты, объявленный minor 1.9):

```bash
cargo build --release --features abi-1-9 \
  --manifest-path examples/hello_module/Cargo.toml
```

VM, собранная против ABI 1.15 (текущий SDK), принимает обычную сборку.

Использование:

```dc
from hello_module import hello, add, greet

print(hello())             # Hello from DataCode SDK!
print(add(20, 22))         # 42
print(greet("DataCode"))   # Hello, DataCode!
```

Либо с пространством имён:

```dc
import hello_module

print(hello_module.add(20, 22))
```

## hello_world.dc

Импортирует `hello_module` и вызывает экспорты. Два способа запуска:

```bash
# 1. Указать библиотеку явно
datacode examples/hello_world.dc \
  --lib examples/hello_module/target/release/libhello_module.dylib

# 2. Положить библиотеку рядом со скриптом (или в рабочий каталог)
cp examples/hello_module/target/release/libhello_module.dylib examples/
datacode examples/hello_world.dc
```

`hello_world_minimal.dc` — вариант только с `import`; удобен, чтобы проверить
обнаружение модуля до вызова функций.

## math_module.dc

Заготовка под нативный модуль `math` с экспортами `add`, `mul` и т.д. В
`hello_module` уже показана реализация `add`; адаптируйте точку входа, когда
будете делать отдельный math-модуль.

## telegram_bot.dc

Заготовка под бота Telegram через нативный модуль. Реальная интеграция может
жить в `datacode_lib/gram_api` или отдельном ABI-модуле; файл задаёт ожидаемый
сценарий использования.

## Ручные обёртки

`.dc`-файл, реэкспортирующий или оборачивающий нативные функции, можно написать
вручную. `tools/gen_bindings.rs` — намеренная заглушка, для сборки модулей не
требуется.

**English:** [en/examples.md](../en/examples.md)
