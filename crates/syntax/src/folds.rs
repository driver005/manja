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

struct OpenLine {
    indent: usize,
    row: usize,
    start_byte: usize,
}

/// Indentation-based fold calculator.
pub(crate) struct IndentationFolds;

impl IndentationFolds {
    const SCAN_CHUNK: usize = 4096;

    fn scan_lines<T: TextSnapshot + ?Sized>(text: &T, mut on_line: impl FnMut(ScannedLine)) {
        let len = text.len();
        if len == 0 {
            return;
        }
        let mut offset = 0usize;
        let mut row = 0usize;
        let mut line_start = 0usize;
        let mut indent = 0usize;
        let mut has_content = false;

        while offset < len {
            let mut end = (offset + Self::SCAN_CHUNK).min(len);
            while end > offset && !text.is_char_boundary(end) {
                end -= 1;
            }
            if end == offset {
                break;
            }
            let chunk = text.slice_to_cow(offset..end);
            for (relative, byte) in chunk.as_bytes().iter().enumerate() {
                let global = offset + relative;
                match *byte {
                    b'\n' => {
                        on_line(ScannedLine {
                            start_byte: line_start,
                            indent,
                            blank: !has_content,
                            row,
                        });
                        row += 1;
                        line_start = global + 1;
                        indent = 0;
                        has_content = false;
                    }
                    b' ' => {
                        if !has_content {
                            indent += 1;
                        }
                    }
                    b'\t' => {
                        if !has_content {
                            indent = (indent / 4 + 1) * 4;
                        }
                    }
                    b'\r' => {}
                    _ => has_content = true,
                }
            }
            offset = end;
        }

        if line_start < len {
            on_line(ScannedLine {
                start_byte: line_start,
                indent,
                blank: !has_content,
                row,
            });
        }
    }

    /// Computes indentation-based fold regions by scanning text in bounded
    /// chunks.
    pub(crate) fn compute<T: TextSnapshot + ?Sized>(text: &T) -> Vec<FoldRegion> {
        let mut folds = Vec::new();
        let mut stack: Vec<OpenLine> = Vec::new();
        let mut last_content_row = 0usize;

        Self::scan_lines(text, |line| {
            if line.blank {
                return;
            }
            while let Some(top) = stack.last() {
                if top.indent < line.indent {
                    break;
                }
                let top = stack.pop().expect("stack is non-empty");
                if last_content_row > top.row {
                    folds.push(FoldRegion {
                        start_byte: top.start_byte,
                        end_byte: line.start_byte,
                        start_row: top.row,
                        end_row: last_content_row,
                    });
                }
            }
            stack.push(OpenLine {
                indent: line.indent,
                row: line.row,
                start_byte: line.start_byte,
            });
            last_content_row = line.row;
        });

        let text_len = text.len();
        while let Some(top) = stack.pop() {
            if last_content_row > top.row {
                folds.push(FoldRegion {
                    start_byte: top.start_byte,
                    end_byte: text_len,
                    start_row: top.row,
                    end_row: last_content_row,
                });
            }
        }

        folds.sort_by(|left, right| {
            left.start_row
                .cmp(&right.start_row)
                .then_with(|| right.end_row.cmp(&left.end_row))
                .then_with(|| left.start_byte.cmp(&right.start_byte))
        });
        folds.dedup();
        folds
    }
}

/// Extracts outline entries from a language runtime's tags query.
pub(crate) struct OutlineExtractor;

impl OutlineExtractor {
    /// Extracts outline entries from the language's tags query, when compiled.
    pub(crate) fn tags<T: TextSnapshot + ?Sized>(
        runtime: &LanguageRuntime,
        tree: &Tree,
        text: &T,
    ) -> Vec<OutlineItem> {
        let Some(query) = &runtime.tags_query else {
            return Vec::new();
        };
        let mut cursor = QueryCursor::new();
        let mut matches = cursor.matches(query, tree.root_node(), NodeTextProvider::new(text));
        let mut items = Vec::new();
        while let Some(query_match) = matches.next() {
            let mut kind: Option<String> = None;
            let mut name_node: Option<tree_sitter::Node> = None;
            let mut definition_node: Option<tree_sitter::Node> = None;
            for capture in query_match.captures {
                let Some(capture_name) = query.capture_names().get(capture.index as usize) else {
                    continue;
                };
                if let Some(definition_kind) = capture_name.strip_prefix("definition.") {
                    kind = Some(definition_kind.to_owned());
                    definition_node = Some(capture.node);
                } else if *capture_name == "name" {
                    name_node = Some(capture.node);
                }
            }
            let (Some(kind), Some(name_node)) = (kind, name_node) else {
                continue;
            };
            let name_range = name_node.byte_range();
            let len = text.len();
            if name_range.start > name_range.end
                || name_range.end > len
                || !text.is_char_boundary(name_range.start)
                || !text.is_char_boundary(name_range.end)
            {
                continue;
            }
            let name = text.slice_to_cow(name_range).trim().to_owned();
            if name.is_empty() {
                continue;
            }
            let span = definition_node.unwrap_or(name_node);
            items.push(OutlineItem {
                name,
                kind,
                start_byte: span.start_byte(),
                end_byte: span.end_byte(),
                start_row: span.start_position().row,
                end_row: span.end_position().row,
            });
        }
        items.sort();
        items.dedup();
        items
    }
}
