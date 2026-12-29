use super::*;

/// Error returned for an invalid smoke-test environment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SmokeConfigError(pub(super) String);

impl fmt::Display for SmokeConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for SmokeConfigError {}
