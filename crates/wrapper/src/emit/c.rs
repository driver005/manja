//! Append-only C source writer.

/// Append-only line writer for generated C source.
pub(super) struct SourceWriter {
    output: String,
}

impl SourceWriter {
    pub(super) fn new() -> Self {
        Self {
            output: String::new(),
        }
    }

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
