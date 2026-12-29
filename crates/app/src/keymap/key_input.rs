use super::*;

/// One key press in a UI-independent shape.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct KeyInput {
    /// Unmodified key name from the platform (for example `h`, `enter`, `left`).
    pub key: String,
    /// Character that could be typed for this press, when the platform supplies one.
    pub key_char: Option<String>,
    /// Modifier state at the press.
    pub modifiers: KeyModifiers,
}

impl KeyInput {
    /// Creates a key input from key, typed character, and modifiers.
    pub fn new(
        key: impl Into<String>,
        key_char: Option<impl Into<String>>,
        modifiers: KeyModifiers,
    ) -> Self {
        Self {
            key: key.into(),
            key_char: key_char.map(Into::into),
            modifiers,
        }
    }

    /// Builds the normalized chord string used by the keymap table.
    ///
    /// Control and platform/command both become the `ctrl` prefix so one table
    /// entry covers Ctrl and Cmd bindings on every platform.
    pub fn chord(&self) -> String {
        let mut chord = String::new();
        if self.modifiers.control || self.modifiers.platform {
            chord.push_str("ctrl-");
        }
        if self.modifiers.alt {
            chord.push_str("alt-");
        }
        if self.modifiers.shift {
            chord.push_str("shift-");
        }
        chord.push_str(&self.key.to_ascii_lowercase());
        chord
    }
}
