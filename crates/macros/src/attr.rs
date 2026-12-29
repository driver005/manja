//! Attribute parsing for the derive macros.

use quote::quote;
use syn::punctuated::Punctuated;
use syn::{Attribute, Expr, ExprLit, Field, Lit, LitStr, Meta, Token, Type};

use crate::types::{
    RequireConfig, RequireKind, RequireRule, RuleKind, ValidateConfig, ValidateRule,
};

/// Parses `#[validate(...)]` and `#[require(...)]` attributes into plain models.
pub(crate) struct AttributeParser;

impl AttributeParser {
    /// Creates the stateless attribute parser.
    pub(crate) fn new() -> Self {
        Self
    }

    /// Consumes the parser; it is stateless with no external resources.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}

    /// Parses one container-level `#[validate(...)]` attribute.
    pub(crate) fn parse_validate_container(
        &self,
        attr: &Attribute,
        config: &mut ValidateConfig,
    ) -> syn::Result<()> {
        let entries = self.parse_entries(attr)?;
        for meta in entries {
            let Meta::NameValue(named) = &meta else {
                return Err(syn::Error::new_spanned(
                    &meta,
                    "validate container attributes must use key = value syntax",
                ));
            };
            if named.path.is_ident("error") {
                config.error = Some(self.parse_path_value(&named.value, "error")?);
            } else if named.path.is_ident("status") {
                config.status = Some(self.parse_expr_value(&named.value, "status")?);
            } else if named.path.is_ident("error_type") {
                config.error_type = Some(self.parse_type_value(&named.value, "error_type")?);
            } else {
                return Err(syn::Error::new_spanned(
                    &named.path,
                    "unsupported validate container attribute",
                ));
            }
        }
        Ok(())
    }

    /// Parses one field-level `#[validate(...)]` attribute.
    pub(crate) fn parse_validate_field(
        &self,
        attr: &Attribute,
        field: &Field,
        rules: &mut Vec<ValidateRule>,
    ) -> syn::Result<()> {
        let field_ident = field
            .ident
            .clone()
            .ok_or_else(|| syn::Error::new_spanned(field, "validate requires named fields"))?;
        let mut kind = None;
        let mut error_field = None;
        let mut message = None;
        let mut plugin = None;
        let mut status = None;
        let mut min = None;
        let mut max = None;
        let mut one_of = Vec::new();
        let entries = self.parse_entries(attr)?;
        for meta in entries {
            match meta {
                Meta::Path(path) => {
                    let ident = path.get_ident().ok_or_else(|| {
                        syn::Error::new_spanned(&path, "validate rule must be one identifier")
                    })?;
                    if kind.is_some() {
                        return Err(syn::Error::new_spanned(
                            &path,
                            "validate attribute may declare only one rule",
                        ));
                    }
                    kind = Some(self.parse_rule_kind(ident)?);
                }
                Meta::NameValue(named) => {
                    if named.path.is_ident("field") {
                        error_field = Some(self.lit_str(&named.value, "field")?.value());
                    } else if named.path.is_ident("message") {
                        message = Some(self.lit_str(&named.value, "message")?.clone());
                    } else if named.path.is_ident("plugin") {
                        plugin = Some(self.parse_expr_value(&named.value, "plugin")?);
                    } else if named.path.is_ident("status") {
                        status = Some(self.parse_expr_value(&named.value, "status")?);
                    } else if named.path.is_ident("min") {
                        min = Some(self.int_value(&named.value, "min")?);
                    } else if named.path.is_ident("max") {
                        max = Some(self.int_value(&named.value, "max")?);
                    } else if named.path.is_ident("one_of") {
                        one_of = self.string_array(&named.value, "one_of")?;
                        match kind {
                            None => kind = Some(RuleKind::OneOf),
                            Some(RuleKind::OneOf) => {}
                            Some(_) => {
                                return Err(syn::Error::new_spanned(
                                    &named.path,
                                    "one_of cannot be combined with another rule",
                                ));
                            }
                        }
                    } else {
                        return Err(syn::Error::new_spanned(
                            &named.path,
                            "unsupported validate field option",
                        ));
                    }
                }
                other => {
                    return Err(syn::Error::new_spanned(
                        other,
                        "validate field entries must be a rule name or key = value",
                    ));
                }
            }
        }
        let kind = match kind {
            Some(kind) => kind,
            None if min.is_some() || max.is_some() => RuleKind::Range,
            None => {
                return Err(syn::Error::new_spanned(
                    attr,
                    "validate field attribute requires a rule name",
                ));
            }
        };
        if matches!(kind, RuleKind::Range) && (min.is_none() || max.is_none()) {
            return Err(syn::Error::new_spanned(
                attr,
                "range validation requires min and max",
            ));
        }
        if matches!(kind, RuleKind::OneOf) && one_of.is_empty() {
            return Err(syn::Error::new_spanned(
                attr,
                "one_of validation requires at least one value",
            ));
        }
        let is_option = self.field_is_option(field);
        let mut rule = ValidateRule::new(field_ident, is_option, kind);
        rule.error_field = error_field;
        rule.message = message;
        rule.plugin = plugin;
        rule.status = status;
        rule.min = min;
        rule.max = max;
        rule.one_of = one_of;
        rules.push(rule);
        Ok(())
    }

    /// Parses one struct-level `#[require(...)]` attribute into config or rule data.
    pub(crate) fn parse_require_struct(
        &self,
        attr: &Attribute,
        config: &mut RequireConfig,
        rules: &mut Vec<RequireRule>,
    ) -> syn::Result<()> {
        let entries: Vec<Meta> = self.parse_entries(attr)?.into_iter().collect();
        let is_rule = entries.iter().any(|meta| {
            matches!(
                meta,
                Meta::NameValue(named)
                    if named.path.is_ident("callback") || named.path.is_ident("grammar")
            )
        });
        if is_rule {
            rules.push(self.parse_require_rule(attr, entries)?);
            return Ok(());
        }
        for meta in entries {
            let Meta::NameValue(named) = &meta else {
                return Err(syn::Error::new_spanned(
                    &meta,
                    "require container attributes must use key = value syntax",
                ));
            };
            if named.path.is_ident("error") {
                config.error = Some(self.parse_path_value(&named.value, "error")?);
            } else if named.path.is_ident("status") {
                config.status = Some(self.parse_expr_value(&named.value, "status")?);
            } else if named.path.is_ident("error_type") {
                config.error_type = Some(self.parse_type_value(&named.value, "error_type")?);
            } else {
                return Err(syn::Error::new_spanned(
                    &named.path,
                    "unsupported require container attribute",
                ));
            }
        }
        Ok(())
    }

    fn parse_require_rule(&self, attr: &Attribute, entries: Vec<Meta>) -> syn::Result<RequireRule> {
        let mut kind = None;
        let mut raw_path = None;
        let mut label = None;
        let mut message = None;
        let mut plugin = None;
        for meta in entries {
            let Meta::NameValue(named) = &meta else {
                return Err(syn::Error::new_spanned(
                    &meta,
                    "require rule options must use key = value syntax",
                ));
            };
            if named.path.is_ident("callback") {
                if kind.is_some() {
                    return Err(syn::Error::new_spanned(
                        &named.path,
                        "require attribute may declare only one rule",
                    ));
                }
                kind = Some(RequireKind::Callback);
                raw_path = Some(self.lit_str(&named.value, "callback")?.value());
            } else if named.path.is_ident("grammar") {
                if kind.is_some() {
                    return Err(syn::Error::new_spanned(
                        &named.path,
                        "require attribute may declare only one rule",
                    ));
                }
                kind = Some(RequireKind::Grammar);
                raw_path = Some(self.lit_str(&named.value, "grammar")?.value());
            } else if named.path.is_ident("label") {
                label = Some(self.lit_str(&named.value, "label")?.value());
            } else if named.path.is_ident("message") {
                message = Some(self.lit_str(&named.value, "message")?.clone());
            } else if named.path.is_ident("plugin") {
                plugin = Some(self.parse_expr_value(&named.value, "plugin")?);
            } else {
                return Err(syn::Error::new_spanned(
                    &named.path,
                    "unsupported require rule option",
                ));
            }
        }
        let kind = kind.ok_or_else(|| {
            syn::Error::new_spanned(attr, "require rule requires callback or grammar")
        })?;
        let raw_path = raw_path.ok_or_else(|| {
            syn::Error::new_spanned(attr, "require rule requires a callback or grammar path")
        })?;
        let trimmed = raw_path.trim();
        let parsed = syn::parse_str::<Expr>(trimmed).map_err(|error| {
            syn::Error::new_spanned(attr, format!("invalid require path `{raw_path}`: {error}"))
        })?;
        let path = if trimmed.starts_with("self.") {
            parsed
        } else {
            syn::parse2::<Expr>(quote! { self.#parsed }).map_err(|error| {
                syn::Error::new_spanned(attr, format!("invalid require path `{raw_path}`: {error}"))
            })?
        };
        let label = label.unwrap_or_else(|| {
            trimmed
                .rsplit('.')
                .next()
                .unwrap_or(trimmed)
                .trim()
                .to_owned()
        });
        let mut rule = RequireRule::new(kind, path, label);
        rule.message = message;
        rule.plugin = plugin;
        Ok(rule)
    }

    fn parse_entries(&self, attr: &Attribute) -> syn::Result<Punctuated<Meta, Token![,]>> {
        attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
    }

    fn parse_rule_kind(&self, ident: &syn::Ident) -> syn::Result<RuleKind> {
        let kind = match ident.to_string().as_str() {
            "identifier" => RuleKind::Identifier,
            "optional_identifier" => RuleKind::OptionalIdentifier,
            "non_empty" => RuleKind::NonEmpty,
            "optional_non_empty" => RuleKind::OptionalNonEmpty,
            "one_of" => RuleKind::OneOf,
            "each" => RuleKind::Each,
            "plugin_id" => RuleKind::PluginId,
            "semver" => RuleKind::Semver,
            "extensions" => RuleKind::Extensions,
            "non_empty_items" => RuleKind::NonEmptyItems,
            "non_empty_pairs" => RuleKind::NonEmptyPairs,
            "range" => RuleKind::Range,
            other => {
                return Err(syn::Error::new_spanned(
                    ident,
                    format!("unsupported validate rule `{other}`"),
                ));
            }
        };
        Ok(kind)
    }

    fn lit_str<'a>(&self, expr: &'a Expr, name: &str) -> syn::Result<&'a LitStr> {
        let Expr::Lit(ExprLit {
            lit: Lit::Str(value),
            ..
        }) = expr
        else {
            return Err(syn::Error::new_spanned(
                expr,
                format!("{name} must be a string literal"),
            ));
        };
        Ok(value)
    }

    fn parse_path_value(&self, expr: &Expr, name: &str) -> syn::Result<syn::Path> {
        let literal = self.lit_str(expr, name)?;
        syn::parse_str::<syn::Path>(&literal.value()).map_err(|error| {
            syn::Error::new_spanned(
                literal,
                format!("invalid {name} path `{}`: {error}", literal.value()),
            )
        })
    }

    fn parse_expr_value(&self, expr: &Expr, name: &str) -> syn::Result<Expr> {
        let literal = self.lit_str(expr, name)?;
        syn::parse_str::<Expr>(&literal.value()).map_err(|error| {
            syn::Error::new_spanned(
                literal,
                format!("invalid {name} expression `{}`: {error}", literal.value()),
            )
        })
    }

    fn parse_type_value(&self, expr: &Expr, name: &str) -> syn::Result<Type> {
        let literal = self.lit_str(expr, name)?;
        syn::parse_str::<Type>(&literal.value()).map_err(|error| {
            syn::Error::new_spanned(
                literal,
                format!("invalid {name} type `{}`: {error}", literal.value()),
            )
        })
    }

    fn int_value(&self, expr: &Expr, name: &str) -> syn::Result<i64> {
        let Expr::Lit(ExprLit {
            lit: Lit::Int(value),
            ..
        }) = expr
        else {
            return Err(syn::Error::new_spanned(
                expr,
                format!("{name} must be an integer literal"),
            ));
        };
        value.base10_parse::<i64>().map_err(|error| {
            syn::Error::new_spanned(value, format!("invalid {name} integer: {error}"))
        })
    }

    fn string_array(&self, expr: &Expr, name: &str) -> syn::Result<Vec<LitStr>> {
        let Expr::Array(array) = expr else {
            return Err(syn::Error::new_spanned(
                expr,
                format!("{name} must be an array of string literals"),
            ));
        };
        let mut values = Vec::new();
        for element in &array.elems {
            let Expr::Lit(ExprLit {
                lit: Lit::Str(value),
                ..
            }) = element
            else {
                return Err(syn::Error::new_spanned(
                    element,
                    format!("{name} entries must be string literals"),
                ));
            };
            values.push(value.clone());
        }
        Ok(values)
    }

    fn field_is_option(&self, field: &Field) -> bool {
        matches!(
            &field.ty,
            Type::Path(path)
                if path.qself.is_none()
                    && path
                        .path
                        .segments
                        .last()
                        .is_some_and(|segment| segment.ident == "Option")
        )
    }
}
