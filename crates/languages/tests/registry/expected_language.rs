pub(super) struct ExpectedLanguage {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    pub(super) extensions: &'static [&'static str],
    pub(super) filenames: &'static [&'static str],
    pub(super) line_comment: Option<&'static str>,
    pub(super) block_comment: Option<(&'static str, &'static str)>,
    pub(super) brackets: &'static [(&'static str, &'static str)],
}
