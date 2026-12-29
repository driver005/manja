//! Single-document editor kernel wrapping `floem-editor-core`.

use std::borrow::Cow;
use std::fmt;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use floem_editor_core::buffer::{Buffer, InvalLines, rope_text::RopeText};
use floem_editor_core::command::EditCommand;
use floem_editor_core::cursor::{Cursor, CursorAffinity, CursorMode};
use floem_editor_core::editor::{Action, EditConf};
use floem_editor_core::mode::{Mode as CoreMode, VisualMode as CoreVisualMode};
use floem_editor_core::register::{Clipboard, Register};
use floem_editor_core::rope::{Rope, RopeDelta};
use floem_editor_core::selection::Selection;
use floem_editor_core::word::WordCursor;

use crate::error::EditorError;
use crate::history::{EditDeltaLog, deltas_from_revision};
use crate::search::SearchMatches;
use crate::types::{
    Command, CommandResult, DisplayLine, DocumentId, EditDelta, EditDeltaError, LineEnding, Mode,
    Motion, SearchMatch, SearchOptions, SelectionInfo, StaleSearchMatch, TextPosition, TextRange,
    TextSnapshot, Version, Viewport, VisualMode,
};

/// Clipboard sink used where the core API requires one but Manja exposes no
/// clipboard commands yet.
struct NullClipboard;

impl Clipboard for NullClipboard {
    fn get_string(&mut self) -> Option<String> {
        None
    }

    fn put_string(&mut self, _s: impl AsRef<str>) {}
}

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

pub use editor_core::Editor;
mod editor_core;
