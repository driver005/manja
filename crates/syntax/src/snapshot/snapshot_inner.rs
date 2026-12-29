use super::*;

pub(super) struct SnapshotInner {
    pub(super) version: u64,
    pub(super) language_id: String,
    pub(super) text_len: usize,
    pub(super) has_errors: bool,
    pub(super) runtime: Arc<LanguageRuntime>,
    pub(super) resolver: Arc<dyn RuntimeResolver>,
    pub(super) tree: Tree,
    pub(super) highlights: HighlightSet,
    pub(super) folds: Vec<FoldRegion>,
    pub(super) outline: Vec<OutlineItem>,
}
