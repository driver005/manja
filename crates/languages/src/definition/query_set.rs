use super::*;

/// Query sources associated with a language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuerySet {
    /// Syntax highlighting query.
    pub highlights: Option<QuerySource>,
    /// Language injection query.
    pub injections: Option<QuerySource>,
    /// Local variable / scope query.
    pub locals: Option<QuerySource>,
    /// Symbol tags query used for outline extraction.
    pub tags: Option<QuerySource>,
}

impl QuerySet {
    /// Empty query set.
    pub const EMPTY: QuerySet = QuerySet {
        highlights: None,
        injections: None,
        locals: None,
        tags: None,
    };
}
