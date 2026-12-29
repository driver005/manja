use super::*;

pub(super) struct DescriptorReader<'a>(&'a ManjaLanguageDescriptorV1);

impl<'a> DescriptorReader<'a> {
    pub(super) const fn new(descriptor: &'a ManjaLanguageDescriptorV1) -> Self {
        Self(descriptor)
    }

    pub(super) fn id(&self) -> &'a str {
        self.0.id.to_str().unwrap_or("")
    }

    pub(super) fn extensions(&self) -> &'a [ManjaString] {
        // SAFETY: Built-in descriptors point at immutable static arrays of
        // ManjaString for the process lifetime.
        unsafe { Self::string_slice(self.0.extensions, self.0.extension_count) }
    }

    pub(super) fn filenames(&self) -> &'a [ManjaString] {
        // SAFETY: Built-in descriptors point at immutable static arrays of
        // ManjaString for the process lifetime.
        unsafe { Self::string_slice(self.0.filenames, self.0.filename_count) }
    }

    pub(super) unsafe fn string_slice<'b>(
        pointer: *const ManjaString,
        count: usize,
    ) -> &'b [ManjaString] {
        if count == 0 || pointer.is_null() {
            return &[];
        }
        // SAFETY: Callers guarantee `pointer` refers to `count` initialized
        // ManjaString values that outlive `'b`.
        unsafe { std::slice::from_raw_parts(pointer, count) }
    }

    pub(super) fn matches_path(&self, path: impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            let lower = name.to_ascii_lowercase();
            if self
                .filenames()
                .iter()
                .filter_map(ManjaString::to_str)
                .any(|candidate| candidate.eq_ignore_ascii_case(&lower))
            {
                return true;
            }
        }
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.to_ascii_lowercase())
            .is_some_and(|extension| {
                self.extensions()
                    .iter()
                    .filter_map(ManjaString::to_str)
                    .any(|candidate| candidate.eq_ignore_ascii_case(&extension))
            })
    }
}
