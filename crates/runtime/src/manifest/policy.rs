/// When the runtime should activate a loaded plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationPolicy {
    /// Activated by [`crate::PluginRuntime::activate_eager`].
    Eager,
    /// Kept inactive until an explicit activation request.
    Lazy,
    /// Kept inactive until an explicit activation request.
    Explicit,
}

impl ActivationPolicy {
    /// Parses a manifest `activation` value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "eager" => Some(Self::Eager),
            "lazy" => Some(Self::Lazy),
            "explicit" => Some(Self::Explicit),
            _ => None,
        }
    }

    /// Returns the canonical manifest spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eager => "eager",
            Self::Lazy => "lazy",
            Self::Explicit => "explicit",
        }
    }
}
