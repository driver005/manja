//! Shared `quote`/`prettyplease` helpers for Rust emitters.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::LitByteStr;

use crate::error::GeneratorError;
use crate::schema::{AbiType, Schema};
use crate::types::Scalar;

/// Token construction and pretty-printing helpers shared by Rust emitters.
pub(crate) struct RustSupport;

impl RustSupport {
    /// Creates the stateless helper namespace value.
    #[allow(dead_code)]
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self
    }

    /// Consumes the helper value; it is stateless with no external resources.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}

    /// Returns the generated-file header comment.
    pub(crate) fn header() -> String {
        format!(
            "{} by wrapper from {} - do not edit.",
            Self::GENERATED_PREFIX,
            Schema::relative_schema_path()
        )
    }

    /// Converts a token stream to a `syn::File` and pretty-prints it.
    pub(crate) fn finish(tokens: TokenStream) -> Result<String, GeneratorError> {
        let file: syn::File = syn::parse2(tokens)
            .map_err(|error| GeneratorError::output(format!("generated Rust parse: {error}")))?;
        let mut output = String::new();
        output.push_str(&Self::header());
        output.push_str("\n\n");
        output.push_str(&prettyplease::unparse(&file));
        Ok(output)
    }

    /// Builds outer doc attributes for a documentation string.
    pub(crate) fn doc(text: &str) -> TokenStream {
        if text.is_empty() {
            return TokenStream::new();
        }
        let mut tokens = TokenStream::new();
        for line in text.split('\n') {
            let rendered = Self::doc_line(line);
            tokens.extend(quote! { #[doc = #rendered] });
        }
        tokens
    }

    /// Builds inner doc attributes for crate documentation lines.
    pub(crate) fn inner_doc(text: &str) -> TokenStream {
        let mut tokens = TokenStream::new();
        for line in text.split('\n') {
            let rendered = Self::doc_line(line);
            tokens.extend(quote! { #![doc = #rendered] });
        }
        tokens
    }

    fn doc_line(line: &str) -> String {
        if line.is_empty() {
            String::new()
        } else {
            format!(" {line}")
        }
    }

    /// Converts an ABI type expression into Rust type tokens.
    pub(crate) fn type_tokens(ty: &AbiType) -> TokenStream {
        match ty {
            AbiType::Void => quote! { () },
            AbiType::Scalar(Scalar::U8) => quote! { u8 },
            AbiType::Scalar(Scalar::I32) => quote! { i32 },
            AbiType::Scalar(Scalar::U32) => quote! { u32 },
            AbiType::Scalar(Scalar::U64) => quote! { u64 },
            AbiType::Scalar(Scalar::Usize) => quote! { usize },
            AbiType::Scalar(Scalar::CChar) => quote! { c_char },
            AbiType::Scalar(Scalar::CVoid) => quote! { c_void },
            AbiType::Pointer { mutable, target } => {
                let inner = Self::type_tokens(target);
                let span = Span::call_site();
                if *mutable {
                    quote_spanned! { span => *mut #inner }
                } else {
                    quote_spanned! { span => *const #inner }
                }
            }
            AbiType::Named(name) => {
                let ident = format_ident!("{}", name);
                quote! { #ident }
            }
        }
    }

    /// Builds an unsuffixed integer literal token stream.
    pub(crate) fn int_tokens(value: i64) -> TokenStream {
        let magnitude = proc_macro2::Literal::u64_unsuffixed(value.unsigned_abs());
        let span = Span::call_site();
        if value < 0 {
            quote_spanned! { span => -#magnitude }
        } else {
            quote_spanned! { span => #magnitude }
        }
    }

    /// Builds a byte-string literal token stream.
    pub(crate) fn byte_string_tokens(bytes: &[u8]) -> TokenStream {
        let literal = LitByteStr::new(bytes, Span::call_site());
        quote! { #literal }
    }

    /// Builds a `&'static [u8]` type token stream.
    pub(crate) fn static_bytes_type() -> TokenStream {
        quote! { &'static [u8] }
    }

    /// Builds a `&'static str` type token stream.
    pub(crate) fn static_str_type() -> TokenStream {
        quote! { &'static str }
    }
    /// Converts a Rust type name to a one-word file stem.
    pub(crate) fn file_stem(name: &str) -> String {
        match name {
            "HostGlue" => "host".to_owned(),
            "SyntaxServiceGlue" => "syntaxglue".to_owned(),
            other => other
                .chars()
                .filter(|ch| *ch != '_')
                .flat_map(char::to_lowercase)
                .collect(),
        }
    }

    /// Builds a child module file path next to or under a Rust output file.
    pub(crate) fn module_path(output_file: &str, nested: bool, module: &str) -> String {
        let path = std::path::Path::new(output_file);
        let directory = if nested {
            path.with_extension("")
        } else {
            path.parent().map_or_else(
                || std::path::PathBuf::from(""),
                |parent| parent.to_path_buf(),
            )
        };
        directory
            .join(format!("{module}.rs"))
            .to_string_lossy()
            .replace('\\', "/")
    }
}
