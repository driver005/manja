use tree_sitter::{QueryCursor, StreamingIterator, Tree};

use crate::runtime::LanguageRuntime;
use crate::snapshot::{FoldRegion, OutlineItem};
use crate::text::{NodeTextProvider, TextSnapshot};

struct ScannedLine {
    start_byte: usize,
    indent: usize,
    blank: bool,
    row: usize,
}

use open_line::OpenLine;
mod open_line;
pub(crate) use indentation_folds::IndentationFolds;
mod indentation_folds;
pub(crate) use outline_extractor::OutlineExtractor;
mod outline_extractor;
