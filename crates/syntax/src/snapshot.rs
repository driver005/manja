use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use tree_sitter::Tree;

use crate::SyntaxError;
use crate::highlight::HighlightBuilder;
use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::text::{TextSnapshot, TextSnapshotExt};

pub use types::{FoldRegion, HighlightId, HighlightSpan, OutlineItem};
mod types;
pub use set::HighlightSet;
mod set;
pub use options::SnapshotOptions;
use types::SnapshotInner;
mod options;
pub use result::SyntaxSnapshot;
mod result;
