//! Rust descriptor conversion emitter.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::error::GeneratorError;
use crate::schema::{AbiType, Schema};
use crate::support::RustSupport;
use crate::types::{CallbackDef, FieldDef, InterfaceDef, RustFieldDef, RustStructDef, StructDef};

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
        let service_dispatch = self.emit_service_dispatch()?;
        Ok(quote! {
            use crate::*;
            use std::ffi::c_void;

            #error_impl
            #helpers
            #(#conversions)*
            #service_dispatch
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

    fn emit_service_dispatch(&self) -> Result<TokenStream, GeneratorError> {
        let mut impls = Vec::new();
        for interface in &self.schema.interfaces {
            if interface.call_enum.is_some() {
                impls.push(self.emit_service_impl(interface)?);
            }
        }
        Ok(quote! { #(#impls)* })
    }

    fn emit_service_impl(&self, interface: &InterfaceDef) -> Result<TokenStream, GeneratorError> {
        let call_enum = interface
            .call_enum
            .as_deref()
            .ok_or_else(|| GeneratorError::schema("service interface missing call_enum"))?;
        let reply_enum = interface
            .reply_enum
            .as_deref()
            .ok_or_else(|| GeneratorError::schema("service interface missing reply_enum"))?;
        let owned = self
            .schema
            .rust_structs
            .iter()
            .find(|item| item.source == interface.struct_name)
            .ok_or_else(|| {
                GeneratorError::schema(format!(
                    "service interface {} requires an owned rust struct",
                    interface.name
                ))
            })?;
        let owned_ident = format_ident!("{}", owned.name);
        let call_ident = format_ident!("{}", call_enum);
        let reply_ident = format_ident!("{}", reply_enum);
        let context_ident = format_ident!("{}", interface.context_field);
        let mut arms = Vec::new();
        for mapping in &interface.callbacks {
            let call = mapping
                .call
                .as_ref()
                .ok_or_else(|| GeneratorError::schema("service callback missing call metadata"))?;
            let callback = self.callback(&mapping.callback)?;
            let variant_ident = format_ident!("{}", call.variant);
            let reply_variant = format_ident!("{}", call.reply.variant);
            let field_ident = format_ident!("{}", mapping.field);
            let bindings: Vec<_> = call
                .args
                .iter()
                .map(|arg| format_ident!("{}", arg.field))
                .collect();
            let missing_branch = if call.missing.as_deref().unwrap_or("error") == "ok" {
                quote! { return Ok(#reply_ident::#reply_variant); }
            } else {
                quote! { return Err(ManjaStatus::INVALID_ARGUMENT); }
            };
            let mut setup = Vec::new();
            let mut capacity_ident = None;
            match call.reply.kind.as_str() {
                "done" => {}
                "out" => {
                    let param_name = call.reply.param.as_deref().ok_or_else(|| {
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
                                "service call `{}` missing out param `{param_name}`",
                                call.variant
                            ))
                        })?;
                    let AbiType::Pointer { target, .. } = AbiType::parse(&param.abi_type)? else {
                        return Err(GeneratorError::schema(format!(
                            "service call `{}` out param must be a pointer",
                            call.variant
                        )));
                    };
                    let ty = RustSupport::type_tokens(&target);
                    let initial = self.out_value_initial(&target)?;
                    setup.push(quote! {
                        let mut out_value: #ty = #initial;
                    });
                }
                "buffer" => {
                    let capacity_param = call.reply.capacity_param.as_deref().ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "service call `{}` buffer reply requires capacity_param",
                            call.variant
                        ))
                    })?;
                    let capacity_arg = call
                        .args
                        .iter()
                        .find(|arg| arg.param == capacity_param)
                        .ok_or_else(|| {
                            GeneratorError::schema(format!(
                                "service call `{}` capacity_param `{capacity_param}` must be an arg",
                                call.variant
                            ))
                        })?;
                    let capacity = format_ident!("{}", capacity_arg.field);
                    capacity_ident = Some(capacity.clone());
                    setup.push(quote! {
                        if #capacity > MAX_STRING_BYTES {
                            return Err(ManjaStatus::LIMIT);
                        }
                        let mut buffer = vec![0_u8; #capacity];
                        let mut written = 0_usize;
                    });
                }
                other => {
                    return Err(GeneratorError::schema(format!(
                        "service call `{}` has unknown reply kind `{other}`",
                        call.variant
                    )));
                }
            }
            let mut args = Vec::new();
            for param in &callback.params {
                if param.context {
                    args.push(quote! { self.#context_ident });
                    continue;
                }
                if call.host_param.as_deref() == Some(param.name.as_str()) {
                    args.push(quote! { host });
                    continue;
                }
                if call.reply.kind == "out"
                    && call.reply.param.as_deref() == Some(param.name.as_str())
                {
                    args.push(quote! { &mut out_value });
                    continue;
                }
                if call.reply.kind == "buffer" {
                    if call.reply.buffer_param.as_deref() == Some(param.name.as_str()) {
                        args.push(quote! { buffer.as_mut_ptr() });
                        continue;
                    }
                    if call.reply.written_param.as_deref() == Some(param.name.as_str()) {
                        args.push(quote! { &mut written });
                        continue;
                    }
                }
                let Some(arg) = call.args.iter().find(|arg| arg.param == param.name) else {
                    return Err(GeneratorError::schema(format!(
                        "service call `{}` does not map parameter `{}`",
                        call.variant, param.name
                    )));
                };
                let field = format_ident!("{}", arg.field);
                match arg.kind.as_str() {
                    "string" => args.push(quote! { ManjaString::from_text(&#field) }),
                    "copy" => args.push(quote! { #field }),
                    "ref" => args.push(quote! { &#field }),
                    other => {
                        return Err(GeneratorError::schema(format!(
                            "service call `{}` arg `{}` has unknown kind `{other}`",
                            call.variant, arg.param
                        )));
                    }
                }
            }
            let invoke = if callback.returns == "void" {
                quote! {
                    unsafe { callback(#(#args),*) };
                }
            } else {
                quote! {
                    let status = unsafe { callback(#(#args),*) };
                    if status != ManjaStatus::OK {
                        return Err(status);
                    }
                }
            };
            let reply_expr = match call.reply.kind.as_str() {
                "done" => quote! { Ok(#reply_ident::#reply_variant) },
                "out" => quote! { Ok(#reply_ident::#reply_variant(out_value)) },
                "buffer" => {
                    let capacity = capacity_ident.clone().ok_or_else(|| {
                        GeneratorError::schema("service buffer reply missing capacity field")
                    })?;
                    quote! {
                        let written = written.min(#capacity);
                        buffer.truncate(written);
                        Ok(#reply_ident::#reply_variant(buffer))
                    }
                }
                _ => TokenStream::new(),
            };
            arms.push(quote! {
                #call_ident::#variant_ident { #(#bindings),* } => {
                    let Some(callback) = self.#field_ident else {
                        #missing_branch
                    };
                    #(#setup)*
                    #invoke
                    #reply_expr
                }
            });
        }
        let compute_doc = RustSupport::doc(&format!(
            "Dispatches a typed call through the validated `{}` callbacks.",
            interface.struct_name
        ));
        let multiple = interface.multiple;
        Ok(quote! {
            impl ServiceVtable for #owned_ident {
                const MULTIPLE: bool = #multiple;
                type Call = #call_ident;
                type Reply = #reply_ident;

                #compute_doc
                unsafe fn compute(
                    &self,
                    host: *const ManjaHostApiV1,
                    call: Self::Call,
                ) -> Result<Self::Reply, i32> {
                    let _ = host;
                    match call {
                        #(#arms)*
                    }
                }
            }
        })
    }

    fn callback(&self, name: &str) -> Result<&CallbackDef, GeneratorError> {
        self.schema
            .find_callback(name)
            .ok_or_else(|| GeneratorError::schema(format!("unknown callback `{name}`")))
    }

    fn out_value_initial(&self, ty: &AbiType) -> Result<TokenStream, GeneratorError> {
        match ty {
            AbiType::Pointer { mutable: true, .. } => Ok(quote! { std::ptr::null_mut() }),
            AbiType::Pointer { mutable: false, .. } => Ok(quote! { std::ptr::null() }),
            AbiType::Named(name) => {
                let Some(alias) = self.schema.aliases.iter().find(|alias| alias.name == *name)
                else {
                    return Ok(quote! { 0 });
                };
                let inner = AbiType::parse(&alias.abi_type)?;
                self.out_value_initial(&inner)
            }
            _ => Ok(quote! { 0 }),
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
        let to_rust = self.emit_to_rust(item)?;
        let validated = if item.header {
            self.emit_copy_validated(item)
        } else {
            TokenStream::new()
        };
        let copy_methods = self.emit_copy_methods(item)?;
        Ok(quote! {
            impl #source_ident {
                #to_rust
                #validated
                #copy_methods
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
}
