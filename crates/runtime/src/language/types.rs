//! Host-owned language metadata types.

/// One bracket pair in a language description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BracketPairInfo {
    pub open: String,
    pub close: String,
}

/// Safe, owned language metadata snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageInfo {
    pub id: String,
    pub display_name: String,
    pub extensions: Vec<String>,
    pub filenames: Vec<String>,
    pub line_comment: String,
    pub block_comment_start: String,
    pub block_comment_end: String,
    pub brackets: Vec<BracketPairInfo>,
    pub highlights_query: String,
    pub injections_query: String,
    pub locals_query: String,
    pub tags_query: String,
    pub grammar_abi_version: u32,
}
