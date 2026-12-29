use super::*;

/// Separate version parser for descriptor strings.
pub(super) struct DescriptorVersions;

impl DescriptorVersions {
    pub(super) fn valid_semver(value: &str) -> bool {
        let without_build = value.split('+').next().unwrap_or(value);
        let core = without_build.split('-').next().unwrap_or(without_build);
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() != 3 {
            return false;
        }
        if !parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return false;
        }
        if let Some((_, suffix)) = without_build.split_once('-') {
            let pre = suffix.split('+').next().unwrap_or(suffix);
            if pre.is_empty()
                || !pre
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
            {
                return false;
            }
        }
        if let Some((_, build)) = without_build.split_once('+')
            && (build.is_empty()
                || !build
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-'))
        {
            return false;
        }
        true
    }

    pub(super) fn valid_plugin_id(value: &str) -> bool {
        PluginIds::valid(value)
    }
}
