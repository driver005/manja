use super::*;

/// Stateless pure-Rust entry point for opening syntax sessions from a host
/// language descriptor.
#[derive(Debug, Clone, Copy, Default)]
pub struct SyntaxService;

impl SyntaxService {
    /// Creates a syntax service.
    pub const fn new() -> Self {
        Self
    }

    /// Releases this stateless service wrapper.
    pub const fn destroy(self) {}

    /// Opens a session from a host-compatible language descriptor; see
    /// [`SyntaxSession::from_descriptor`].
    pub fn open(
        &self,
        descriptor: &ManjaLanguageDescriptorV1,
        version: u64,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<SyntaxSession, SyntaxError> {
        SyntaxSession::from_descriptor(descriptor, version, text)
    }
}
