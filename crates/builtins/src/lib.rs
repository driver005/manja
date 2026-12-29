//! Static registration metadata for Manja's built-in plugins.
//!
//! This crate is only a descriptor aggregator. It contains no plugin logic and
//! does not depend on the runtime host; the app registers these descriptors with
//! [`runtime`](https://docs.rs/runtime) and activates them through the normal
//! plugin lifecycle.

use std::sync::OnceLock;

use languages::BuiltinLanguagePlugins;
use syntax::SyntaxPlugin;
use wrapper::ManjaPluginDescriptorV1;

/// Number of built-in descriptors: the syntax service plus every language
/// plugin, including hidden injection-only languages.
const BUILTIN_DESCRIPTOR_COUNT: usize = 1 + BuiltinLanguagePlugins::descriptors().len();

/// Immutable descriptor array shared across threads.
#[repr(transparent)]
struct SharedDescriptors([ManjaPluginDescriptorV1; BUILTIN_DESCRIPTOR_COUNT]);

// SAFETY: built-in descriptors are immutable for the process lifetime and
// contain only static string pointers, static plugin data pointers, and C ABI
// function pointers.
unsafe impl Send for SharedDescriptors {}
unsafe impl Sync for SharedDescriptors {}

/// Aggregated built-in plugin descriptors in registration order.
///
/// The syntax service descriptor is first, followed by every
/// `BuiltinLanguagePlugins` descriptor in its stable order. Returned entries
/// are plain C ABI descriptor copies whose borrows point at immutable static
/// plugin data.
pub struct BuiltinPlugins;

impl BuiltinPlugins {
    /// Returns all built-in plugin descriptors in stable registration order.
    #[must_use]
    pub fn descriptors() -> &'static [ManjaPluginDescriptorV1] {
        static DESCRIPTORS: OnceLock<SharedDescriptors> = OnceLock::new();
        &DESCRIPTORS
            .get_or_init(|| {
                let mut descriptors = [ManjaPluginDescriptorV1::empty(); BUILTIN_DESCRIPTOR_COUNT];
                descriptors[0] = *SyntaxPlugin::descriptor();
                for (index, descriptor) in BuiltinLanguagePlugins::descriptors().iter().enumerate()
                {
                    descriptors[index + 1] = **descriptor;
                }
                SharedDescriptors(descriptors)
            })
            .0
    }

    /// Returns the syntax service descriptor (`syntax.tree-sitter`).
    #[must_use]
    pub fn syntax_descriptor() -> ManjaPluginDescriptorV1 {
        *SyntaxPlugin::descriptor()
    }

    /// Returns the language plugin descriptors in stable registration order.
    #[must_use]
    pub fn language_descriptors() -> Vec<ManjaPluginDescriptorV1> {
        BuiltinLanguagePlugins::descriptors()
            .iter()
            .map(|descriptor| **descriptor)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use languages::BuiltinLanguagePlugins;
    use syntax::SyntaxPlugin;

    use super::BuiltinPlugins;

    #[test]
    fn descriptor_ids_are_unique_and_include_syntax_and_languages() {
        let descriptors = BuiltinPlugins::descriptors();
        assert_eq!(
            descriptors.len(),
            BuiltinPlugins::language_descriptors().len() + 1
        );

        let mut ids = HashSet::new();
        for descriptor in descriptors {
            let id = descriptor
                .plugin_id
                .to_str()
                .expect("built-in plugin id is UTF-8");
            assert!(!id.is_empty());
            assert!(ids.insert(id.to_owned()), "duplicate plugin id {id}");
        }

        assert!(ids.contains(SyntaxPlugin::ID));
        for descriptor in BuiltinLanguagePlugins::descriptors() {
            let id = descriptor
                .plugin_id
                .to_str()
                .expect("language plugin id is UTF-8");
            assert!(ids.contains(id), "missing language plugin {id}");
        }
        assert!(ids.contains("language.rust"));
        assert!(ids.contains("language.json"));
    }

    #[test]
    fn syntax_descriptor_is_first_and_languages_follow() {
        let descriptors = BuiltinPlugins::descriptors();
        assert_eq!(descriptors[0].plugin_id.to_str(), Some(SyntaxPlugin::ID));
        assert_eq!(
            BuiltinPlugins::syntax_descriptor().plugin_id.to_str(),
            Some(SyntaxPlugin::ID)
        );
        assert!(descriptors[1..].iter().all(|descriptor| {
            descriptor
                .plugin_id
                .to_str()
                .is_some_and(|id| id.starts_with("language."))
        }));
    }
}
