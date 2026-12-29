//! Rust host/plugin glue emitter.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::error::GeneratorError;
use crate::schema::{AbiType, Schema};
use crate::support::RustSupport;
use crate::types::{CallbackDef, InterfaceCallback, InterfaceDef, StructDef};

/// Renders `crates/abi/src/glue.rs`.
pub struct GlueEmitter<'a> {
    schema: &'a Schema,
}

impl<'a> GlueEmitter<'a> {
    /// Creates a glue emitter.
    #[must_use]
    pub fn new(schema: &'a Schema) -> Self {
        Self { schema }
    }

    /// Consumes the emitter; it only borrows the schema and owns no external resources.
    #[allow(dead_code)]
    pub fn destroy(self) {}

    /// Renders the complete deterministic glue module and per-struct modules.
    pub fn render(&self) -> Result<Vec<(String, String)>, GeneratorError> {
        let root_path = self.schema.outputs.rust_glue.clone();
        let mut traits = Vec::new();
        let mut root_glues = Vec::new();
        let mut files = Vec::new();
        let mut modules = Vec::new();
        for (index, interface) in self.schema.interfaces.iter().enumerate() {
            traits.push(self.emit_trait(interface)?);
            let glue = self.emit_glue(interface)?;
            if index == 0 {
                root_glues.push(glue);
            } else {
                let module = RustSupport::file_stem(&interface.glue_name);
                let module_ident = format_ident!("{}", module);
                let module_file = format!("{module}.rs");
                let mut tokens = TokenStream::new();
                tokens.extend(quote! {
                    #[allow(unused_imports)]
                    use super::*;
                });
                tokens.extend(glue);
                files.push((
                    RustSupport::module_path(&root_path, false, &module),
                    RustSupport::finish(tokens)?,
                ));
                modules.push(quote! {
                    #[path = #module_file]
                    mod #module_ident;
                    pub use #module_ident::*;
                });
            }
        }
        let tokens = quote! {
            use std::ffi::c_void;
            use std::marker::PhantomData;
            use std::panic::{AssertUnwindSafe, catch_unwind};

            use crate::*;

            #(#modules)*

            #(#traits)*
            #(#root_glues)*
        };
        let mut result = vec![(root_path, RustSupport::finish(tokens)?)];
        result.extend(files);
        Ok(result)
    }

    fn emit_trait(&self, interface: &InterfaceDef) -> Result<TokenStream, GeneratorError> {
        let doc = RustSupport::doc(&interface.doc);
        let trait_name = format_ident!("{}", interface.trait_name);
        let mut methods = Vec::new();
        for mapping in &interface.callbacks {
            let callback = self.callback(&mapping.callback)?;
            let method_doc = RustSupport::doc(&mapping.doc);
            let method = format_ident!("{}", mapping.method);
            let mut params = Vec::new();
            for param in &callback.params {
                if param.context {
                    continue;
                }
                let name = format_ident!("{}", param.name);
                let ty = RustSupport::type_tokens(&AbiType::parse(&param.abi_type)?);
                params.push(quote! { #name: #ty });
            }
            let returns = if callback.returns == "void" {
                TokenStream::new()
            } else {
                let ty = RustSupport::type_tokens(&AbiType::parse(&callback.returns)?);
                quote! { -> #ty }
            };
            let args = if params.is_empty() {
                quote! { &self }
            } else {
                quote! { &self, #(#params),* }
            };
            methods.push(quote! {
                #method_doc
                fn #method(#args) #returns;
            });
        }
        Ok(quote! {
            #doc
            pub trait #trait_name {
                #(#methods)*
            }
        })
    }

    fn emit_glue(&self, interface: &InterfaceDef) -> Result<TokenStream, GeneratorError> {
        let struct_def = self.struct_def(&interface.struct_name)?;
        let struct_name = format_ident!("{}", interface.struct_name);
        let glue_name = format_ident!("{}", interface.glue_name);
        let trait_name = format_ident!("{}", interface.trait_name);

        let glue_doc = RustSupport::doc(&format!(
            "Generated glue builder for [`{}`] callbacks.",
            interface.struct_name
        ));
        let build_doc = RustSupport::doc(&format!(
            "Builds a filled [`{}`] dispatching callbacks to `H`.\n\n# Safety\n`context` must point to a live, aligned `H` for as long as any\ncallback in the returned table can be invoked. Callbacks take a\nshared reference to `H`, so `H` must use interior mutability and\nmust be `Sync` if the table is invoked from multiple threads.",
            interface.struct_name
        ));
        let with_handler_doc = RustSupport::doc(&format!(
            "Builds a filled [`{}`] from a pointer to an `H` handler.\n\n# Safety\n`handler` must satisfy the lifetime, alignment, and aliasing\nrequirements of [`Self::build`] for the returned table's lifetime.",
            interface.struct_name
        ));

        let mut fields = Vec::new();
        for field in &struct_def.fields {
            let field_name = format_ident!("{}", field.name);
            if field.name == "struct_size" {
                fields.push(quote! {
                    #field_name: std::mem::size_of::<#struct_name>() as u32,
                });
            } else if field.name == "abi_major" {
                fields.push(quote! { #field_name: PluginAbi::MAJOR, });
            } else if field.name == "abi_minor" {
                fields.push(quote! { #field_name: PluginAbi::MINOR, });
            } else if field.name == interface.context_field {
                fields.push(quote! { #field_name: context, });
            } else if self
                .schema
                .find_interface_callback(interface, &field.name)
                .is_some()
            {
                let trampoline = format_ident!("trampoline_{}", field.name);
                fields.push(quote! { #field_name: Some(Self::#trampoline), });
            } else {
                return Err(GeneratorError::output(format!(
                    "interface {} cannot fill field `{}` of {}",
                    interface.name, field.name, interface.struct_name
                )));
            }
        }

        let mut trampolines = Vec::new();
        for mapping in &interface.callbacks {
            trampolines.push(self.emit_trampoline(mapping)?);
        }

        let struct_keyword = syn::token::Struct::default();
        Ok(quote! {
            #glue_doc
            pub #struct_keyword #glue_name<H> {
                _handler: PhantomData<fn() -> H>,
            }

            impl<H: #trait_name> #glue_name<H> {
                #build_doc
                #[must_use]
                pub unsafe fn build(context: *mut c_void) -> #struct_name {
                    #struct_name {
                        #(#fields)*
                    }
                }

                #with_handler_doc
                #[must_use]
                pub unsafe fn with_handler(handler: *mut H) -> #struct_name {
                    unsafe { Self::build(handler.cast::<c_void>()) }
                }

                #(#trampolines)*
            }
        })
    }

    fn emit_trampoline(&self, mapping: &InterfaceCallback) -> Result<TokenStream, GeneratorError> {
        let callback = self.callback(&mapping.callback)?;
        let mut params = Vec::new();
        let mut context_name = None;
        for param in &callback.params {
            if param.context {
                context_name = Some(format_ident!("{}", param.name));
            }
            let name = format_ident!("{}", param.name);
            let ty = RustSupport::type_tokens(&AbiType::parse(&param.abi_type)?);
            params.push(quote! { #name: #ty });
        }
        let context_name = context_name.ok_or_else(|| {
            GeneratorError::schema(format!(
                "callback {} has no context parameter",
                callback.name
            ))
        })?;
        let returns = if callback.returns == "void" {
            TokenStream::new()
        } else {
            let ty = RustSupport::type_tokens(&AbiType::parse(&callback.returns)?);
            quote! { -> #ty }
        };
        let mut args = Vec::new();
        for param in &callback.params {
            if !param.context {
                args.push(format_ident!("{}", param.name));
            }
        }
        let method = format_ident!("{}", mapping.method);
        let call = quote! { handler.#method(#(#args),*) };
        let body = if callback.returns == "void" {
            quote! {
                if #context_name.is_null() {
                    return;
                }
                let handler = unsafe { &*#context_name.cast::<H>() };
                let _ = catch_unwind(AssertUnwindSafe(|| #call));
            }
        } else {
            quote! {
                if #context_name.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                let handler = unsafe { &*#context_name.cast::<H>() };
                match catch_unwind(AssertUnwindSafe(|| #call)) {
                    Ok(status) => status,
                    Err(_) => ManjaStatus::INTERNAL,
                }
            }
        };
        let trampoline = format_ident!("trampoline_{}", mapping.field);
        Ok(quote! {
            unsafe extern "C" fn #trampoline(#(#params),*) #returns {
                #body
            }
        })
    }

    fn callback(&self, name: &str) -> Result<&CallbackDef, GeneratorError> {
        self.schema
            .find_callback(name)
            .ok_or_else(|| GeneratorError::schema(format!("unknown callback `{name}`")))
    }

    fn struct_def(&self, name: &str) -> Result<&StructDef, GeneratorError> {
        self.schema
            .find_struct(name)
            .ok_or_else(|| GeneratorError::schema(format!("unknown struct `{name}`")))
    }
}
