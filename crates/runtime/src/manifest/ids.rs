/// Validated plugin identifier helper.
#[derive(Default)]
pub(crate) struct PluginIds;

impl PluginIds {
    /// Creates the plugin identifier helper.
    #[allow(dead_code)]
    pub(crate) const fn new() -> Self {
        Self
    }

    /// Releases the helper; it holds no resources.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let _ = self;
    }

    pub(crate) fn valid(value: &str) -> bool {
        !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    }
}
