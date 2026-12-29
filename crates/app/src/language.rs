//! App-owned language resolution across active generic language services.
//!
//! The runtime only stores active `abi::LanguageService` handles. The app
//! queries those handles, validates borrowed descriptors through
//! `ManjaLanguageDescriptorV1::to_rust`, matches document paths in
//! registration order, and builds the `ManjaLanguageCatalogV1` passed to a
//! syntax service session.

use std::path::Path;
use std::ptr;

use abi::{LanguageCall, LanguageReply, ManjaLanguageCatalogV1, ManjaLanguageDescriptorV1};
use runtime::{PluginRuntime, PluginService};

use crate::types::LanguageResolution;

#[cfg(test)]
#[path = "../tests/language.rs"]
mod tests;

/// App-owned resolver for active generic language services.
pub(crate) struct LanguageResolver;

impl LanguageResolver {
    /// Creates a stateless language resolver.
    pub(crate) const fn new() -> Self {
        Self
    }

    /// Releases the resolver; it owns no resources.
    #[allow(dead_code)]
    pub(crate) const fn destroy(self) {
        let _ = self;
    }

    /// Resolves a document path against all valid active language services.
    pub(crate) fn resolve(
        &self,
        runtime: &PluginRuntime,
        path: Option<&Path>,
    ) -> Option<LanguageResolution> {
        let services = runtime.services::<abi::LanguageService>();
        self.resolve_services(&services, path)
    }

    /// Resolves a document path against the supplied language service handles.
    pub(crate) fn resolve_services(
        &self,
        services: &[PluginService<abi::LanguageService>],
        path: Option<&Path>,
    ) -> Option<LanguageResolution> {
        let mut descriptors = Vec::new();
        for service in services {
            let Ok(LanguageReply::Descriptor(pointer)) =
                service.compute(LanguageCall::Descriptor {})
            else {
                continue;
            };
            if pointer.is_null() {
                continue;
            }
            // SAFETY: an active language service borrowed a descriptor pointer
            // for this call; `to_rust` validates the header and owned fields.
            let Ok(descriptor) = (unsafe { ManjaLanguageDescriptorV1::to_rust(pointer) }) else {
                continue;
            };
            descriptors.push((pointer, descriptor));
        }
        if descriptors.is_empty() {
            return None;
        }

        let path = path?;
        let matched = if let Some(file_name) = path.file_name().and_then(|name| name.to_str())
            && let Some(index) = descriptors.iter().position(|(_, descriptor)| {
                descriptor
                    .filenames
                    .iter()
                    .any(|candidate| candidate == file_name)
            }) {
            index
        } else {
            let extension = path.extension().and_then(|extension| extension.to_str())?;
            let wanted = extension.strip_prefix('.').unwrap_or(extension);
            if wanted.is_empty() {
                return None;
            }
            descriptors.iter().position(|(_, descriptor)| {
                descriptor
                    .extensions
                    .iter()
                    .any(|candidate| candidate.eq_ignore_ascii_case(wanted))
            })?
        };

        let languages = descriptors
            .iter()
            .map(|(pointer, _)| *pointer)
            .collect::<Vec<_>>();
        let primary = languages[matched];
        let id = descriptors[matched].1.id.clone();
        Some(LanguageResolution::new(id, primary, languages))
    }

    /// Builds the ABI catalog backed by a live language resolution.
    pub(crate) fn catalog(resolution: &LanguageResolution) -> ManjaLanguageCatalogV1 {
        ManjaLanguageCatalogV1 {
            primary: resolution.primary,
            languages: if resolution.languages.is_empty() {
                ptr::null()
            } else {
                resolution.languages.as_ptr()
            },
            language_count: resolution.languages.len(),
        }
    }
}
