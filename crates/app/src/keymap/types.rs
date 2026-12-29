use super::*;

/// One entry in the configurable keymap table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BindingSpec {
    /// Editing mode in which the chord applies.
    pub mode: BindingMode,
    /// Normalized chord string, for example `ctrl-shift-z` or `h`.
    pub chord: &'static str,
    /// Behavior dispatched when the chord matches.
    pub behavior: KeyBehavior,
}
