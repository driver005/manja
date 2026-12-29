use abi::{ManjaHostApiV1, ManjaPluginDescriptorV1, ManjaString};

use crate::plugin::LanguagePlugin;
use crate::source::QuerySource;

pub(crate) struct DescriptorFactory;

impl DescriptorFactory {
    /// Creates a stateless descriptor factory value.
    #[allow(dead_code)]
    pub(crate) const fn new() -> Self {
        Self
    }

    /// Releases this stateless descriptor factory value.
    #[allow(dead_code)]
    pub(crate) const fn destroy(self) {}

    pub(crate) const fn text(value: &'static str) -> ManjaString {
        ManjaString::from_bytes(value.as_bytes())
    }

    pub(crate) const fn optional_text(value: Option<&'static str>) -> ManjaString {
        match value {
            Some(value) => Self::text(value),
            None => ManjaString::empty(),
        }
    }

    pub(crate) const fn query_text(value: Option<QuerySource>) -> ManjaString {
        match value {
            Some(value) => Self::text(value.text),
            None => ManjaString::empty(),
        }
    }

    pub(crate) const fn array_pointer<T>(values: &'static [T]) -> *const T {
        if values.is_empty() {
            std::ptr::null()
        } else {
            values.as_ptr()
        }
    }

    pub(crate) const fn plugin(
        plugin_id: &'static str,
        version: &'static str,
        activate: unsafe extern "C" fn(*const ManjaHostApiV1) -> i32,
    ) -> ManjaPluginDescriptorV1 {
        let mut descriptor = ManjaPluginDescriptorV1::empty();
        descriptor.plugin_id = Self::text(plugin_id);
        descriptor.version = Self::text(version);
        descriptor.activate = Some(activate);
        descriptor.deactivate = Some(LanguagePlugin::deactivate);
        descriptor
    }
}
