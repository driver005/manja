//! Crate-level constants.

use crate::GrammarAbi;

/// Maximum number of bytes copied from one borrowed ABI string.
pub(crate) const MAX_STRING_BYTES: usize = 16 * 1024 * 1024;
/// Maximum number of entries copied from one borrowed ABI array.
pub(crate) const MAX_ARRAY_ITEMS: usize = 65_536;

impl GrammarAbi {
    /// Oldest tree-sitter grammar ABI accepted by this host.
    pub const MIN: u32 = 13;
    /// Newest tree-sitter grammar ABI accepted by this host.
    pub const MAX: u32 = ::abi::PluginAbi::GRAMMAR_ABI_VERSION;
}
