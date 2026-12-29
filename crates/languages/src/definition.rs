/// One bundled tree-sitter query file together with its upstream provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuerySource {
    /// Bundled query text, included from `assets/queries/`.
    pub text: &'static str,
    /// Upstream repository URL.
    pub upstream: &'static str,
    /// Upstream crate name and exact version used to obtain the file.
    pub crate_version: &'static str,
    /// Upstream git commit recorded by the crate's `.cargo_vcs_info.json`.
    pub commit: &'static str,
    /// Path to the query inside the upstream crate.
    pub path: &'static str,
    /// SPDX license identifier of the query file.
    pub license: &'static str,
    /// Local bundled license notice, relative to this crate's root.
    pub license_file: &'static str,
}

impl QuerySource {
    /// Creates an MIT query source record for a bundled query file.
    #[must_use]
    pub const fn mit(
        text: &'static str,
        upstream: &'static str,
        crate_version: &'static str,
        commit: &'static str,
        path: &'static str,
        license_file: &'static str,
    ) -> Self {
        Self {
            text,
            upstream,
            crate_version,
            commit,
            path,
            license: "MIT",
            license_file,
        }
    }
}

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
