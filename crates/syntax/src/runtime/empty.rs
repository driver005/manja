use super::*;

/// Resolver used by the pure-Rust API when no host language registry exists.
pub(crate) struct EmptyResolver;

impl RuntimeResolver for EmptyResolver {
    fn resolve(&self, _language_id: &str) -> Option<Arc<LanguageRuntime>> {
        None
    }
}
