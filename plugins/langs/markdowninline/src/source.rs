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
    /// Creates a query source record with explicit metadata.
    #[must_use]
    pub const fn new(
        text: &'static str,
        upstream: &'static str,
        crate_version: &'static str,
        commit: &'static str,
        path: &'static str,
        license: &'static str,
        license_file: &'static str,
    ) -> Self {
        Self {
            text,
            upstream,
            crate_version,
            commit,
            path,
            license,
            license_file,
        }
    }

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
        Self::new(
            text,
            upstream,
            crate_version,
            commit,
            path,
            "MIT",
            license_file,
        )
    }

    /// Releases this value wrapper.
    pub const fn destroy(self) {}
}
