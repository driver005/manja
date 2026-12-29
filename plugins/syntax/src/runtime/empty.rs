use super::*;

/// Resolver used by the pure-Rust API when no host language registry exists.
pub(crate) struct EmptyResolver;

impl EmptyResolver {
    #[allow(dead_code)]
    /// Creates an empty resolver.
    pub(crate) const fn new() -> Self {
        Self
    }

    #[allow(dead_code)]
    /// Releases this stateless resolver.
    pub(crate) const fn destroy(self) {}
}

impl RuntimeResolver for EmptyResolver {
    fn resolve(&self, _language_id: &str) -> Option<Arc<LanguageRuntime>> {
        None
    }
}
