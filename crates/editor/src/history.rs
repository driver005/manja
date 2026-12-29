//! Bounded edit-delta history and exact rope-delta conversion.

use std::collections::VecDeque;

use floem_editor_core::rope::{DeltaElement, Rope, RopeDelta};

use crate::types::{EditDelta, EditDeltaError, Version};

/// Maximum number of retained delta records.
const MAX_RETAINED_DELTAS: usize = 512;
/// Soft budget for inserted bytes retained by the delta log.
const MAX_RETAINED_INSERTED_BYTES: usize = 4 * 1024 * 1024;

struct Pending {
    start: usize,
    removed: usize,
    inserted: Option<Rope>,
}

/// Converts one `floem-editor-core` rope delta into minimal contiguous
/// replacements in ascending old-document order.
///
/// Unchanged copies split replacements; adjacent insert/delete elements with no
/// copy between them are coalesced into a single replacement. An identity delta
/// yields no entries.
pub(crate) fn deltas_from_revision(delta: &RopeDelta, version: Version) -> Vec<EditDelta> {
    if delta.is_identity() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut pending: Option<Pending> = None;
    let mut old_pos = 0usize;

    for element in &delta.els {
        match element {
            DeltaElement::Copy(beg, end) => {
                let (beg, end) = (*beg, *end);
                if beg > old_pos {
                    let pending = pending.get_or_insert(Pending {
                        start: old_pos,
                        removed: 0,
                        inserted: None,
                    });
                    pending.removed += beg - old_pos;
                }
                if let Some(pending) = pending.take() {
                    push_pending(&mut out, pending, version);
                }
                old_pos = end;
            }
            DeltaElement::Insert(rope) => {
                let pending = pending.get_or_insert(Pending {
                    start: old_pos,
                    removed: 0,
                    inserted: None,
                });
                pending.inserted = Some(match pending.inserted.take() {
                    Some(previous) => previous + rope.clone(),
                    None => rope.clone(),
                });
            }
        }
    }

    if old_pos < delta.base_len {
        let pending = pending.get_or_insert(Pending {
            start: old_pos,
            removed: 0,
            inserted: None,
        });
        pending.removed += delta.base_len - old_pos;
    }
    if let Some(pending) = pending.take() {
        push_pending(&mut out, pending, version);
    }

    out
}

fn push_pending(out: &mut Vec<EditDelta>, pending: Pending, version: Version) {
    let inserted = pending.inserted.unwrap_or_else(|| Rope::from(""));
    let start = pending.start;
    let old_end = start + pending.removed;
    let new_end = start + inserted.len();
    let delta = EditDelta {
        start_byte: start,
        old_end_byte: old_end,
        new_end_byte: new_end,
        inserted,
        version,
    };
    if !delta.is_empty() {
        out.push(delta);
    }
}

pub(crate) use edit_delta_log::EditDeltaLog;
mod edit_delta_log;
