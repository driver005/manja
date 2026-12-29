/// Which keyboard workflow a prompt belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PromptKind {
    /// Incremental literal document search.
    Find,
    /// Prompt for a path passed to `Editor::save_to`.
    SaveAs,
    /// Prompt for a path passed to `Editor::open_file`.
    Open,
}

impl PromptKind {
    /// Short label shown at the start of the prompt bar.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Find => "Find",
            Self::SaveAs => "Save as",
            Self::Open => "Open",
        }
    }
}
