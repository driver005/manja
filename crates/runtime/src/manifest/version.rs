use abi::PluginAbi;

/// Small semver/API-version checker. Kept in an impl to avoid free functions.
#[derive(Default)]
pub(super) struct VersionCheck;

impl VersionCheck {
    /// Creates the version checker helper.
    #[allow(dead_code)]
    pub(super) const fn new() -> Self {
        Self
    }

    /// Releases the helper; it holds no resources.
    #[allow(dead_code)]
    pub(super) fn destroy(self) {
        let _ = self;
    }

    pub(super) fn is_digits(value: &str) -> bool {
        !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
    }

    pub(super) fn parse_core(
        value: &str,
        min_parts: usize,
        max_parts: usize,
    ) -> Option<(u32, u32, u32)> {
        let without_build = value.split('+').next().unwrap_or(value);
        let core = without_build.split('-').next().unwrap_or(without_build);
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() < min_parts || parts.len() > max_parts {
            return None;
        }
        let mut numbers = [0_u32; 3];
        for (index, part) in parts.iter().enumerate() {
            if !Self::is_digits(part) {
                return None;
            }
            numbers[index] = part.parse::<u32>().ok()?;
        }
        if let Some((_, suffix)) = without_build.split_once('-') {
            let pre = suffix.split('+').next().unwrap_or(suffix);
            if pre.is_empty()
                || !pre
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
            {
                return None;
            }
        }
        if let Some((_, build)) = without_build.split_once('+')
            && (build.is_empty()
                || !build
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-'))
        {
            return None;
        }
        Some((numbers[0], numbers[1], numbers[2]))
    }

    pub(super) fn valid_semver(value: &str) -> bool {
        Self::parse_core(value, 3, 3).is_some()
    }

    pub(super) fn api_compatible(value: &str) -> Result<(), String> {
        let Some((major, minor, _patch)) = Self::parse_core(value, 1, 3) else {
            return Err(format!("invalid api_version {value:?}"));
        };
        if major != PluginAbi::MAJOR {
            return Err(format!(
                "api_version major {major} is incompatible with host major {}",
                PluginAbi::MAJOR
            ));
        }
        if minor > PluginAbi::MINOR {
            return Err(format!(
                "api_version minor {minor} is newer than host minor {}",
                PluginAbi::MINOR
            ));
        }
        Ok(())
    }
}
