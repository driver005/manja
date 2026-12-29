use super::*;

pub(super) struct BuiltinFixture;

impl BuiltinFixture {
    pub(super) fn register_order_plugin(
        runtime: &mut PluginRuntime,
        id: &str,
        activation: ActivationPolicy,
        dependencies: &[&str],
        descriptor: ManjaPluginDescriptorV1,
    ) {
        let manifest = PluginManifest::for_builtin(
            id,
            "1.0.0",
            PluginKind::General,
            activation,
            dependencies
                .iter()
                .map(|dependency| (*dependency).to_owned())
                .collect(),
            Vec::new(),
        )
        .expect("builtin manifest");
        runtime
            .register_builtin_with_manifest(manifest, descriptor)
            .expect("register builtin");
    }
}
