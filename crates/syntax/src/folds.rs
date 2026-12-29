use tree_sitter::{QueryCursor, StreamingIterator, Tree};

use crate::runtime::LanguageRuntime;
use crate::snapshot::{FoldRegion, OutlineItem};
use crate::text::{NodeTextProvider, TextSnapshot};

use types::{OpenLine, ScannedLine};
mod types;
pub(crate) use indent::IndentationFolds;
mod indent;
pub(crate) use outline::OutlineExtractor;
mod outline;
