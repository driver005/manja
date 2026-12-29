/// Options for literal text search.
///
/// Case-insensitive matching compares Unicode scalar values using their
/// `char::to_lowercase` sequences. It is locale-independent and does not
/// perform full Unicode case folding or normalization, so `"ß"` does not match
/// `"SS"` and composed/decomposed forms are not treated as equal. Matches may
/// span line endings because the search operates on scalars across the whole
/// rope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SearchOptions {
    /// When `true`, character case must match exactly.
    pub case_sensitive: bool,
    /// When `true`, [`Editor::find_next`](crate::Editor::find_next) and
    /// [`Editor::find_previous`](crate::Editor::find_previous) wrap around the
    /// document.
    pub wrap: bool,
}

impl SearchOptions {
    /// Creates search options.
    pub const fn new(case_sensitive: bool, wrap: bool) -> Self {
        Self {
            case_sensitive,
            wrap,
        }
    }

    /// Returns options with the requested case sensitivity.
    pub const fn with_case_sensitive(mut self, case_sensitive: bool) -> Self {
        self.case_sensitive = case_sensitive;
        self
    }

    /// Returns options with wrapping enabled or disabled.
    pub const fn with_wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Releases the options; they are plain values.
    pub fn destroy(self) {
        let _ = self;
    }
}
