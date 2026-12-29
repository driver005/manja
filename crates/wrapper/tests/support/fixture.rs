use std::path::Path;

use wrapper::{GeneratorError, Schema};

pub(super) struct Fixture {
    source: String,
}

impl Fixture {
    pub(super) fn workspace() -> Self {
        Self::from_source(Self::workspace_source())
    }

    pub(super) fn workspace_source() -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_to_string(root.join("abi/plugin.v1.toml")).expect("read workspace schema")
    }

    pub(super) fn from_source(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
        }
    }

    pub(super) fn mutate(&mut self, from: &str, to: &str) -> &mut Self {
        assert!(
            self.source.contains(from),
            "schema fixture mutation source missing: {from:?}"
        );
        self.source = self.source.replacen(from, to, 1);
        self
    }

    pub(super) fn source(&self) -> &str {
        &self.source
    }

    pub(super) fn parsed(&self) -> Schema {
        Schema::parse(&self.source).expect("schema fixture should parse")
    }

    pub(super) fn error(&self) -> String {
        match Schema::parse(&self.source) {
            Ok(_) => panic!("schema fixture unexpectedly validated"),
            Err(error) => {
                assert!(
                    matches!(error, GeneratorError::Schema(_)),
                    "expected schema validation error, got: {error}"
                );
                error.to_string()
            }
        }
    }

    pub(super) fn expect_error(&self, needle: &str) {
        let message = self.error();
        assert!(
            message.contains(needle),
            "expected error containing {needle:?}, got: {message}"
        );
    }
}
