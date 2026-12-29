/// Validated plugin identifier helper.
pub(crate) struct PluginIds;

impl PluginIds {
    pub(crate) fn valid(value: &str) -> bool {
        !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    }
}
