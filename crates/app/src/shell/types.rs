use super::*;

pub(super) struct FindSession {
    pub(super) case_sensitive: bool,
    pub(super) results: FindResults,
    pub(super) prior_selection: SelectionSnapshot,
    pub(super) applied_selection: bool,
}
