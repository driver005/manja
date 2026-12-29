use super::*;

/// Resolver that asks the host for injected language descriptors and caches
/// compiled runtimes for the lifetime of a session.
pub(crate) struct HostRuntimeResolver {
    pub(super) host: HostBinding,
    pub(super) cache: Mutex<HashMap<String, Option<Arc<LanguageRuntime>>>>,
}

impl HostRuntimeResolver {
    /// Creates a resolver bound to one validated host API table.
    pub(crate) fn new(host: HostBinding) -> Self {
        Self {
            host,
            cache: Mutex::new(HashMap::new()),
        }
    }

    #[allow(dead_code)]
    /// Clears cached runtimes and releases this resolver.
    pub(crate) fn destroy(self) {
        let Self { host: _, cache } = self;
        match cache.into_inner() {
            Ok(mut cache) => cache.clear(),
            Err(poisoned) => poisoned.into_inner().clear(),
        }
    }

    pub(super) fn lock_cache(
        &self,
    ) -> MutexGuard<'_, HashMap<String, Option<Arc<LanguageRuntime>>>> {
        self.cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn load(&self, language_id: &str) -> Option<Arc<LanguageRuntime>> {
        let pointer = self.host.find_language(language_id).ok()?;
        LanguageRuntime::from_descriptor_ptr(pointer)
            .ok()
            .map(Arc::new)
    }
}

impl RuntimeResolver for HostRuntimeResolver {
    fn resolve(&self, language_id: &str) -> Option<Arc<LanguageRuntime>> {
        let key = language_id.trim();
        if key.is_empty() {
            return None;
        }
        {
            let cache = self.lock_cache();
            if let Some(cached) = cache.get(key) {
                return cached.clone();
            }
        }
        let resolved = self.load(key);
        let mut cache = self.lock_cache();
        let entry = cache.entry(key.to_owned()).or_insert(resolved);
        entry.clone()
    }
}
