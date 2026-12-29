//! C header emitter.

use crate::error::GeneratorError;
use crate::schema::{
    AbiType, CallbackDef, ConstantValue, ParamDef, Schema, StructDef, TypeAliasDef,
};

/// Append-only line writer for generated C source.
struct SourceWriter {
    output: String,
}

impl SourceWriter {
    fn new() -> Self {
        Self {
            output: String::new(),
        }
    }

    fn push(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn line(&mut self, text: &str) {
        self.push(text);
        self.output.push('\n');
    }

    fn blank(&mut self) {
        self.output.push('\n');
    }

    fn indent(&mut self, level: usize, text: &str) {
        for _ in 0..level {
            self.push("    ");
        }
        self.push(text);
        self.output.push('\n');
    }

    fn into_string(self) -> String {
        self.output
    }
}

pub use header_emitter::HeaderEmitter;
mod header_emitter;
