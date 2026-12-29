use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use abi::{ManjaLanguageCatalogV1, ManjaLanguageDescriptorV1};

use crate::runtime::{LanguageRuntime, RuntimeResolver};

/// Resolver backed by the language catalog supplied to session creation and
/// caches compiled runtimes for the lifetime of a session.
pub(crate) struct HostRuntimeResolver {
    pub(super) descriptors: HashMap<String, *const ManjaLanguageDescriptorV1>,
    pub(super) cache: Mutex<HashMap<String, Option<Arc<LanguageRuntime>>>>,
}

// SAFETY: descriptor pointers originate from active language plugin services
// through the host-supplied catalog and remain readable for the process
// lifetime. The resolver only passes them to `LanguageRuntime::from_descriptor_ptr`
// under that host contract and never mutates the pointed-to descriptors.
unsafe impl Send for HostRuntimeResolver {}
// SAFETY: see the `Send` implementation above. Shared access is synchronized
// through the cache mutex; the descriptor lookup map is immutable after
// construction.
unsafe impl Sync for HostRuntimeResolver {}

impl HostRuntimeResolver {
    /// Creates a resolver from the descriptors listed in `catalog`.
    ///
    /// Invalid or null catalog entries are skipped, and the first valid entry
    /// for a duplicate language identifier wins.
    ///
    /// # Safety
    /// When `catalog.language_count` is nonzero, `catalog.languages` must point
    /// to a readable array of that many descriptor pointers for the duration
    /// of this call. Each non-null entry must point to a readable descriptor
    /// for the duration of this call. Descriptor pointers retained for later
    /// resolution must stay readable for the process lifetime, as guaranteed
    /// for descriptors owned by active language plugin services.
    pub(crate) unsafe fn from_catalog(catalog: &ManjaLanguageCatalogV1) -> Self {
        let mut descriptors = HashMap::new();
        if catalog.language_count > 0 && !catalog.languages.is_null() {
            // SAFETY: the caller guarantees the list and count describe a
            // readable pointer array for the duration of this call.
            let entries =
                unsafe { std::slice::from_raw_parts(catalog.languages, catalog.language_count) };
            for pointer in entries.iter().copied() {
                if pointer.is_null() {
                    continue;
                }
                // SAFETY: the caller guarantees each non-null entry is
                // readable; `to_rust` validates the layout before trusting
                // descriptor fields.
                let Ok(validated) = (unsafe { ManjaLanguageDescriptorV1::to_rust(pointer) }) else {
                    continue;
                };
                descriptors.entry(validated.id).or_insert(pointer);
            }
        }
        Self {
            descriptors,
            cache: Mutex::new(HashMap::new()),
        }
    }

    #[allow(dead_code)]
    /// Clears cached runtimes and releases this resolver.
    pub(crate) fn destroy(self) {
        let Self {
            descriptors: _,
            cache,
        } = self;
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
        let pointer = self.descriptors.get(language_id).copied()?;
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
