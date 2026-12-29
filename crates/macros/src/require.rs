//! `Require` derive implementation.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr};

use crate::attr::AttributeParser;
use crate::types::{RequireConfig, RequireKind, RequireRule};

/// Derive implementation for `#[derive(Require)]`.
pub(crate) struct RequireDerive {
    input: DeriveInput,
}

impl RequireDerive {
    /// Creates the derive implementation from parsed input.
    pub(crate) fn new(input: DeriveInput) -> Self {
        Self { input }
    }

    /// Consumes the derive input; it owns only parsed syntax.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}

    /// Expands the derive into an inherent `require` method.
    pub(crate) fn expand(self) -> TokenStream {
        self.try_expand()
            .unwrap_or_else(syn::Error::into_compile_error)
    }

    fn try_expand(&self) -> syn::Result<TokenStream> {
        let Data::Struct(data) = &self.input.data else {
            return Err(syn::Error::new_spanned(
                &self.input.ident,
                "Require can only be derived for structs",
            ));
        };
        if !matches!(data.fields, Fields::Named(_)) {
            return Err(syn::Error::new_spanned(
                &self.input.ident,
                "Require requires named fields",
            ));
        }
        let parser = AttributeParser::new();
        let mut config = RequireConfig::new();
        let mut rules = Vec::new();
        for attr in &self.input.attrs {
            if attr.path().is_ident("require") {
                parser.parse_require_struct(attr, &mut config, &mut rules)?;
            }
        }
        parser.destroy();
        let error_type = config
            .error_type
            .clone()
            .unwrap_or_else(|| syn::parse_quote!(()));
        let mut checks = Vec::new();
        for rule in &rules {
            checks.push(self.rule_tokens(rule, &config)?);
        }
        let name = &self.input.ident;
        let (impl_generics, ty_generics, where_clause) = self.input.generics.split_for_impl();
        let doc = LitStr::new(
            "Checks required callbacks of this descriptor.",
            Span::call_site(),
        );
        Ok(quote! {
            impl #impl_generics #name #ty_generics #where_clause {
                #[doc = #doc]
                pub fn require(&self) -> Result<(), #error_type> {
                    #(#checks)*
                    Ok(())
                }
            }
        })
    }

    fn rule_tokens(&self, rule: &RequireRule, config: &RequireConfig) -> syn::Result<TokenStream> {
        let error_path = config.error.as_ref().ok_or_else(|| {
            syn::Error::new_spanned(
                &rule.path,
                "require rules require #[require(error = \"...\")] on the struct",
            )
        })?;
        let status = config.status.as_ref().ok_or_else(|| {
            syn::Error::new_spanned(
                &rule.path,
                "require rules require #[require(status = \"...\")] on the struct",
            )
        })?;
        let label = LitStr::new(&rule.label, Span::call_site());
        let absent_message = rule.message.clone().unwrap_or_else(|| {
            LitStr::new(
                &format!("{} function pointer must not be null", rule.label),
                Span::call_site(),
            )
        });
        let absent_error = self.error_call(error_path, status, rule, &label, &absent_message);
        let path = &rule.path;
        match rule.kind {
            RequireKind::Callback => Ok(quote! {
                if #path.is_none() {
                    return Err(#absent_error);
                }
            }),
            RequireKind::Grammar => {
                let null_message = LitStr::new(
                    &format!("{} must return a non-null pointer", rule.label),
                    Span::call_site(),
                );
                let null_error = self.error_call(error_path, status, rule, &label, &null_message);
                Ok(quote! {
                    {
                        let Some(callback) = #path else {
                            return Err(#absent_error);
                        };
                        let grammar = unsafe { callback() };
                        if grammar.is_null() {
                            return Err(#null_error);
                        }
                    }
                })
            }
        }
    }

    fn error_call(
        &self,
        error_path: &syn::Path,
        status: &syn::Expr,
        rule: &RequireRule,
        label: &LitStr,
        message: &LitStr,
    ) -> TokenStream {
        let call = quote! { #error_path(#label, String::from(#message), #status) };
        if let Some(plugin) = &rule.plugin {
            quote! { #call.with_plugin(#plugin) }
        } else {
            call
        }
    }
}
