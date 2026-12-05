//! Re-export of [`datacode_abi`] for plugin authors.
//!
//! This module is the SDK-facing view of the ABI. See the `datacode_abi` crate
//! documentation for the layout and ownership contracts.

pub use datacode_abi::{
    abi_compatible, check_compatibility, AbiClassDescriptor, AbiCompatibilityError, AbiExport,
    AbiExportTable, AbiGlobalDescriptor, AbiModuleDescriptor, AbiModuleDescriptorV4,
    AbiNativeParamMeta, AbiOpaqueTypeDescriptor, AbiPluginHooksDescriptor, AbiValue, AbiVersion,
    DatacodeError, DatacodeModule, DatacodeModuleEntryFn, DatacodeModuleFn, DatacodeModuleLegacy,
    NativeAbiFn, NativeHandle, VmContext, DATACODE_ABI_MAJOR, DATACODE_ABI_MINOR,
    DATACODE_ABI_VERSION, DATACODE_MODULE_ENTRY_SYMBOL, DATACODE_MODULE_SYMBOL,
};
