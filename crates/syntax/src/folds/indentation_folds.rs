use super::*;

/// Indentation-based fold calculator.
pub(crate) struct IndentationFolds;

impl IndentationFolds {
    pub(super) const SCAN_CHUNK: usize = 4096;

    pub(super) fn scan_lines<T: TextSnapshot + ?Sized>(
        text: &T,
        mut on_line: impl FnMut(ScannedLine),
    ) {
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
