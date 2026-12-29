/// Lexed value in the `[plugin]` table.
#[derive(Clone, Debug)]
pub(crate) enum ManifestValue {
    Text(String),
    Array(Vec<String>),
}
