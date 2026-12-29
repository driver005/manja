use super::*;

pub(super) struct DescriptorFactory;

impl DescriptorFactory {
    pub(super) const fn text(value: &'static str) -> ManjaString {
        ManjaString::from_bytes(value.as_bytes())
    }

    pub(super) const fn optional_text(value: Option<&'static str>) -> ManjaString {
        match value {
            Some(value) => Self::text(value),
            None => ManjaString::empty(),
        }
    }

    pub(super) const fn query_text(value: Option<QuerySource>) -> ManjaString {
        match value {
            Some(value) => Self::text(value.text),
            None => ManjaString::empty(),
        }
    }

    pub(super) const fn array_pointer<T>(values: &'static [T]) -> *const T {
        if values.is_empty() {
            std::ptr::null()
        } else {
            values.as_ptr()
        }
    }

    pub(super) const fn plugin(
        plugin_id: &'static str,
        activate: unsafe extern "C" fn(*const ManjaHostApiV1) -> i32,
    ) -> ManjaPluginDescriptorV1 {
        let mut descriptor = ManjaPluginDescriptorV1::empty();
        descriptor.plugin_id = Self::text(plugin_id);
        descriptor.version = Self::text(env!("CARGO_PKG_VERSION"));
        descriptor.activate = Some(activate);
        descriptor.deactivate = Some(LanguageActivations::deactivate);
        descriptor
    }
}
