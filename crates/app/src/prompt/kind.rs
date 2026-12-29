use strum::IntoStaticStr;

/// Which keyboard workflow a prompt belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, IntoStaticStr)]
pub enum PromptKind {
    /// Incremental literal document search.
    #[strum(serialize = "Find")]
    Find,
    /// Prompt for a path passed to `Editor::save_to`.
    #[strum(serialize = "Save as")]
    SaveAs,
    /// Prompt for a path passed to `Editor::open_file`.
    #[strum(serialize = "Open")]
    Open,
}
