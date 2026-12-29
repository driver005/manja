/// When the runtime should activate a loaded plugin.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, strum::Display, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum ActivationPolicy {
    /// Activated by [`crate::PluginRuntime::activate_eager`].
    Eager,
    /// Kept inactive until an explicit activation request.
    Lazy,
    /// Kept inactive until an explicit activation request.
    Explicit,
}
