//! Derive macros for descriptor validation and required-callback checks.
//!
//! `Validate` generates an inherent `validate(&self)` method from
//! `#[validate(...)]` container and field attributes. `Require` generates an
//! inherent `require(&self)` method from `#[require(...)]` container
//! attributes.

mod attr;
mod require;
mod types;
mod validate;

use proc_macro::TokenStream;

/// Derives an inherent `validate(&self)` method on named-field structs.
#[proc_macro_derive(Validate, attributes(validate))]
pub fn derive_validate(input: TokenStream) -> TokenStream {
    let input = match syn::parse2::<syn::DeriveInput>(input.into()) {
        Ok(input) => input,
        Err(error) => return error.to_compile_error().into(),
    };
    validate::ValidateDerive::new(input).expand().into()
}

/// Derives an inherent `require(&self)` method on named-field structs.
#[proc_macro_derive(Require, attributes(require))]
pub fn derive_require(input: TokenStream) -> TokenStream {
    let input = match syn::parse2::<syn::DeriveInput>(input.into()) {
        Ok(input) => input,
        Err(error) => return error.to_compile_error().into(),
    };
    require::RequireDerive::new(input).expand().into()
}
