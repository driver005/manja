//! Static registration metadata for Manja's built-in plugins.
//!
//! This crate is only a descriptor aggregator. It contains no plugin logic and
//! does not depend on the runtime host; the app registers these descriptors with
//! [`runtime`](https://docs.rs/runtime) and activates them through the normal
//! plugin lifecycle.

use std::sync::OnceLock;

use abi::ManjaPluginDescriptorV1;
use languages::BuiltinLanguagePlugins;
use syntax::SyntaxPlugin;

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

pub use builtin_plugins::BuiltinPlugins;
mod builtin_plugins;
