//! Rust contract crate emitter.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::error::GeneratorError;
use crate::schema::{AbiType, Schema};
use crate::support::RustSupport;
use crate::types::{
    CallbackDef, ConstantValue, FieldDef, InterfaceDef, ParamDef, RustFieldDef, RustRequireDef,
    RustStructDef, RustValidateDef, Scalar, StructDef,
};

/// Renders `crates/abi/src/lib.rs`, `types.rs`, and `consts.rs`.
pub struct RustEmitter<'a> {
    schema: &'a Schema,
    include_path: &'a str,
}

impl<'a> RustEmitter<'a> {
    /// Creates a Rust emitter.
    #[must_use]
    pub fn new(schema: &'a Schema, include_path: &'a str) -> Self {
        Self {
            schema,
            include_path,
        }
    }

    /// Consumes the emitter; it only borrows the schema and owns no external resources.
    #[allow(dead_code)]
    pub fn destroy(self) {}

    /// Renders the complete deterministic Rust library, type module, and constants module.
    pub fn render(&self) -> Result<Vec<(String, String)>, GeneratorError> {
        let lib_path = self.schema.outputs.rust_lib.clone();
        let types_path = self.schema.outputs.rust_types();
        let consts_path = self.schema.outputs.rust_consts();
        let crate_docs = RustSupport::inner_doc(
            "Rust definitions and glue for the Manja C plugin ABI.\n\nGenerated from `abi/plugin.v1.toml`. Keep C ABI names in their C\nspelling so bindings and `include/manja/plugin.h` compare directly.",
        );
        let types = self.emit_types()?;
        let constants = self.emit_consts()?;
        let helpers = self.emit_helpers()?;
        let descriptor_macro = self.emit_macro();
        let char_import = self
            .has_manja_string_helper()
            .then(|| quote! { use std::ffi::c_char; });

        let lib_tokens = quote! {
            #crate_docs
            #![allow(non_camel_case_types)]

            mod consts;
            mod convert;
            mod glue;
            mod service;
            mod types;
            pub use consts::*;
            pub use convert::*;
            pub use glue::*;
            pub use service::*;
            pub use types::*;

            #char_import

            #helpers
            #descriptor_macro
        };
        let types_tokens = quote! {
            #[allow(unused_imports)]
            use std::ffi::{c_char, c_void};
            #[allow(unused_imports)]
            use crate::AbiConvert;
            #[allow(unused_imports)]
            use macros::{Require, Validate};

            #types
        };
        let consts_import = if self.has_manja_string_helper() {
            quote! { use crate::{ManjaStatus, ManjaString, PluginAbi}; }
        } else {
            quote! { use crate::{ManjaStatus, PluginAbi}; }
        };
        let consts_tokens = quote! {
            #consts_import

            #constants
        };
        Ok(vec![
            (lib_path, RustSupport::finish(lib_tokens)?),
            (types_path, RustSupport::finish(types_tokens)?),
            (consts_path, RustSupport::finish(consts_tokens)?),
        ])
    }

    fn has_manja_string_helper(&self) -> bool {
        self.schema
            .structs
            .iter()
            .any(|item| item.helpers.iter().any(|helper| helper == "manja_string"))
    }

    fn emit_types(&self) -> Result<TokenStream, GeneratorError> {
        let abi_doc =
            RustSupport::doc("ABI-wide constants mirrored from `include/manja/plugin.h`.");
        let status_doc = RustSupport::doc("Status and error codes from `include/manja/plugin.h`.");
        let struct_keyword = syn::token::Struct::default();
        let mut tokens = quote! {
            #abi_doc
            pub #struct_keyword PluginAbi;

            #status_doc
            pub #struct_keyword ManjaStatus;
        };
        tokens.extend(self.emit_aliases()?);
        tokens.extend(self.emit_callbacks()?);
        for item in &self.schema.structs {
            tokens.extend(self.emit_struct(item)?);
        }
        tokens.extend(self.emit_abi_error());
        for item in &self.schema.rust_structs {
            tokens.extend(self.emit_rust_struct(item)?);
        }
        tokens.extend(self.emit_service_types()?);
        Ok(tokens)
    }

    fn emit_service_types(&self) -> Result<TokenStream, GeneratorError> {
        let service_interfaces: Vec<&InterfaceDef> = self
            .schema
            .interfaces
            .iter()
            .filter(|interface| interface.call_enum.is_some())
            .collect();
        if service_interfaces.is_empty() {
            return Ok(TokenStream::new());
        }
        let trait_doc = RustSupport::doc(
            "Generic plugin service client dispatch implemented by validated service vtables.",
        );
        let multiple_doc =
            RustSupport::doc("Whether multiple providers may be active simultaneously.");
        let call_doc = RustSupport::doc("Typed request enum dispatched by this service.");
        let reply_doc = RustSupport::doc("Typed reply returned by this service.");
        let compute_doc = RustSupport::doc(
            "Dispatches one typed call through the underlying C callback table.\n\n# Safety\nThe service vtable callbacks and `instance` context must remain valid for the duration of the call. Errors carry a `ManjaStatus` code (i32).",
        );
        let mut tokens = quote! {
            #trait_doc
            pub trait ServiceVtable {
                #multiple_doc
                const MULTIPLE: bool;
                #call_doc
                type Call;
                #reply_doc
                type Reply;

                #compute_doc
                unsafe fn compute(
                    &self,
                    host: *const ManjaHostApiV1,
                    call: Self::Call,
                ) -> Result<Self::Reply, i32>;
            }
        };
        for interface in service_interfaces {
            tokens.extend(self.emit_service_enums(interface)?);
        }
        Ok(tokens)
    }

    fn emit_service_enums(&self, interface: &InterfaceDef) -> Result<TokenStream, GeneratorError> {
        let call_enum = interface
            .call_enum
            .as_deref()
            .ok_or_else(|| GeneratorError::schema("service interface missing call_enum"))?;
        let reply_enum = interface
            .reply_enum
            .as_deref()
            .ok_or_else(|| GeneratorError::schema("service interface missing reply_enum"))?;
        let call_ident = format_ident!("{}", call_enum);
        let reply_ident = format_ident!("{}", reply_enum);
        let call_doc = RustSupport::doc(&format!(
            "Typed service call for [`{}`].",
            interface.struct_name
        ));
        let reply_doc = RustSupport::doc(&format!(
            "Typed service reply for [`{}`].",
            interface.struct_name
        ));

        let mut call_variants = Vec::new();
        let mut call_derives = [true, true, true, true, true];
        let mut reply_variants = Vec::new();
        let mut reply_derives = [true, true, true, true, true];
        let mut seen_replies: Vec<(String, String)> = Vec::new();
        for mapping in &interface.callbacks {
            let call = mapping
                .call
                .as_ref()
                .ok_or_else(|| GeneratorError::schema("service callback missing call metadata"))?;
            let callback = self.callback(&mapping.callback)?;
            let variant_doc = RustSupport::doc(&mapping.doc);
            let variant = format_ident!("{}", call.variant);
            let mut fields = Vec::new();
            let mut has_fields = false;
            for arg in &call.args {
                let param = callback
                    .params
                    .iter()
                    .find(|param| param.name == arg.param)
                    .ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "service call `{}` references missing param `{}`",
                            call.variant, arg.param
                        ))
                    })?;
                let field = format_ident!("{}", arg.field);
                let (ty, derive_ty) = self.call_field_type(param, &arg.kind)?;
                fields.push(quote! { #field: #ty, });
                if arg.kind == "string" {
                    call_derives[1] = false;
                } else if let Some(derive_ty) = derive_ty {
                    self.apply_abi_derives(&mut call_derives, &derive_ty)?;
                }
                has_fields = true;
            }
            if has_fields {
                call_variants.push(quote! {
                    #variant_doc
                    #variant { #(#fields)* },
                });
            } else {
                call_variants.push(quote! {
                    #variant_doc
                    #variant {},
                });
            }

            let reply = &call.reply;
            let already_seen = seen_replies
                .iter()
                .any(|(name, kind)| name == &reply.variant && kind == &reply.kind);
            if already_seen {
                continue;
            }
            seen_replies.push((reply.variant.clone(), reply.kind.clone()));
            let reply_variant = format_ident!("{}", reply.variant);
            match reply.kind.as_str() {
                "done" => {
                    reply_variants.push(quote! {
                        #variant_doc
                        #reply_variant,
                    });
                }
                "out" => {
                    let param_name = reply.param.as_deref().ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "service call `{}` out reply requires param",
                            call.variant
                        ))
                    })?;
                    let param = callback
                        .params
                        .iter()
                        .find(|param| param.name == param_name)
                        .ok_or_else(|| {
                            GeneratorError::schema(format!(
                                "service call `{}` references missing out param `{param_name}`",
                                call.variant
                            ))
                        })?;
                    let ty = AbiType::parse(&param.abi_type)?;
                    let AbiType::Pointer { target, .. } = ty else {
                        return Err(GeneratorError::schema(format!(
                            "service call `{}` out param must be a pointer",
                            call.variant
                        )));
                    };
                    let rust_ty = RustSupport::type_tokens(&target);
                    self.apply_abi_derives(&mut reply_derives, &target)?;
                    reply_variants.push(quote! {
                        #variant_doc
                        #reply_variant(#rust_ty),
                    });
                }
                "buffer" => {
                    reply_derives[1] = false;
                    reply_variants.push(quote! {
                        #variant_doc
                        #reply_variant(Vec<u8>),
                    });
                }
                other => {
                    return Err(GeneratorError::schema(format!(
                        "service call `{}` has unknown reply kind `{other}`",
                        call.variant
                    )));
                }
            }
        }
        let call_derives = Self::derive_tokens(&call_derives);
        let reply_derives = Self::derive_tokens(&reply_derives);
        Ok(quote! {
            #call_doc
            #call_derives
            pub enum #call_ident {
                #(#call_variants)*
            }

            #reply_doc
            #reply_derives
            pub enum #reply_ident {
                #(#reply_variants)*
            }
        })
    }

    fn call_field_type(
        &self,
        param: &ParamDef,
        kind: &str,
    ) -> Result<(TokenStream, Option<AbiType>), GeneratorError> {
        let ty = AbiType::parse(&param.abi_type)?;
        match kind {
            "string" => Ok((quote! { String }, None)),
            "copy" => {
                let tokens = RustSupport::type_tokens(&ty);
                Ok((tokens, Some(ty)))
            }
            "ref" => {
                let AbiType::Pointer { target, .. } = ty else {
                    return Err(GeneratorError::schema(format!(
                        "service arg `{}` kind ref requires a pointer",
                        param.name
                    )));
                };
                let tokens = RustSupport::type_tokens(&target);
                Ok((tokens, Some(*target)))
            }
            other => Err(GeneratorError::schema(format!(
                "service arg `{}` has unknown kind `{other}`",
                param.name
            ))),
        }
    }

    fn apply_abi_derives(
        &self,
        allowed: &mut [bool; 5],
        ty: &AbiType,
    ) -> Result<(), GeneratorError> {
        let derives = ["Clone", "Copy", "Debug", "Eq", "PartialEq"];
        for (index, derive) in derives.iter().enumerate() {
            if allowed[index] && !self.type_supports_derive(ty, derive)? {
                allowed[index] = false;
            }
        }
        Ok(())
    }

    fn type_supports_derive(&self, ty: &AbiType, derive: &str) -> Result<bool, GeneratorError> {
        match ty {
            AbiType::Void => Ok(false),
            AbiType::Scalar(Scalar::CVoid) => Ok(false),
            AbiType::Scalar(_) => Ok(true),
            AbiType::Pointer { .. } => Ok(matches!(
                derive,
                "Clone" | "Copy" | "Debug" | "Eq" | "PartialEq"
            )),
            AbiType::Named(name) => {
                if let Some(alias) = self.schema.aliases.iter().find(|alias| alias.name == *name) {
                    let inner = AbiType::parse(&alias.abi_type)?;
                    return self.type_supports_derive(&inner, derive);
                }
                let Some(item) = self.schema.find_struct(name) else {
                    return Ok(false);
                };
                Ok(item.rust_derives.iter().any(|item| item == derive))
            }
        }
    }

    fn derive_tokens(allowed: &[bool; 5]) -> TokenStream {
        let derives = ["Clone", "Copy", "Debug", "Eq", "PartialEq"];
        let names: Vec<_> = derives
            .iter()
            .zip(allowed.iter())
            .filter(|(_, allowed)| **allowed)
            .map(|(name, _)| format_ident!("{}", name))
            .collect();
        if names.is_empty() {
            TokenStream::new()
        } else {
            quote! { #[derive(#(#names),*)] }
        }
    }

    fn emit_abi_error(&self) -> TokenStream {
        let enum_doc = RustSupport::doc(
            "Descriptor conversion error preserving field, plugin context, and C ABI status.",
        );
        let invalid_doc = RustSupport::doc("Malformed field or invalid descriptor value.");
        let plugin_doc = RustSupport::doc("Plugin identifier context when known.");
        let field_doc = RustSupport::doc("Field or descriptor name that failed validation.");
        let message_doc = RustSupport::doc("Human-readable failure description.");
        let status_doc = RustSupport::doc("C ABI status code matching the failure.");
        let size_doc =
            RustSupport::doc("Descriptor struct size did not match the expected layout.");
        let major_doc = RustSupport::doc("Descriptor ABI major version mismatch.");
        let minor_doc = RustSupport::doc("Descriptor ABI minor version is newer than supported.");
        let target_doc = RustSupport::doc("Descriptor target label.");
        let expected_doc = RustSupport::doc("Expected value.");
        let found_doc = RustSupport::doc("Value supplied by the descriptor.");
        quote! {
            #enum_doc
            #[derive(Clone, Debug, PartialEq, Eq)]
            pub enum AbiError {
                #invalid_doc
                Invalid {
                    #plugin_doc
                    plugin: Option<String>,
                    #field_doc
                    field: &'static str,
                    #message_doc
                    message: String,
                    #status_doc
                    status: i32,
                },
                #size_doc
                Size {
                    #target_doc
                    target: &'static str,
                    #expected_doc
                    expected: u32,
                    #found_doc
                    found: u32,
                },
                #major_doc
                Major {
                    #target_doc
                    target: &'static str,
                    #expected_doc
                    expected: u32,
                    #found_doc
                    found: u32,
                },
                #minor_doc
                Minor {
                    #target_doc
                    target: &'static str,
                    #expected_doc
                    expected: u32,
                    #found_doc
                    found: u32,
                },
            }
        }
    }

    fn emit_rust_struct(&self, item: &RustStructDef) -> Result<TokenStream, GeneratorError> {
        let doc = RustSupport::doc(&item.doc);
        let name = format_ident!("{}", item.name);
        let mut derive_names: Vec<_> = item
            .derives
            .iter()
            .map(|derive| format_ident!("{}", derive))
            .collect();
        derive_names.push(format_ident!("Validate"));
        derive_names.push(format_ident!("Require"));
        let derives = quote! { #[derive(#(#derive_names),*)] };
        let validate_container = quote! {
            #[validate(
                error = "AbiConvert::invalid",
                status = "ManjaStatus::INVALID_ARGUMENT",
                error_type = "AbiError"
            )]
        };
        let require_container = quote! {
            #[require(
                error = "AbiConvert::invalid",
                status = "ManjaStatus::INVALID_ARGUMENT",
                error_type = "AbiError"
            )]
        };
        let mut require_attrs = Vec::new();
        for rule in &item.require {
            require_attrs.push(self.emit_require_attr(item, rule)?);
        }
        let mut fields = Vec::new();
        if let Some(raw_field) = &item.raw_field {
            let raw_ident = format_ident!("{}", raw_field);
            let source_ident = format_ident!("{}", item.source);
            let raw_doc = RustSupport::doc(&format!(
                "Raw `{}` descriptor copied from the plugin.",
                item.source
            ));
            fields.push(quote! { #raw_doc pub #raw_ident: #source_ident, });
        }
        for field in &item.fields {
            let field_doc = RustSupport::doc(&field.doc);
            let field_name = format_ident!("{}", field.name);
            let field_type = self.rust_field_type(item, field)?;
            let mut validate_attrs = Vec::new();
            for rule in &item.validate {
                if rule.field == field.name {
                    validate_attrs.push(self.emit_validate_attr(item, rule)?);
                }
            }
            fields.push(quote! {
                #field_doc
                #(#validate_attrs)*
                pub #field_name: #field_type,
            });
        }
        let struct_keyword = syn::token::Struct::default();
        Ok(quote! {
            #doc
            #derives
            #validate_container
            #require_container
            #(#require_attrs)*
            pub #struct_keyword #name {
                #(#fields)*
            }
        })
    }

    fn emit_validate_attr(
        &self,
        item: &RustStructDef,
        rule: &RustValidateDef,
    ) -> Result<TokenStream, GeneratorError> {
        let rule_ident = format_ident!("{}", rule.rule);
        let mut options = Vec::new();
        if let Some(error_field) = &rule.error_field {
            options.push(quote! { field = #error_field });
        }
        if let Some(message) = &rule.message {
            options.push(quote! { message = #message });
        }
        if let Some(status) = &rule.status {
            let status_path = format!("ManjaStatus::{status}");
            options.push(quote! { status = #status_path });
        }
        if rule.rule == "range" {
            let min = rule.min.ok_or_else(|| {
                GeneratorError::schema(format!(
                    "rust struct {} range validation on `{}` requires min",
                    item.name, rule.field
                ))
            })?;
            let max = rule.max.ok_or_else(|| {
                GeneratorError::schema(format!(
                    "rust struct {} range validation on `{}` requires max",
                    item.name, rule.field
                ))
            })?;
            let min = proc_macro2::Literal::u32_unsuffixed(min);
            let max = proc_macro2::Literal::u32_unsuffixed(max);
            options.push(quote! { min = #min });
            options.push(quote! { max = #max });
        }
        if let Some(context) = &item.context_field
            && context != &rule.field
        {
            let plugin = format!("self.{context}.clone()");
            options.push(quote! { plugin = #plugin });
        }
        if options.is_empty() {
            Ok(quote! { #[validate(#rule_ident)] })
        } else {
            Ok(quote! { #[validate(#rule_ident, #(#options),*)] })
        }
    }

    fn emit_require_attr(
        &self,
        item: &RustStructDef,
        rule: &RustRequireDef,
    ) -> Result<TokenStream, GeneratorError> {
        let path = if item.fields.iter().any(|field| field.name == rule.field) {
            format!("self.{}", rule.field)
        } else {
            let raw_field = item.raw_field.as_deref().ok_or_else(|| {
                GeneratorError::schema(format!(
                    "rust struct {} require references missing owned field `{}`",
                    item.name, rule.field
                ))
            })?;
            format!("self.{}.{}", raw_field, rule.field)
        };
        let rule_ident = match rule.rule.as_str() {
            "callback" => format_ident!("callback"),
            "grammar" => format_ident!("grammar"),
            other => {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} has unknown require rule `{other}`",
                    item.name
                )));
            }
        };
        let label = rule.field.clone();
        let mut options = vec![quote! { label = #label }];
        if let Some(message) = &rule.message {
            options.push(quote! { message = #message });
        }
        if let Some(context) = &item.context_field
            && context != &rule.field
        {
            let plugin = format!("self.{context}.clone()");
            options.push(quote! { plugin = #plugin });
        }
        Ok(quote! {
            #[require(#rule_ident = #path, #(#options),*)]
        })
    }

    fn rust_field_type(
        &self,
        item: &RustStructDef,
        field: &RustFieldDef,
    ) -> Result<TokenStream, GeneratorError> {
        match field.kind.as_str() {
            "string" => Ok(quote! { String }),
            "strings" => Ok(quote! { Vec<String> }),
            "structs" => {
                let item_name = field.item.as_deref().ok_or_else(|| {
                    GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind structs requires item",
                        item.name, field.name
                    ))
                })?;
                let item_ident = format_ident!("{}", item_name);
                Ok(quote! { Vec<#item_ident> })
            }
            "copy" => {
                let source_def = self.schema.find_struct(&item.source).ok_or_else(|| {
                    GeneratorError::schema(format!(
                        "rust struct {} references unknown source struct `{}`",
                        item.name, item.source
                    ))
                })?;
                let source_field = source_def
                    .fields
                    .iter()
                    .find(|candidate| candidate.name == field.from)
                    .ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "rust struct {} field `{}` references missing source field `{}`",
                            item.name, field.name, field.from
                        ))
                    })?;
                let ty = AbiType::parse(&source_field.abi_type)?;
                if let AbiType::Named(name) = &ty
                    && self.schema.find_callback(name).is_some()
                {
                    let name = format_ident!("{}", name);
                    return Ok(quote! { Option<#name> });
                }
                Ok(RustSupport::type_tokens(&ty))
            }
            other => Err(GeneratorError::schema(format!(
                "rust struct {} field `{}` has unknown kind `{other}`",
                item.name, field.name
            ))),
        }
    }

    fn emit_consts(&self) -> Result<TokenStream, GeneratorError> {
        let plugin_constants = self.emit_plugin_abi_constants()?;
        let statuses = self.emit_statuses();
        let limits = self.emit_limits();
        let empty_string = self.emit_empty_string();
        Ok(quote! {
            #plugin_constants

            impl ManjaStatus {
                #(#statuses)*
            }

            #limits
            #empty_string
        })
    }

    fn emit_plugin_abi_constants(&self) -> Result<TokenStream, GeneratorError> {
        let mut constants = Vec::new();
        for constant in &self.schema.constants {
            if constant.group != "PluginAbi" {
                continue;
            }
            let doc = RustSupport::doc(&constant.doc);
            let name = format_ident!("{}", constant.name);
            let item = match constant.kind.as_str() {
                "int" => {
                    let rust_type = constant
                        .rust_type
                        .clone()
                        .unwrap_or_else(|| "u32".to_owned());
                    let ty: syn::Type = syn::parse_str(&rust_type).map_err(|error| {
                        GeneratorError::output(format!(
                            "invalid Rust constant type `{rust_type}`: {error}"
                        ))
                    })?;
                    let value = match &constant.value {
                        Some(ConstantValue::Int(value)) => RustSupport::int_tokens(*value),
                        _ => RustSupport::int_tokens(0),
                    };
                    quote! { #doc pub const #name: #ty = #value; }
                }
                "bytes" => {
                    let ty = RustSupport::static_bytes_type();
                    let literal = match &constant.value {
                        Some(ConstantValue::Str(value)) => {
                            let mut bytes = value.as_bytes().to_vec();
                            bytes.push(0);
                            RustSupport::byte_string_tokens(&bytes)
                        }
                        _ => RustSupport::byte_string_tokens(&[]),
                    };
                    quote! { #doc pub const #name: #ty = #literal; }
                }
                "header_text" => {
                    let ty = RustSupport::static_str_type();
                    let path = self.include_path;
                    let value = quote! { include_str!(#path) };
                    quote! { #doc pub const #name: #ty = #value; }
                }
                _ => continue,
            };
            constants.push(item);
        }
        Ok(quote! {
            impl PluginAbi {
                #(#constants)*
            }
        })
    }

    fn emit_limits(&self) -> TokenStream {
        let string_doc =
            RustSupport::doc("Maximum number of bytes copied from one borrowed ABI string.");
        let array_doc =
            RustSupport::doc("Maximum number of entries copied from one borrowed ABI array.");
        quote! {
            #string_doc
            pub const MAX_STRING_BYTES: usize = 16 * 1024 * 1024;
            #array_doc
            pub const MAX_ARRAY_ITEMS: usize = 65_536;
        }
    }

    fn emit_empty_string(&self) -> TokenStream {
        if !self.has_manja_string_helper() {
            return TokenStream::new();
        }
        let doc = RustSupport::doc("A borrowed UTF-8 string with a NULL pointer and zero length.");
        quote! {
            #doc
            pub const EMPTY_STRING: ManjaString = ManjaString::empty();
        }
    }

    fn emit_statuses(&self) -> Vec<TokenStream> {
        self.schema
            .status_codes
            .iter()
            .map(|status| {
                let doc = RustSupport::doc(&status.doc);
                let name = format_ident!("{}", status.name);
                let value = RustSupport::int_tokens(i64::from(status.value));
                quote! { #doc pub const #name: i32 = #value; }
            })
            .collect()
    }

    fn emit_aliases(&self) -> Result<TokenStream, GeneratorError> {
        let mut aliases = Vec::new();
        for alias in &self.schema.aliases {
            let doc = RustSupport::doc(&alias.doc);
            let name = format_ident!("{}", alias.name);
            let ty = AbiType::parse(&alias.abi_type)?;
            let ty = RustSupport::type_tokens(&ty);
            aliases.push(quote! { #doc pub type #name = #ty; });
        }
        Ok(quote! { #(#aliases)* })
    }

    fn emit_callbacks(&self) -> Result<TokenStream, GeneratorError> {
        let mut callbacks = Vec::new();
        for callback in &self.schema.callbacks {
            callbacks.push(self.emit_callback(callback)?);
        }
        Ok(quote! { #(#callbacks)* })
    }

    fn emit_callback(&self, callback: &CallbackDef) -> Result<TokenStream, GeneratorError> {
        let doc = RustSupport::doc(&callback.doc);
        let mut params = Vec::new();
        for param in &callback.params {
            let name = format_ident!("{}", param.name);
            let ty = AbiType::parse(&param.abi_type)?;
            let ty = RustSupport::type_tokens(&ty);
            params.push(quote! { #name: #ty });
        }
        let returns = if callback.returns == "void" {
            TokenStream::new()
        } else {
            let ty = AbiType::parse(&callback.returns)?;
            let ty = RustSupport::type_tokens(&ty);
            quote! { -> #ty }
        };
        let name = format_ident!("{}", callback.name);
        Ok(quote! {
            #doc
            pub type #name = unsafe extern "C" fn(#(#params),*) #returns;
        })
    }

    fn emit_struct(&self, item: &StructDef) -> Result<TokenStream, GeneratorError> {
        let doc = RustSupport::doc(&item.doc);
        let name = format_ident!("{}", item.name);
        let derives = if item.rust_derives.is_empty() {
            TokenStream::new()
        } else {
            let derives = item
                .rust_derives
                .iter()
                .map(|derive| format_ident!("{}", derive));
            quote! { #[derive(#(#derives),*)] }
        };
        let mut fields = Vec::new();
        for field in &item.fields {
            let field_doc = RustSupport::doc(&field.doc);
            let field_name = format_ident!("{}", field.name);
            let field_type = self.field_rust_type(field)?;
            fields.push(quote! { #field_doc pub #field_name: #field_type, });
        }
        let struct_keyword = syn::token::Struct::default();
        Ok(quote! {
            #doc
            #[repr(C)]
            #derives
            pub #struct_keyword #name {
                #(#fields)*
            }
        })
    }

    fn field_rust_type(&self, field: &FieldDef) -> Result<TokenStream, GeneratorError> {
        let ty = AbiType::parse(&field.abi_type)?;
        if let AbiType::Named(name) = &ty
            && self.schema.find_callback(name).is_some()
        {
            let name = format_ident!("{}", name);
            return Ok(quote! { Option<#name> });
        }
        Ok(RustSupport::type_tokens(&ty))
    }

    fn emit_helpers(&self) -> Result<TokenStream, GeneratorError> {
        let mut tokens = TokenStream::new();
        for item in &self.schema.structs {
            tokens.extend(self.emit_struct_helpers(item)?);
        }
        Ok(tokens)
    }

    fn emit_struct_helpers(&self, item: &StructDef) -> Result<TokenStream, GeneratorError> {
        let mut tokens = TokenStream::new();
        if item.helpers.iter().any(|helper| helper == "manja_string") {
            tokens.extend(self.manja_string_tokens());
        }
        let has_empty = item.helpers.iter().any(|helper| helper == "empty");
        let has_range_new = item.helpers.iter().any(|helper| helper == "byte_range_new");
        let has_plugin_new = item
            .helpers
            .iter()
            .any(|helper| helper == "plugin_descriptor_new");
        if !(has_empty || has_range_new || has_plugin_new) {
            return Ok(tokens);
        }

        let mut methods = Vec::new();
        if has_range_new {
            let doc = RustSupport::doc("Creates a half-open byte range.");
            methods.push(quote! {
                #doc
                #[must_use]
                pub const fn new(start: u64, end: u64) -> Self {
                    Self { start, end }
                }
            });
        }
        if has_empty {
            let doc = RustSupport::doc(
                "Empty descriptor/value with the current struct size and ABI version.",
            );
            let mut fields = Vec::new();
            for field in &item.fields {
                let name = format_ident!("{}", field.name);
                let value = self.field_default(field)?;
                fields.push(quote! { #name: #value, });
            }
            methods.push(quote! {
                #doc
                #[must_use]
                pub const fn empty() -> Self {
                    Self {
                        #(#fields)*
                    }
                }
            });
        }
        if has_plugin_new {
            let doc = RustSupport::doc(
                "Builds a plugin descriptor with the current struct size and ABI version.",
            );
            methods.push(quote! {
                #doc
                #[must_use]
                pub const fn new(
                    plugin_id: ManjaString,
                    version: ManjaString,
                    activate: Option<ManjaPluginActivateFn>,
                    deactivate: Option<ManjaPluginDeactivateFn>,
                ) -> Self {
                    let mut value = Self::empty();
                    value.plugin_id = plugin_id;
                    value.version = version;
                    value.activate = activate;
                    value.deactivate = deactivate;
                    value
                }
            });
        }

        let name = format_ident!("{}", item.name);
        tokens.extend(quote! {
            impl #name {
                #(#methods)*
            }
        });
        Ok(tokens)
    }

    fn field_default(&self, field: &FieldDef) -> Result<TokenStream, GeneratorError> {
        match field.name.as_str() {
            "struct_size" => return Ok(quote! { std::mem::size_of::<Self>() as u32 }),
            "abi_major" => return Ok(quote! { PluginAbi::MAJOR }),
            "abi_minor" => return Ok(quote! { PluginAbi::MINOR }),
            "grammar_abi_version" => return Ok(quote! { PluginAbi::GRAMMAR_ABI_VERSION }),
            _ => {}
        }
        let ty = AbiType::parse(&field.abi_type)?;
        let value = match ty {
            AbiType::Pointer { mutable: true, .. } => quote! { std::ptr::null_mut() },
            AbiType::Pointer { mutable: false, .. } => quote! { std::ptr::null() },
            AbiType::Named(name) if name == "ManjaString" => quote! { EMPTY_STRING },
            AbiType::Named(name) if self.schema.find_callback(&name).is_some() => quote! { None },
            AbiType::Scalar(_) => quote! { 0 },
            other => {
                return Err(GeneratorError::schema(format!(
                    "struct {} field `{}` has no default for empty(): {other:?}",
                    field.name, field.name
                )));
            }
        };
        Ok(value)
    }

    fn callback(&self, name: &str) -> Result<&CallbackDef, GeneratorError> {
        self.schema
            .find_callback(name)
            .ok_or_else(|| GeneratorError::schema(format!("unknown callback `{name}`")))
    }

    fn manja_string_tokens(&self) -> TokenStream {
        let empty_doc = RustSupport::doc("Empty borrowed string.");
        let from_text_doc =
            RustSupport::doc("Borrows bytes from a Rust string for the duration of an FFI call.");
        let from_bytes_doc = RustSupport::doc("Borrows raw bytes for the duration of an FFI call.");
        let as_bytes_doc = RustSupport::doc(
            "Returns the borrowed byte slice. A null pointer with nonzero length is\ntreated as empty; callers validate descriptors before trusting them.",
        );
        let to_str_doc = RustSupport::doc("Returns borrowed UTF-8 when the bytes are valid UTF-8.");
        quote! {
            impl ManjaString {
                #empty_doc
                #[must_use]
                pub const fn empty() -> Self {
                    Self {
                        data: std::ptr::null(),
                        len: 0,
                    }
                }

                #from_text_doc
                #[must_use]
                pub fn from_text(value: &str) -> Self {
                    Self {
                        data: value.as_ptr().cast::<c_char>(),
                        len: value.len(),
                    }
                }

                #from_bytes_doc
                #[must_use]
                pub const fn from_bytes(value: &[u8]) -> Self {
                    Self {
                        data: value.as_ptr().cast::<c_char>(),
                        len: value.len(),
                    }
                }

                #as_bytes_doc
                #[must_use]
                pub fn as_bytes(&self) -> &[u8] {
                    if self.len == 0 || self.data.is_null() {
                        return &[];
                    }
                    // SAFETY: callers of the C ABI guarantee a valid pointer and length for
                    // the duration of the call; these helpers only borrow caller data.
                    unsafe { std::slice::from_raw_parts(self.data.cast::<u8>(), self.len) }
                }

                #to_str_doc
                #[must_use]
                pub fn to_str(&self) -> Option<&str> {
                    std::str::from_utf8(self.as_bytes()).ok()
                }
            }
        }
    }

    fn emit_macro(&self) -> TokenStream {
        let doc = RustSupport::doc(
            "Emits the canonical `manja_plugin_descriptor_v1` C ABI export.\n\nThe supplied path must name a function returning either\n`&'static ManjaPluginDescriptorV1` or `*const ManjaPluginDescriptorV1`.",
        );
        quote! {
            #doc
            #[macro_export]
            macro_rules! export_plugin_descriptor {
                ($descriptor:path) => {
                    #[unsafe(no_mangle)]
                    pub unsafe extern "C" fn manja_plugin_descriptor_v1()
                        -> *const $crate::ManjaPluginDescriptorV1
                    {
                        let descriptor = $descriptor();
                        descriptor as *const $crate::ManjaPluginDescriptorV1
                    }
                };
            }
        }
    }
}
