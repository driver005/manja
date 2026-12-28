use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use manja_languages::{LanguageDefinition, QuerySource, builtin_registry};
use tree_sitter::{Language, Query, QueryError};
use tree_sitter_highlight::HighlightConfiguration;

use crate::SyntaxError;
use crate::grammar::language_for_grammar;

/// Canonical semantic highlight names recognized by `tree-sitter-highlight`.
///
/// The contiguous `Highlighter` path maps its `Highlight` indices into this
/// list. The snapshot query walker uses the full capture name instead and
/// keeps compound names such as `function.method` intact.
pub(crate) const STANDARD_HIGHLIGHT_NAMES: &[&str] = &[
    "attribute",
    "boolean",
    "carriage-return",
    "comment",
    "comment.documentation",
    "constant",
    "constant.builtin",
    "constructor",
    "constructor.builtin",
    "embedded",
    "error",
    "escape",
    "function",
    "function.builtin",
    "function.method",
    "keyword",
    "markup",
    "markup.bold",
    "markup.heading",
    "markup.italic",
    "markup.link",
    "markup.link.url",
    "markup.list",
    "markup.list.checked",
    "markup.list.numbered",
    "markup.list.unchecked",
    "markup.list.unnumbered",
    "markup.quote",
    "markup.raw",
    "markup.raw.block",
    "markup.raw.inline",
    "markup.strikethrough",
    "module",
    "number",
    "operator",
    "property",
    "property.builtin",
    "punctuation",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation.special",
    "string",
    "string.escape",
    "string.regexp",
    "string.special",
    "string.special.symbol",
    "tag",
    "type",
    "type.builtin",
    "variable",
    "variable.builtin",
    "variable.member",
    "variable.parameter",
];

/// Compiled, immutable runtime for one language.
pub(crate) struct LanguageRuntime {
    pub(crate) definition: &'static LanguageDefinition,
    pub(crate) language: Language,
    pub(crate) highlight_config: HighlightConfiguration,
    pub(crate) highlight_query: Option<Query>,
    pub(crate) injection_query: Option<Query>,
    pub(crate) tags_query: Option<Query>,
}

fn query_error(language: &'static str, kind: &'static str, error: QueryError) -> SyntaxError {
    SyntaxError::Query {
        language,
        kind,
        message: format!(
            "{} at row {}, column {} (offset {})",
            error.message, error.row, error.column, error.offset
        ),
    }
}

fn compile_query(
    definition: &'static LanguageDefinition,
    kind: &'static str,
    source: Option<&QuerySource>,
    language: &Language,
) -> Result<Option<Query>, SyntaxError> {
    match source {
        Some(source) => Query::new(language, source.text)
            .map(Some)
            .map_err(|error| query_error(definition.id, kind, error)),
        None => Ok(None),
    }
}

fn build_runtime(definition: &'static LanguageDefinition) -> Result<LanguageRuntime, SyntaxError> {
    let language =
        language_for_grammar(definition.grammar).ok_or(SyntaxError::GrammarUnavailable {
            language: definition.id,
            grammar: definition.grammar,
        })?;

    let queries = &definition.queries;
    let highlight_query = compile_query(
        definition,
        "highlights",
        queries.highlights.as_ref(),
        &language,
    )?;
    let injection_query = compile_query(
        definition,
        "injections",
        queries.injections.as_ref(),
        &language,
    )?;
    let tags_query = match queries.tags.as_ref() {
        Some(source) => Query::new(&language, source.text).ok(),
        None => None,
    };

    let highlights = queries
        .highlights
        .as_ref()
        .map(|source| source.text)
        .unwrap_or("");
    let injections = queries
        .injections
        .as_ref()
        .map(|source| source.text)
        .unwrap_or("");
    let locals = queries
        .locals
        .as_ref()
        .map(|source| source.text)
        .unwrap_or("");

    let mut highlight_config = HighlightConfiguration::new(
        language.clone(),
        definition.id,
        highlights,
        injections,
        locals,
    )
    .map_err(|error| query_error(definition.id, "tree-sitter-highlight", error))?;
    highlight_config.configure(STANDARD_HIGHLIGHT_NAMES);

    Ok(LanguageRuntime {
        definition,
        language,
        highlight_config,
        highlight_query,
        injection_query,
        tags_query,
    })
}

fn runtime_cache() -> &'static Mutex<HashMap<&'static str, &'static LanguageRuntime>> {
    static CACHE: OnceLock<Mutex<HashMap<&'static str, &'static LanguageRuntime>>> =
        OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn runtime_for(language: &str) -> Result<&'static LanguageRuntime, SyntaxError> {
    let definition = builtin_registry()
        .get(language)
        .ok_or_else(|| SyntaxError::UnknownLanguage(language.to_string()))?;
    runtime_for_definition(definition)
}

fn runtime_for_definition(
    definition: &'static LanguageDefinition,
) -> Result<&'static LanguageRuntime, SyntaxError> {
    let cache = runtime_cache();
    {
        let guard = cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(runtime) = guard.get(definition.id) {
            return Ok(*runtime);
        }
    }

    let runtime = build_runtime(definition)?;
    let leaked: &'static LanguageRuntime = Box::leak(Box::new(runtime));
    let mut guard = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let runtime = *guard.entry(definition.id).or_insert(leaked);
    Ok(runtime)
}

/// Maps an injection language name or alias to a canonical language identifier.
pub(crate) fn canonical_language_id(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(definition) = builtin_registry().get(trimmed) {
        return Some(definition.id);
    }
    let lower = trimmed.to_ascii_lowercase();
    let alias = match lower.as_str() {
        "sh" | "shell" | "shellscript" | "zsh" => "bash",
        "js" | "jsx" | "node" => "javascript",
        "ts" => "typescript",
        "py" => "python",
        "yml" => "yaml",
        "md" => "markdown",
        "jsonc" => "json",
        _ => return None,
    };
    builtin_registry()
        .get(alias)
        .map(|definition| definition.id)
}

/// Resolves an injection language name to its runtime, if the grammar is
/// available in this build.
pub(crate) fn resolve_runtime(name: &str) -> Option<&'static LanguageRuntime> {
    let id = canonical_language_id(name)?;
    runtime_for(id).ok()
}
