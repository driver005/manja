//! Append-only C source writer.

/// Append-only line writer for generated C source.
pub(super) struct SourceWriter {
    output: String,
}

impl SourceWriter {
    /// Creates an empty C source writer.
    pub(super) const fn new() -> Self {
        Self {
            output: String::new(),
        }
    }

    /// Consumes the writer; its buffer drops with the value and no external resources remain.
    #[allow(dead_code)]
    pub(super) fn destroy(self) {}

    fn push(&mut self, text: &str) {
        self.output.push_str(text);
    }

    pub(super) fn line(&mut self, text: &str) {
        self.push(text);
        self.output.push('\n');
    }

    pub(super) fn blank(&mut self) {
        self.output.push('\n');
    }

    pub(super) fn indent(&mut self, level: usize, text: &str) {
        for _ in 0..level {
            self.push("    ");
        }
        self.push(text);
        self.output.push('\n');
    }

    pub(super) fn into_string(self) -> String {
        self.output
    }
}
