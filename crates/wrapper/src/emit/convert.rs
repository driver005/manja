//! Rust descriptor conversion emitter.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::error::GeneratorError;
use crate::schema::{AbiType, Schema};
use crate::support::RustSupport;
use crate::types::{
    FieldDef, RustFieldDef, RustRequireDef, RustStructDef, RustValidateDef, StructDef,
};

/// Renders `crates/abi/src/convert.rs`.
pub struct ConvertEmitter<'a> {
    schema: &'a Schema,
}

impl<'a> ConvertEmitter<'a> {
    /// Creates a conversion emitter.
    #[must_use]
    pub fn new(schema: &'a Schema) -> Self {
        Self { schema }
    }

    /// Consumes the emitter; it only borrows the schema and owns no external resources.
    #[allow(dead_code)]
    pub fn destroy(self) {}

    /// Renders the complete deterministic conversion module.
    pub fn render(&self) -> Result<Vec<(String, String)>, GeneratorError> {
        let path = self.schema.outputs.rust_convert();
        let tokens = self.emit_module()?;
        Ok(vec![(path, RustSupport::finish(tokens)?)])
    }

    fn emit_module(&self) -> Result<TokenStream, GeneratorError> {
        let error_impl = self.emit_error_impl();
        let helpers = self.emit_convert_helpers();
        let mut conversions = Vec::new();
        for item in &self.schema.rust_structs {
            conversions.push(self.emit_struct_conversion(item)?);
        }
        Ok(quote! {
            use crate::*;
            use std::ffi::c_void;

            #error_impl
            #helpers
            #(#conversions)*
        })
    }

    fn emit_error_impl(&self) -> TokenStream {
        let status_doc =
            RustSupport::doc("Returns the C ABI status code matching this conversion error.");
        let with_plugin_doc = RustSupport::doc(
            "Attaches plugin context to an invalid-field error, preserving other variants.",
        );
        quote! {
            impl AbiError {
                #status_doc
                #[must_use]
                pub fn status(&self) -> i32 {
                    match self {
                        Self::Invalid { status, .. } => *status,
                        Self::Size { .. } | Self::Major { .. } | Self::Minor { .. } => {
                            ManjaStatus::ABI_MISMATCH
                        }
                    }
                }

                #with_plugin_doc
                #[must_use]
                pub fn with_plugin(self, plugin: impl Into<String>) -> Self {
                    match self {
                        Self::Invalid {
                            field,
                            message,
                            status,
                            ..
                        } => Self::Invalid {
                            plugin: Some(plugin.into()),
                            field,
                            message,
                            status,
                        },
                        other => other,
                    }
                }
            }
        }
    }

    fn emit_convert_helpers(&self) -> TokenStream {
        let struct_doc = RustSupport::doc(
            "Helper methods for converting borrowed C ABI descriptors into owned Rust data.",
        );
        let new_doc = RustSupport::doc("Creates the stateless conversion helper.");
        let destroy_doc =
            RustSupport::doc("Consumes the helper; it is stateless with no external resources.");
        let invalid_doc = RustSupport::doc("Builds an invalid-field error without plugin context.");
        let string_doc = RustSupport::doc(
            "Copies a borrowed ABI string into owned UTF-8 storage.\n\n# Safety\n`value` must describe a readable buffer for its declared length.",
        );
        let strings_doc = RustSupport::doc(
            "Copies a borrowed ABI string array into owned UTF-8 storage.\n\n# Safety\n`pointer` and `count` must describe a readable array of `ManjaString` values.",
        );
        let structs_doc = RustSupport::doc(
            "Copies a borrowed array of ABI structs through a per-item converter.\n\n# Safety\n`pointer` and `count` must describe a readable array of `T` values, and `converter` must uphold its own safety contract for each item.",
        );
        let plugin_id_doc =
            RustSupport::doc("Returns whether `value` is a valid non-empty plugin identifier.");
        let semver_doc =
            RustSupport::doc("Returns whether `value` is a valid plugin version string.");
        quote! {
            #struct_doc
            #[derive(Clone, Copy, Debug, Default)]
            pub struct AbiConvert;

            impl AbiConvert {
                #new_doc
                #[must_use]
                pub const fn new() -> Self {
                    Self
                }

                #destroy_doc
                pub fn destroy(self) {}

                #invalid_doc
                #[must_use]
                pub fn invalid(
                    field: &'static str,
                    message: impl Into<String>,
                    status: i32,
                ) -> AbiError {
                    AbiError::Invalid {
                        plugin: None,
                        field,
                        message: message.into(),
                        status,
                    }
                }

                #string_doc
                pub unsafe fn string(
                    field: &'static str,
                    value: ManjaString,
                ) -> Result<String, AbiError> {
                    if value.len == 0 {
                        return Ok(String::new());
                    }
                    if value.data.is_null() {
                        return Err(Self::invalid(
                            field,
                            format!(
                                "invalid UTF-8 or pointer (status {})",
                                ManjaStatus::INVALID_ARGUMENT
                            ),
                            ManjaStatus::INVALID_ARGUMENT,
                        ));
                    }
                    if value.len > MAX_STRING_BYTES {
                        return Err(Self::invalid(
                            field,
                            format!(
                                "invalid UTF-8 or pointer (status {})",
                                ManjaStatus::LIMIT
                            ),
                            ManjaStatus::LIMIT,
                        ));
                    }
                    let bytes = unsafe { std::slice::from_raw_parts(value.data.cast::<u8>(), value.len) };
                    match std::str::from_utf8(bytes) {
                        Ok(text) => Ok(text.to_owned()),
                        Err(_) => Err(Self::invalid(
                            field,
                            format!(
                                "invalid UTF-8 or pointer (status {})",
                                ManjaStatus::INVALID_ARGUMENT
                            ),
                            ManjaStatus::INVALID_ARGUMENT,
                        )),
                    }
                }

                #strings_doc
                pub unsafe fn strings(
                    field: &'static str,
                    pointer: *const ManjaString,
                    count: usize,
                ) -> Result<Vec<String>, AbiError> {
                    if count == 0 {
                        return Ok(Vec::new());
                    }
                    if pointer.is_null() {
                        return Err(Self::invalid(
                            field,
                            format!(
                                "invalid UTF-8 or pointer (status {})",
                                ManjaStatus::INVALID_ARGUMENT
                            ),
                            ManjaStatus::INVALID_ARGUMENT,
                        ));
                    }
                    if count > MAX_ARRAY_ITEMS {
                        return Err(Self::invalid(
                            field,
                            format!(
                                "invalid UTF-8 or pointer (status {})",
                                ManjaStatus::LIMIT
                            ),
                            ManjaStatus::LIMIT,
                        ));
                    }
                    let values = unsafe { std::slice::from_raw_parts(pointer, count) };
                    let mut output = Vec::with_capacity(count);
                    for value in values {
                        output.push(unsafe { Self::string(field, *value) }?);
                    }
                    Ok(output)
                }

                #structs_doc
                pub unsafe fn structs<T, R>(
                    field: &'static str,
                    pointer: *const T,
                    count: usize,
                    converter: impl Fn(&T) -> Result<R, AbiError>,
                ) -> Result<Vec<R>, AbiError> {
                    if count == 0 {
                        return Ok(Vec::new());
                    }
                    if pointer.is_null() {
                        return Err(Self::invalid(
                            field,
                            format!(
                                "invalid UTF-8 or pointer (status {})",
                                ManjaStatus::INVALID_ARGUMENT
                            ),
                            ManjaStatus::INVALID_ARGUMENT,
                        ));
                    }
                    if count > MAX_ARRAY_ITEMS {
                        return Err(Self::invalid(
                            field,
                            format!(
                                "invalid UTF-8 or pointer (status {})",
                                ManjaStatus::LIMIT
                            ),
                            ManjaStatus::LIMIT,
                        ));
                    }
                    let values = unsafe { std::slice::from_raw_parts(pointer, count) };
                    let mut output = Vec::with_capacity(count);
                    for value in values {
                        output.push(converter(value)?);
                    }
                    Ok(output)
                }

                #plugin_id_doc
                #[must_use]
                pub fn valid_plugin_id(value: &str) -> bool {
                    !value.is_empty()
                        && value
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
                }

                #semver_doc
                #[must_use]
                pub fn valid_semver(value: &str) -> bool {
                    let without_build = value.split('+').next().unwrap_or(value);
                    let core = without_build.split('-').next().unwrap_or(without_build);
                    let parts: Vec<&str> = core.split('.').collect();
                    if parts.len() != 3 {
                        return false;
                    }
                    if !parts.iter().all(|part| {
                        !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
                    }) {
                        return false;
                    }
                    if let Some((_, suffix)) = without_build.split_once('-') {
                        let pre = suffix.split('+').next().unwrap_or(suffix);
                        if pre.is_empty()
                            || !pre
                                .bytes()
                                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
                        {
                            return false;
                        }
                    }
                    if let Some((_, build)) = without_build.split_once('+')
                        && (build.is_empty()
                            || !build
                                .bytes()
                                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-'))
                    {
                        return false;
                    }
                    true
                }
            }
        }
    }

    fn emit_struct_conversion(&self, item: &RustStructDef) -> Result<TokenStream, GeneratorError> {
        if self.schema.find_struct(&item.source).is_none() {
            return Err(GeneratorError::schema(format!(
                "rust struct {} references unknown source struct `{}`",
                item.name, item.source
            )));
        }
        let source_ident = format_ident!("{}", item.source);
        let owned_ident = format_ident!("{}", item.name);
        let to_rust = self.emit_to_rust(item)?;
        let validated = if item.header {
            self.emit_copy_validated(item)
        } else {
            TokenStream::new()
        };
        let copy_methods = self.emit_copy_methods(item)?;
        let validate_require = self.emit_validate_require(item)?;
        Ok(quote! {
            impl #source_ident {
                #to_rust
                #validated
                #copy_methods
            }

            impl #owned_ident {
                #validate_require
            }
        })
    }

    fn emit_to_rust(&self, item: &RustStructDef) -> Result<TokenStream, GeneratorError> {
        let owned_ident = format_ident!("{}", item.name);
        let raw_ident = item
            .raw_field
            .as_deref()
            .map(|name| format_ident!("{}", name));
        let receiver = raw_ident.clone().unwrap_or_else(|| format_ident!("source"));
        let doc = if item.header {
            RustSupport::doc(&format!(
                "Copies and validates a borrowed [`{}`] descriptor into owned storage.\n\n# Safety\n`pointer` must be null or point to a readable descriptor that remains valid for the duration of this call.",
                item.source
            ))
        } else {
            RustSupport::doc(&format!(
                "Copies and validates this borrowed [`{}`] descriptor into owned storage.\n\n# Safety\nEvery borrowed pointer field must remain readable for the duration of this call.",
                item.source
            ))
        };
        let mut copy_lets = Vec::new();
        let mut inits = Vec::new();
        if let Some(raw) = &raw_ident {
            inits.push(quote! { #raw });
        }
        for field in &item.fields {
            let field_ident = format_ident!("{}", field.name);
            let method = format_ident!("copy_{}", field.name);
            let wrap = if let Some(context) = &item.context_field
                && context != &field.name
            {
                let context_ident = format_ident!("{}", context);
                quote! { .map_err(|error| error.with_plugin(#context_ident.clone())) }
            } else {
                TokenStream::new()
            };
            if item.header {
                copy_lets.push(quote! {
                    let #field_ident = unsafe { #receiver.#method() }#wrap?;
                });
            } else {
                copy_lets.push(quote! {
                    let #field_ident = unsafe { self.#method() }#wrap?;
                });
            }
            inits.push(quote! { #field_ident });
        }
        if item.header {
            Ok(quote! {
                #doc
                pub unsafe fn to_rust(pointer: *const Self) -> Result<#owned_ident, AbiError> {
                    let #receiver = unsafe { Self::copy_validated(pointer)? };
                    #(#copy_lets)*
                    let value = #owned_ident {
                        #(#inits),*
                    };
                    value.validate()?;
                    value.require()?;
                    Ok(value)
                }
            })
        } else {
            Ok(quote! {
                #doc
                pub unsafe fn to_rust(&self) -> Result<#owned_ident, AbiError> {
                    #(#copy_lets)*
                    let value = #owned_ident {
                        #(#inits),*
                    };
                    value.validate()?;
                    value.require()?;
                    Ok(value)
                }
            })
        }
    }

    fn emit_copy_validated(&self, item: &RustStructDef) -> TokenStream {
        let target = item.target.as_str();
        quote! {
            unsafe fn copy_validated(pointer: *const Self) -> Result<Self, AbiError> {
                if pointer.is_null() {
                    return Err(AbiError::Invalid {
                        plugin: None,
                        field: "descriptor",
                        message: format!("{} pointer must not be null", #target),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    });
                }
                let header = unsafe { &*pointer };
                let struct_size = header.struct_size;
                let abi_major = header.abi_major;
                let abi_minor = header.abi_minor;
                let expected = std::mem::size_of::<Self>() as u32;
                if struct_size != expected {
                    return Err(AbiError::Size {
                        target: #target,
                        expected,
                        found: struct_size,
                    });
                }
                if abi_major != PluginAbi::MAJOR {
                    return Err(AbiError::Major {
                        target: #target,
                        expected: PluginAbi::MAJOR,
                        found: abi_major,
                    });
                }
                if abi_minor > PluginAbi::MINOR {
                    return Err(AbiError::Minor {
                        target: #target,
                        expected: PluginAbi::MINOR,
                        found: abi_minor,
                    });
                }
                Ok(unsafe { std::ptr::read(pointer) })
            }
        }
    }

    fn emit_copy_methods(&self, item: &RustStructDef) -> Result<TokenStream, GeneratorError> {
        let mut methods = Vec::new();
        for field in &item.fields {
            let method = format_ident!("copy_{}", field.name);
            let return_type = self.rust_field_type(item, field)?;
            let from_ident = format_ident!("{}", field.from);
            let label = field.from.as_str();
            let body = match field.kind.as_str() {
                "string" => quote! {
                    unsafe { AbiConvert::string(#label, self.#from_ident) }
                },
                "strings" => {
                    let count = field.count.as_deref().ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "rust struct {} field `{}` kind strings requires count",
                            item.name, field.name
                        ))
                    })?;
                    let count_ident = format_ident!("{}", count);
                    quote! {
                        unsafe { AbiConvert::strings(#label, self.#from_ident, self.#count_ident) }
                    }
                }
                "structs" => {
                    let count = field.count.as_deref().ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "rust struct {} field `{}` kind structs requires count",
                            item.name, field.name
                        ))
                    })?;
                    let count_ident = format_ident!("{}", count);
                    let item_name = field.item.as_deref().ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "rust struct {} field `{}` kind structs requires item",
                            item.name, field.name
                        ))
                    })?;
                    let item_def = self.schema.find_rust_struct(item_name).ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "rust struct {} field `{}` references unknown rust struct `{item_name}`",
                            item.name, field.name
                        ))
                    })?;
                    let item_source = format_ident!("{}", item_def.source);
                    let converter = if item_def.header {
                        quote! {
                            |value| #item_source::to_rust(std::ptr::from_ref(value))
                        }
                    } else {
                        quote! {
                            |value| #item_source::to_rust(value)
                        }
                    };
                    quote! {
                        unsafe {
                            AbiConvert::structs(
                                #label,
                                self.#from_ident,
                                self.#count_ident,
                                #converter,
                            )
                        }
                    }
                }
                "copy" => quote! {
                    Ok(self.#from_ident)
                },
                other => {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` has unknown kind `{other}`",
                        item.name, field.name
                    )));
                }
            };
            let doc = RustSupport::doc(&format!(
                "Copies source field `{}` into owned `{}` storage.",
                field.from, field.name
            ));
            methods.push(quote! {
                #doc
                unsafe fn #method(&self) -> Result<#return_type, AbiError> {
                    #body
                }
            });
        }
        Ok(quote! { #(#methods)* })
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
                let source_field = self.source_field(source_def, item, field)?;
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

    fn source_field<'b>(
        &self,
        source_def: &'b StructDef,
        item: &RustStructDef,
        field: &RustFieldDef,
    ) -> Result<&'b FieldDef, GeneratorError> {
        source_def
            .fields
            .iter()
            .find(|candidate| candidate.name == field.from)
            .ok_or_else(|| {
                GeneratorError::schema(format!(
                    "rust struct {} field `{}` references missing source field `{}`",
                    item.name, field.name, field.from
                ))
            })
    }

    fn emit_validate_require(&self, item: &RustStructDef) -> Result<TokenStream, GeneratorError> {
        let validate_doc = RustSupport::doc("Validates copied field values of this descriptor.");
        let require_doc = RustSupport::doc("Checks required callbacks of this descriptor.");
        let mut checks = Vec::new();
        for rule in &item.validate {
            checks.push(self.emit_validate_rule(item, rule)?);
        }
        let mut requirements = Vec::new();
        for rule in &item.require {
            requirements.push(self.emit_require_rule(item, rule)?);
        }
        Ok(quote! {
            #validate_doc
            pub fn validate(&self) -> Result<(), AbiError> {
                #(#checks)*
                Ok(())
            }

            #require_doc
            pub fn require(&self) -> Result<(), AbiError> {
                #(#requirements)*
                Ok(())
            }
        })
    }

    fn emit_validate_rule(
        &self,
        item: &RustStructDef,
        rule: &RustValidateDef,
    ) -> Result<TokenStream, GeneratorError> {
        let field_ident = format_ident!("{}", rule.field);
        let condition = match rule.rule.as_str() {
            "plugin_id" => quote! { !AbiConvert::valid_plugin_id(&self.#field_ident) },
            "semver" => quote! { !AbiConvert::valid_semver(&self.#field_ident) },
            "non_empty" => quote! { self.#field_ident.is_empty() },
            "extensions" => quote! {
                self.#field_ident
                    .iter()
                    .any(|value| value.is_empty() || value.starts_with('.') || value.contains('/'))
            },
            "non_empty_items" => quote! {
                self.#field_ident.iter().any(String::is_empty)
            },
            "non_empty_pairs" => quote! {
                self.#field_ident
                    .iter()
                    .any(|pair| pair.open.is_empty() || pair.close.is_empty())
            },
            "range" => {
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
                let min = RustSupport::int_tokens(i64::from(min));
                let max = RustSupport::int_tokens(i64::from(max));
                quote! { !(#min..=#max).contains(&self.#field_ident) }
            }
            other => {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} has unknown validation rule `{other}`",
                    item.name
                )));
            }
        };
        let error_field = rule.error_field.as_deref().unwrap_or(rule.field.as_str());
        let message = self.validate_message(rule);
        let status = if let Some(status) = &rule.status {
            let status = format_ident!("{}", status);
            quote! { ManjaStatus::#status }
        } else {
            quote! { ManjaStatus::INVALID_ARGUMENT }
        };
        let error = quote! {
            AbiConvert::invalid(#error_field, #message, #status)
        };
        let error = self.attach_context(item, &rule.field, error);
        Ok(quote! {
            if #condition {
                return Err(#error);
            }
        })
    }

    fn validate_message(&self, rule: &RustValidateDef) -> TokenStream {
        if let Some(message) = &rule.message {
            return quote! { #message };
        }
        let field_ident = format_ident!("{}", rule.field);
        match rule.rule.as_str() {
            "plugin_id" => quote! { format!("invalid plugin id {:?}", self.#field_ident) },
            "semver" => quote! { format!("invalid plugin version {:?}", self.#field_ident) },
            "non_empty" => {
                let message = format!("{} must not be empty", rule.field);
                quote! { #message }
            }
            "extensions" => {
                let message = format!("{} contains an invalid extension", rule.field);
                quote! { #message }
            }
            "non_empty_items" => {
                let message = format!("{} entries must not be empty", rule.field);
                quote! { #message }
            }
            "non_empty_pairs" => {
                let message = format!(
                    "{} pairs must have non-empty open and close delimiters",
                    rule.field
                );
                quote! { #message }
            }
            "range" => {
                let min = rule.min.unwrap_or_default();
                let max = rule.max.unwrap_or_default();
                let message = format!("{} must be between {min} and {max}", rule.field);
                quote! { #message }
            }
            _ => {
                let message = format!("{} is invalid", rule.field);
                quote! { #message }
            }
        }
    }

    fn emit_require_rule(
        &self,
        item: &RustStructDef,
        rule: &RustRequireDef,
    ) -> Result<TokenStream, GeneratorError> {
        let field_ident = format_ident!("{}", rule.field);
        let path = if item.fields.iter().any(|field| field.name == rule.field) {
            quote! { self.#field_ident }
        } else {
            let raw_field = item.raw_field.as_deref().ok_or_else(|| {
                GeneratorError::schema(format!(
                    "rust struct {} require references missing owned field `{}`",
                    item.name, rule.field
                ))
            })?;
            let raw_ident = format_ident!("{}", raw_field);
            quote! { self.#raw_ident.#field_ident }
        };
        let label = rule.field.as_str();
        let absent_message = if let Some(message) = &rule.message {
            quote! { #message }
        } else {
            let message = format!("{} function pointer must not be null", rule.field);
            quote! { #message }
        };
        match rule.rule.as_str() {
            "callback" => {
                let error = quote! {
                    AbiConvert::invalid(#label, #absent_message, ManjaStatus::INVALID_ARGUMENT)
                };
                let error = self.attach_context(item, &rule.field, error);
                Ok(quote! {
                    if #path.is_none() {
                        return Err(#error);
                    }
                })
            }
            "grammar" => {
                let absent_error = quote! {
                    AbiConvert::invalid(#label, #absent_message, ManjaStatus::INVALID_ARGUMENT)
                };
                let absent_error = self.attach_context(item, &rule.field, absent_error);
                let null_message = format!("{} must return a non-null pointer", rule.field);
                let null_error = quote! {
                    AbiConvert::invalid(#label, #null_message, ManjaStatus::INVALID_ARGUMENT)
                };
                let null_error = self.attach_context(item, &rule.field, null_error);
                Ok(quote! {
                    let Some(callback) = #path else {
                        return Err(#absent_error);
                    };
                    let grammar = unsafe { callback() };
                    if grammar.is_null() {
                        return Err(#null_error);
                    }
                })
            }
            other => Err(GeneratorError::schema(format!(
                "rust struct {} has unknown require rule `{other}`",
                item.name
            ))),
        }
    }

    fn attach_context(&self, item: &RustStructDef, field: &str, error: TokenStream) -> TokenStream {
        let Some(context) = &item.context_field else {
            return error;
        };
        if field == context {
            return error;
        }
        let context_ident = format_ident!("{}", context);
        quote! { #error.with_plugin(self.#context_ident.clone()) }
    }
}
