//! Crate-level constants.

use crate::GrammarAbi;

impl GrammarAbi {
    /// Oldest tree-sitter grammar ABI accepted by this host.
    pub const MIN: u32 = 13;
    /// Newest tree-sitter grammar ABI accepted by this host.
    pub const MAX: u32 = ::abi::PluginAbi::GRAMMAR_ABI_VERSION;
}
