/// Declared plugin role.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, strum::Display, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum PluginKind {
    Language,
    Syntax,
    Mixed,
    General,
}
