use super::chars_match;

pub(super) struct SearchPattern {
    pub(super) chars: Vec<char>,
    pub(super) case_sensitive: bool,
    pub(super) prefix: Vec<usize>,
}

impl SearchPattern {
    pub(super) fn new(query: &str, case_sensitive: bool) -> Self {
        let chars: Vec<char> = query.chars().collect();
        let mut prefix = vec![0; chars.len()];
        let mut matched = 0usize;
        for index in 1..chars.len() {
            while matched > 0 && !chars_match(chars[index], chars[matched], case_sensitive) {
                matched = prefix[matched - 1];
            }
            if chars_match(chars[index], chars[matched], case_sensitive) {
                matched += 1;
            }
            prefix[index] = matched;
        }
        Self {
            chars,
            case_sensitive,
            prefix,
        }
    }

    /// Releases the compiled pattern storage.
    #[allow(dead_code)]
    pub(super) fn destroy(mut self) {
        self.chars.clear();
        self.prefix.clear();
    }
}
