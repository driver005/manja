//! `Validate` derive implementation.

use proc_macro2::{Literal, Span, TokenStream};
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr};

use crate::attr::AttributeParser;
use crate::types::{RuleKind, ValidateConfig, ValidateRule};

/// Derive implementation for `#[derive(Validate)]`.
pub(crate) struct ValidateDerive {
    input: DeriveInput,
}

impl ValidateDerive {
    /// Creates the derive implementation from parsed input.
    pub(crate) fn new(input: DeriveInput) -> Self {
        Self { input }
    }

    /// Consumes the derive input; it owns only parsed syntax.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}

    /// Expands the derive into an inherent `validate` method.
    pub(crate) fn expand(self) -> TokenStream {
        self.try_expand()
            .unwrap_or_else(syn::Error::into_compile_error)
    }

    fn try_expand(&self) -> syn::Result<TokenStream> {
        let Data::Struct(data) = &self.input.data else {
            return Err(syn::Error::new_spanned(
                &self.input.ident,
                "Validate can only be derived for structs",
            ));
        };
        let Fields::Named(named) = &data.fields else {
            return Err(syn::Error::new_spanned(
                &self.input.ident,
                "Validate requires named fields",
            ));
        };
        let parser = AttributeParser::new();
        let mut config = ValidateConfig::new();
        for attr in &self.input.attrs {
            if attr.path().is_ident("validate") {
                parser.parse_validate_container(attr, &mut config)?;
            }
        }
        let mut rules = Vec::new();
        for field in &named.named {
            for attr in &field.attrs {
                if attr.path().is_ident("validate") {
                    parser.parse_validate_field(attr, field, &mut rules)?;
                }
            }
        }
        parser.destroy();
        let abi_mode = config.status.is_some() || rules.iter().any(|rule| rule.status.is_some());
        let error_type = config
            .error_type
            .clone()
            .unwrap_or_else(|| syn::parse_quote!(()));
        let mut checks = Vec::new();
        for rule in &rules {
            checks.push(self.rule_tokens(rule, &config, abi_mode)?);
        }
        let name = &self.input.ident;
        let (impl_generics, ty_generics, where_clause) = self.input.generics.split_for_impl();
        let doc = LitStr::new(
            "Validates copied field values of this descriptor.",
            Span::call_site(),
        );
        Ok(quote! {
            impl #impl_generics #name #ty_generics #where_clause {
                #[doc = #doc]
                pub fn validate(&self) -> Result<(), #error_type> {
                    #(#checks)*
                    Ok(())
                }
            }
        })
    }

    fn rule_tokens(
        &self,
        rule: &ValidateRule,
        config: &ValidateConfig,
        abi_mode: bool,
    ) -> syn::Result<TokenStream> {
        if matches!(rule.kind, RuleKind::Each) {
            let field = &rule.field;
            return Ok(quote! {
                for item in self.#field.iter() {
                    item.validate()?;
                }
            });
        }
        let condition = self.condition(rule);
        let message = self.message(rule);
        let error = if abi_mode {
            let error_path = config.error.as_ref().ok_or_else(|| {
                syn::Error::new_spanned(
                    &rule.field,
                    "ABI validate requires #[validate(error = \"...\")] on the struct",
                )
            })?;
            let status = rule
                .status
                .as_ref()
                .or(config.status.as_ref())
                .ok_or_else(|| {
                    syn::Error::new_spanned(
                        &rule.field,
                        "ABI validate requires a status expression",
                    )
                })?;
            let error_field = rule
                .error_field
                .clone()
                .unwrap_or_else(|| rule.field.to_string());
            let field_lit = LitStr::new(&error_field, Span::call_site());
            let call = quote! { #error_path(#field_lit, #message, #status) };
            if let Some(plugin) = &rule.plugin {
                quote! { #call.with_plugin(#plugin) }
            } else {
                call
            }
        } else {
            let error_path = config.error.as_ref().ok_or_else(|| {
                syn::Error::new_spanned(
                    &rule.field,
                    "validate requires #[validate(error = \"...\")] on the struct",
                )
            })?;
            quote! { #error_path(#message) }
        };
        Ok(quote! {
            if #condition {
                return Err(#error);
            }
        })
    }

    fn message(&self, rule: &ValidateRule) -> TokenStream {
        if let Some(message) = &rule.message {
            return quote! { String::from(#message) };
        }
        let field_name = rule.field.to_string();
        let field = &rule.field;
        match rule.kind {
            RuleKind::PluginId => {
                quote! { format!("invalid plugin id {:?}", self.#field) }
            }
            RuleKind::Semver => {
                quote! { format!("invalid plugin version {:?}", self.#field) }
            }
            RuleKind::NonEmpty | RuleKind::OptionalNonEmpty => {
                self.literal_message(format!("{field_name} must not be empty"))
            }
            RuleKind::Extensions => {
                self.literal_message(format!("{field_name} contains an invalid extension"))
            }
            RuleKind::NonEmptyItems => {
                self.literal_message(format!("{field_name} entries must not be empty"))
            }
            RuleKind::NonEmptyPairs => self.literal_message(format!(
                "{field_name} pairs must have non-empty open and close delimiters"
            )),
            RuleKind::Range => {
                let min = rule.min.unwrap_or_default();
                let max = rule.max.unwrap_or_default();
                self.literal_message(format!("{field_name} must be between {min} and {max}"))
            }
            RuleKind::Identifier | RuleKind::OptionalIdentifier => {
                self.literal_message(format!("invalid {field_name} identifier"))
            }
            RuleKind::OneOf => self.literal_message(format!("invalid {field_name} value")),
            RuleKind::Each => self.literal_message(format!("invalid {field_name}")),
        }
    }

    fn literal_message(&self, message: String) -> TokenStream {
        let literal = LitStr::new(&message, Span::call_site());
        quote! { String::from(#literal) }
    }

    fn condition(&self, rule: &ValidateRule) -> TokenStream {
        let field = &rule.field;
        let is_option = rule.is_option;
        match rule.kind {
            RuleKind::Identifier => {
                if is_option {
                    quote! {
                        match &self.#field {
                            Some(value) => {
                                !value.chars().next().is_some_and(|ch| {
                                    ch == '_' || ch.is_ascii_alphabetic()
                                }) || !value.chars().all(|ch| {
                                    ch == '_' || ch.is_ascii_alphanumeric()
                                })
                            }
                            None => true,
                        }
                    }
                } else {
                    quote! {
                        !self.#field.chars().next().is_some_and(|ch| {
                            ch == '_' || ch.is_ascii_alphabetic()
                        }) || !self.#field.chars().all(|ch| {
                            ch == '_' || ch.is_ascii_alphanumeric()
                        })
                    }
                }
            }
            RuleKind::OptionalIdentifier => {
                if is_option {
                    quote! {
                        match &self.#field {
                            Some(value) => {
                                !value.chars().next().is_some_and(|ch| {
                                    ch == '_' || ch.is_ascii_alphabetic()
                                }) || !value.chars().all(|ch| {
                                    ch == '_' || ch.is_ascii_alphanumeric()
                                })
                            }
                            None => false,
                        }
                    }
                } else {
                    quote! {
                        !self.#field.is_empty()
                            && (!self.#field.chars().next().is_some_and(|ch| {
                                ch == '_' || ch.is_ascii_alphabetic()
                            }) || !self.#field.chars().all(|ch| {
                                ch == '_' || ch.is_ascii_alphanumeric()
                            }))
                    }
                }
            }
            RuleKind::NonEmpty => {
                if is_option {
                    quote! {
                        match &self.#field {
                            Some(value) => value.is_empty(),
                            None => true,
                        }
                    }
                } else {
                    quote! { self.#field.is_empty() }
                }
            }
            RuleKind::OptionalNonEmpty => {
                if is_option {
                    quote! {
                        match &self.#field {
                            Some(value) => value.is_empty(),
                            None => false,
                        }
                    }
                } else {
                    quote! { self.#field.is_empty() }
                }
            }
            RuleKind::OneOf => {
                let values = &rule.one_of;
                if is_option {
                    quote! {
                        match &self.#field {
                            Some(value) => ![#(#values),*].contains(&value.as_str()),
                            None => false,
                        }
                    }
                } else {
                    quote! {
                        ![#(#values),*].contains(&self.#field.as_str())
                    }
                }
            }
            RuleKind::PluginId => {
                if is_option {
                    quote! {
                        match &self.#field {
                            Some(value) => !AbiConvert::valid_plugin_id(value),
                            None => true,
                        }
                    }
                } else {
                    quote! { !AbiConvert::valid_plugin_id(&self.#field) }
                }
            }
            RuleKind::Semver => {
                if is_option {
                    quote! {
                        match &self.#field {
                            Some(value) => !AbiConvert::valid_semver(value),
                            None => true,
                        }
                    }
                } else {
                    quote! { !AbiConvert::valid_semver(&self.#field) }
                }
            }
            RuleKind::Extensions => {
                quote! {
                    self.#field.iter().any(|value| {
                        value.is_empty() || value.starts_with('.') || value.contains('/')
                    })
                }
            }
            RuleKind::NonEmptyItems => {
                quote! {
                    self.#field.iter().any(|value| value.is_empty())
                }
            }
            RuleKind::NonEmptyPairs => {
                quote! {
                    self.#field.iter().any(|pair| {
                        pair.open.is_empty() || pair.close.is_empty()
                    })
                }
            }
            RuleKind::Range => {
                let min = Literal::i64_unsuffixed(rule.min.unwrap_or_default());
                let max = Literal::i64_unsuffixed(rule.max.unwrap_or_default());
                if is_option {
                    quote! {
                        match &self.#field {
                            Some(value) => !(#min..=#max).contains(value),
                            None => true,
                        }
                    }
                } else {
                    quote! { !(#min..=#max).contains(&self.#field) }
                }
            }
            RuleKind::Each => quote! { false },
        }
    }
}
