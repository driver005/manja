use tree_sitter::Language;

/// Resolves a `manja-languages` grammar key to an official tree-sitter grammar.
///
/// Each grammar crate is gated behind a matching Cargo feature (all enabled by
/// default). Unknown keys and disabled grammars return `None`; the caller turns
/// that into [`crate::SyntaxError::GrammarUnavailable`].
#[allow(unused_variables)]
pub fn language_for_grammar(key: &str) -> Option<Language> {
    match key {
        #[cfg(feature = "rust")]
        "rust" => Some(tree_sitter_rust::LANGUAGE.into()),
        #[cfg(feature = "json")]
        "json" => Some(tree_sitter_json::LANGUAGE.into()),
        #[cfg(feature = "markdown")]
        "markdown" => Some(tree_sitter_md::LANGUAGE.into()),
        #[cfg(feature = "markdown")]
        "markdown_inline" => Some(tree_sitter_md::INLINE_LANGUAGE.into()),
        #[cfg(feature = "toml")]
        "toml" => Some(tree_sitter_toml_ng::LANGUAGE.into()),
        #[cfg(feature = "typescript")]
        "typescript" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        #[cfg(feature = "typescript")]
        "tsx" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
        #[cfg(feature = "python")]
        "python" => Some(tree_sitter_python::LANGUAGE.into()),
        #[cfg(feature = "yaml")]
        "yaml" => Some(tree_sitter_yaml::LANGUAGE.into()),
        #[cfg(feature = "bash")]
        "bash" => Some(tree_sitter_bash::LANGUAGE.into()),
        #[cfg(feature = "javascript")]
        "javascript" => Some(tree_sitter_javascript::LANGUAGE.into()),
        #[cfg(feature = "css")]
        "css" => Some(tree_sitter_css::LANGUAGE.into()),
        #[cfg(feature = "html")]
        "html" => Some(tree_sitter_html::LANGUAGE.into()),
        _ => None,
    }
}

/// Returns the grammar key compiled into this build, used for diagnostics.
pub fn available_grammar_keys() -> &'static [&'static str] {
    &[
        #[cfg(feature = "rust")]
        "rust",
        #[cfg(feature = "json")]
        "json",
        #[cfg(feature = "markdown")]
        "markdown",
        #[cfg(feature = "markdown")]
        "markdown_inline",
        #[cfg(feature = "toml")]
        "toml",
        #[cfg(feature = "typescript")]
        "typescript",
        #[cfg(feature = "typescript")]
        "tsx",
        #[cfg(feature = "python")]
        "python",
        #[cfg(feature = "yaml")]
        "yaml",
        #[cfg(feature = "bash")]
        "bash",
        #[cfg(feature = "javascript")]
        "javascript",
        #[cfg(feature = "css")]
        "css",
        #[cfg(feature = "html")]
        "html",
    ]
}
