use crate::{ContractId, PluginId, Str, Value, Version};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContractDescriptor {
    pub id: ContractId,
    pub methods: *const Str,
    pub methods_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginDescriptor {
    pub schema: Str,
    pub id: PluginId,
    pub version: Version,
    pub display_name: Str,
    pub description: Str,
    pub contracts: *const ContractDescriptor,
    pub contracts_len: usize,
    pub config_schema: *const Value,
}
