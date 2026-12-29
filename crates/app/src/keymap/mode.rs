use editor::Mode;

/// Mode selector for a keymap table entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingMode {
    /// Applies in every editing mode.
    Any,
    /// Applies in normal mode only.
    Normal,
    /// Applies in insert mode only.
    Insert,
    /// Applies in any visual mode.
    Visual,
}

impl BindingMode {
    pub(super) fn matches(self, mode: Mode) -> bool {
        match self {
            Self::Any => true,
            Self::Normal => mode.is_normal(),
            Self::Insert => mode.is_insert(),
            Self::Visual => mode.is_visual(),
        }
    }
}
