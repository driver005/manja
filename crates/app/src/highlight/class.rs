/// Semantic token category produced by the syntax provider.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum TokenClass {
    /// Language keyword or storage modifier.
    Keyword,
    /// String or character literal.
    String,
    /// Comment.
    Comment,
    /// Numeric literal.
    Number,
    /// Function name or call.
    Function,
    /// Type or type constructor.
    Type,
    /// Variable or binding.
    Variable,
    /// Constant.
    Constant,
    /// Operator.
    Operator,
    /// Punctuation or delimiter.
    Punctuation,
    /// Attribute or annotation.
    Attribute,
    /// Tag name.
    Tag,
    /// Invalid or error text.
    Invalid,
    /// Any other captured class.
    Other,
}

impl TokenClass {
    /// Maps a runtime highlight capture name (for example `function.method`)
    /// to an app semantic token class.
    #[must_use]
    pub fn from_highlight_name(name: &str) -> Self {
        let base = name.split('.').next().unwrap_or(name);
        match base {
            "keyword" | "storage" | "conditional" | "repeat" | "include" | "exception"
            | "preproc" | "define" | "label" | "namespace" | "module" => Self::Keyword,
            "string" | "character" | "escape" => Self::String,
            "comment" => Self::Comment,
            "number" | "float" | "integer" => Self::Number,
            "function" | "method" => Self::Function,
            "type" | "class" | "struct" | "enum" | "interface" | "trait" | "constructor" => {
                Self::Type
            }
            "variable" | "parameter" | "property" | "field" => Self::Variable,
            "constant" | "boolean" => Self::Constant,
            "operator" => Self::Operator,
            "punctuation" | "delimiter" => Self::Punctuation,
            "attribute" | "annotation" | "decorator" => Self::Attribute,
            "tag" => Self::Tag,
            "error" | "invalid" => Self::Invalid,
            "text" | "markup" if name.contains("heading") || name.contains("title") => {
                Self::Keyword
            }
            _ => Self::Other,
        }
    }
}
