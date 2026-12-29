use tree_sitter::{QueryCursor, StreamingIterator, Tree};

use crate::runtime::LanguageRuntime;
use crate::snapshot::{FoldRegion, OutlineItem};
use crate::text::{NodeTextProvider, TextSnapshot};

use crate::types::{OpenLine, ScannedLine};
pub(crate) use indent::IndentationFolds;
mod indent;
pub(crate) use outline::OutlineExtractor;
mod outline;

#[cfg(test)]
#[path = "../tests/folding.rs"]
mod tests;
