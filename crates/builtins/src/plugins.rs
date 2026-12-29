use super::*;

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
