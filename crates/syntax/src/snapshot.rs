use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use tree_sitter::Tree;

use crate::SyntaxError;
use crate::highlight::HighlightBuilder;
use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::text::{TextSnapshot, TextSnapshotExt};

pub use crate::types::{FoldRegion, HighlightId, HighlightSpan, OutlineItem};
pub use set::HighlightSet;
mod set;
use crate::types::SnapshotInner;
pub use options::SnapshotOptions;
mod options;
pub use result::SyntaxSnapshot;
mod result;
