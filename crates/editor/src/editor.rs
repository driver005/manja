//! Single-document editor kernel wrapping `floem-editor-core`.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use floem_editor_core::mode::VisualMode as CoreVisualMode;
use floem_editor_core::rope::Rope;

use crate::types::{LineEnding, VisualMode};

mod core;
mod null;
pub use core::Editor;

/// Returns whether normalizing `rope` to `ending` would change any bytes.
///
/// The core `LineEnding::normalize_delta` reports a delta for some texts that
/// already use the requested ending, which would advance the buffer revision
/// with a no-op edit. Checking first keeps version increments tied to real
/// text changes.
fn needs_line_ending_normalization(rope: &Rope, ending: LineEnding) -> bool {
    match ending {
        LineEnding::Lf => rope.iter_chunks(..).any(|chunk| chunk.contains('\r')),
        LineEnding::CrLf => {
            let mut previous_was_cr = false;
            for chunk in rope.iter_chunks(..) {
                for &byte in chunk.as_bytes() {
                    if byte == b'\n' && !previous_was_cr {
                        return true;
                    }
                    if previous_was_cr && byte != b'\n' {
                        return true;
                    }
                    previous_was_cr = byte == b'\r';
                }
            }
            previous_was_cr
        }
    }
}

fn write_rope(path: &Path, rope: &Rope) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);
    for chunk in rope.iter_chunks(..) {
        writer.write_all(chunk.as_bytes())?;
    }
    writer.flush()
}

fn visual_from_core(visual: CoreVisualMode) -> VisualMode {
    match visual {
        CoreVisualMode::Normal => VisualMode::Character,
        CoreVisualMode::Linewise => VisualMode::Linewise,
        CoreVisualMode::Blockwise => VisualMode::Blockwise,
    }
}

fn visual_to_core(visual: VisualMode) -> CoreVisualMode {
    match visual {
        VisualMode::Character => CoreVisualMode::Normal,
        VisualMode::Linewise => CoreVisualMode::Linewise,
        VisualMode::Blockwise => CoreVisualMode::Blockwise,
    }
}
