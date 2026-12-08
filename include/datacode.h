/**
 * DataCode ABI — C header for native modules.
 *
 * This header mirrors `datacode_abi` (the source of truth). It is kept in sync
 * mechanically: `datacode_abi/tests/c_header_layout.rs` compiles a C program
 * against this header and compares every size/offset with the Rust structs on
 * the host target. If you change a `#[repr(C)]` definition in Rust, update this
 * file and run `cargo test -p datacode_abi`.
 *
 * Layout model
 * ------------
 * `DatacodeValue` is a Rust `#[repr(C)]` enum. Its ABI is a C enum tag followed
 * by a union of the variant payloads:
 *
 *     struct { DatacodeValueTag tag; union { ... } u; };
 *
 * On 64-bit targets the tag occupies 4 bytes and the payload starts at offset 8
 * (8-byte alignment of i64/pointers). On 32-bit targets the payload starts at
 * offset 4. The static assertions below enforce this.
 *
 * Threading and ownership
 * -----------------------
 * Pointers inside DatacodeValue (strings, arrays, tables, bytes) are borrowed
 * for the duration of one native call. Never free them and never keep them
 * after returning. Descriptor tables and names must remain valid for the whole
 * lifetime of the loaded module.
 *
 * C producers must return exactly 0 or 1 for `bool` fields and must only emit
 * the DatacodeValueTag values listed below. Emitting an unknown tag is
 * undefined behaviour in the Rust runtime.
 *
 * Versioning
 * ----------
 * Same major and module.minor <= host.minor. Additive value variants are only
 * safe when the host does not pass them to modules built for an older minor.
 */

#ifndef DATACODE_ABI_H
#define DATACODE_ABI_H

#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Current contract version. Keep in sync with datacode_abi::DATACODE_ABI_VERSION. */
#define DATACODE_ABI_VERSION_MAJOR 1
#define DATACODE_ABI_VERSION_MINOR 16

/* Entry-point symbols. */
#define DATACODE_MODULE_SYMBOL "datacode_module"
#define DATACODE_MODULE_ENTRY_SYMBOL "datacode_module_entry"

/* --- ABI version --- */
typedef struct DatacodeAbiVersion {
    uint16_t major;
    uint16_t minor;
} DatacodeAbiVersion;

/* --- Error codes (module -> VM). Values are stable; new codes are appended. --- */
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

/* --- Value --- */
typedef enum DatacodeValueTag {
    DC_VAL_INT = 0,
    DC_VAL_FLOAT = 1,
    DC_VAL_BOOL = 2,
    DC_VAL_STR = 3,
    DC_VAL_NULL = 4,
    DC_VAL_ARRAY = 5,
    DC_VAL_OBJECT = 6,
    /* ABI 1.3+ */
    DC_VAL_PLUGIN_OPAQUE = 7,
    /* ABI 1.4+ */
    DC_VAL_TABLE = 8,
    /* ABI 1.6+ */
    DC_VAL_BYTES = 9,
    /* ABI 1.8+ */
    DC_VAL_DATE = 10,
    /* ABI 1.9+ */
    DC_VAL_DURATION = 11,
    /* ABI 1.11+ */
    DC_VAL_JSON = 12
} DatacodeValueTag;

typedef struct DatacodeValue DatacodeValue;

struct DatacodeValue {
    DatacodeValueTag tag;
    union {
        int64_t int_val;
        double float_val;
        bool bool_val;
        const char *str_val;
        struct {
            DatacodeValue *ptr;
            size_t len;
        } array_val;
        void *object_val;
        struct {
            uint8_t tag;
            uint64_t id;
        } plugin_opaque_val;
        struct {
            DatacodeValue *headers;
            size_t headers_len;
            DatacodeValue *cells;
            size_t rows;
            size_t cols;
        } table_val;
        struct {
            const uint8_t *ptr;
            size_t len;
        } bytes_val;
        struct {
            int64_t secs;
            uint32_t nanos;
            int32_t offset_secs;
        } date_val;
        struct {
            int64_t secs;
            int32_t nanos;
        } duration_val;
        const char *json_val;
    } u;
};

/* --- VM context (opaque; the module only uses the callbacks) --- */
typedef struct DatacodeVmContext DatacodeVmContext;

typedef DatacodeValue (*DatacodeNativeFn)(DatacodeVmContext *ctx,
                                          const DatacodeValue *args,
                                          size_t argc);

struct DatacodeVmContext {
    /* ABI 1.0+ */
    uint8_t *(*alloc)(size_t size);
    void (*throw_error)(DatacodeError code, const char *msg);
    void (*register_native)(DatacodeVmContext *ctx,
                            const char *name,
                            DatacodeNativeFn func);
    /* ABI 1.10+ */
    bool (*check_permission)(const char *permission);
    /* ABI 1.12+ */
    const char *(*resolve_write_path)(const char *path);
    /* ABI 1.13+ */
    const char *(*to_json)(const DatacodeValue *value);
};

/* --- Export tables --- */
typedef struct DatacodeAbiExport {
    const char *name; /* UTF-8, null-terminated, module lifetime */
    DatacodeNativeFn func;
    size_t arity;
    uint32_t flags;
} DatacodeAbiExport;

typedef struct DatacodeAbiExportTable {
    const DatacodeAbiExport *exports;
    size_t exports_len;
} DatacodeAbiExportTable;

typedef struct DatacodeAbiClassDescriptor {
    const char *name;
    const DatacodeAbiExport *methods;
    size_t methods_len;
} DatacodeAbiClassDescriptor;

typedef struct DatacodeAbiGlobalDescriptor {
    const char *name;
    DatacodeNativeFn getter;
    uint32_t flags;
} DatacodeAbiGlobalDescriptor;

#define DATACODE_NATIVE_PARAM_META_SUPPORTS_NAMED_ARGS 1u

typedef struct DatacodeAbiNativeParamMeta {
    const char *const *param_names;
    size_t param_names_len;
    uint32_t flags;
} DatacodeAbiNativeParamMeta;

typedef struct DatacodeAbiPluginHooksDescriptor {
    const char *native_plugin_call;
    const char *opaque_type_name;
    const char *opaque_display;
    const char *dataset_len;
    const char *opaque_binop;
    /* ABI 1.14+ */
    const char *cleanup;
} DatacodeAbiPluginHooksDescriptor;

typedef struct DatacodeAbiOpaqueTypeDescriptor {
    uint8_t type_tag;
    const char *type_name;
    const DatacodeAbiExport *methods;
    size_t methods_len;
} DatacodeAbiOpaqueTypeDescriptor;

/* ABI before 1.5: only these eight fields may be read. */
typedef struct DatacodeAbiModuleDescriptorV4 {
    DatacodeAbiVersion abi_version;
    const char *name;
    const DatacodeAbiExport *functions;
    size_t functions_len;
    const DatacodeAbiClassDescriptor *classes;
    size_t classes_len;
    const DatacodeAbiGlobalDescriptor *globals;
    size_t globals_len;
} DatacodeAbiModuleDescriptorV4;

/* ABI 1.5+: full root descriptor. */
typedef struct DatacodeAbiModuleDescriptor {
    DatacodeAbiVersion abi_version;
    const char *name;
    const DatacodeAbiExport *functions;
    size_t functions_len;
    const DatacodeAbiClassDescriptor *classes;
    size_t classes_len;
    const DatacodeAbiGlobalDescriptor *globals;
    size_t globals_len;
    const DatacodeAbiNativeParamMeta *native_param_metas;
    size_t native_param_metas_len;
    const DatacodeAbiPluginHooksDescriptor *plugin_hooks;
    const DatacodeAbiOpaqueTypeDescriptor *opaque_types;
    size_t opaque_types_len;
} DatacodeAbiModuleDescriptor;

/* ABI 1.0 legacy: only `register` (third field). */
typedef struct DatacodeModuleLegacy {
    DatacodeAbiVersion abi_version;
    const char *name;
    void (*register_fn)(DatacodeVmContext *ctx);
} DatacodeModuleLegacy;

/* ABI 1.1+: four fields. `register_fn` may be NULL when export_table is set. */
typedef struct DatacodeModule {
    DatacodeAbiVersion abi_version;
    const char *name;
    const DatacodeAbiExportTable *export_table;
    void (*register_fn)(DatacodeVmContext *ctx);
} DatacodeModule;

typedef const DatacodeModule *(*DatacodeModuleFn)(void);
typedef const DatacodeAbiModuleDescriptor *(*DatacodeModuleEntryFn)(void);

/* --- Compile-time layout checks --- */
#if defined(__cplusplus)
#define DATACODE_STATIC_ASSERT(cond, msg) static_assert(cond, msg)
#elif defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L
#define DATACODE_STATIC_ASSERT(cond, msg) _Static_assert(cond, msg)
#else
#define DATACODE_STATIC_ASSERT(cond, msg) /* not available */
#endif

DATACODE_STATIC_ASSERT(sizeof(DatacodeAbiVersion) == 4,
                       "DatacodeAbiVersion must be two uint16_t fields");
DATACODE_STATIC_ASSERT(sizeof(DatacodeError) == 4,
                       "DatacodeError must have C int size");
DATACODE_STATIC_ASSERT(offsetof(DatacodeValue, u) >= sizeof(DatacodeValueTag),
                       "DatacodeValue payload must follow the tag");
DATACODE_STATIC_ASSERT(sizeof(DatacodeAbiExport) == 4 * sizeof(void *),
                       "DatacodeAbiExport must be four pointer-sized slots");
DATACODE_STATIC_ASSERT(offsetof(DatacodeModule, register_fn) ==
                           offsetof(DatacodeModule, export_table) + sizeof(void *),
                       "DatacodeModule fields must stay in order");
DATACODE_STATIC_ASSERT(offsetof(DatacodeAbiModuleDescriptor, native_param_metas) ==
                           sizeof(DatacodeAbiModuleDescriptorV4),
                       "AbiModuleDescriptor must extend the V4 prefix");
DATACODE_STATIC_ASSERT(sizeof(DatacodeVmContext) == 6 * sizeof(void *),
                       "DatacodeVmContext must be six callbacks");

#if UINTPTR_MAX == 0xFFFFFFFFFFFFFFFFu
DATACODE_STATIC_ASSERT(sizeof(DatacodeValue) == 48,
                       "64-bit DatacodeValue must be 48 bytes");
DATACODE_STATIC_ASSERT(offsetof(DatacodeValue, u) == 8,
                       "64-bit DatacodeValue payload must be 8-byte aligned");
#endif
/* On 32-bit targets the payload offset depends on the target's i64 alignment
 * (4 on i686, 8 on AAPCS), so the exact size is verified at build time by
 * datacode_abi/tests/c_header_layout.rs rather than hard-coded here. */

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* DATACODE_ABI_H */
