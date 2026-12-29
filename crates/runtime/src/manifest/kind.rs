/// Declared plugin role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginKind {
    Language,
    Syntax,
    Mixed,
    General,
}

impl PluginKind {
    /// Parses a manifest `kind` value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "language" => Some(Self::Language),
            "syntax" => Some(Self::Syntax),
            "mixed" => Some(Self::Mixed),
            "general" => Some(Self::General),
            _ => None,
        }
    }

    /// Returns the canonical manifest spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Language => "language",
            Self::Syntax => "syntax",
            Self::Mixed => "mixed",
            Self::General => "general",
        }
    }
}
