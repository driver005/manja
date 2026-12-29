use languages::BuiltinLanguagePlugins;

/// Number of built-in descriptors: the syntax service plus every language
/// plugin, including hidden injection-only languages.
pub(crate) const BUILTIN_DESCRIPTOR_COUNT: usize = 1 + BuiltinLanguagePlugins::descriptors().len();
