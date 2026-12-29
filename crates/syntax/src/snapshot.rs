use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use tree_sitter::Tree;

use crate::SyntaxError;
use crate::highlight::HighlightBuilder;
use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::text::{TextSnapshot, TextSnapshotExt};

/// Semantic highlight identifier local to a [`HighlightSet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HighlightId(pub u32);

pub use highlight_span::HighlightSpan;
mod highlight_span;
pub use highlight_set::HighlightSet;
mod highlight_set;
pub use fold_region::FoldRegion;
mod fold_region;
pub use outline_item::OutlineItem;
mod outline_item;
pub use snapshot_options::SnapshotOptions;
mod snapshot_options;
use snapshot_inner::SnapshotInner;
mod snapshot_inner;
pub use syntax_snapshot::SyntaxSnapshot;
mod syntax_snapshot;
