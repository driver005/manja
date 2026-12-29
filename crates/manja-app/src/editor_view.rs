//! Virtualized custom GPUI painting for the single-document editor.
//!
//! Only the rows returned by `Editor::visible_lines(Viewport)` for the current
//! scroll window plus overscan are shaped and painted into one `canvas`. No
//! per-line entity/element tree is retained for the document.
//!
//! GPUI 0.3 API notes (verified against the published `gpui` 0.3.0 examples):
//! - Text is shaped with `Window::text_system().shape_line(...)` and painted
//!   with `ShapedLine::paint(origin, line_height, TextAlign, align_width, ...)`.
//! - Backgrounds (current line, selection, caret) are `PaintQuad`s created with
//!   `fill(Bounds, Hsla)` and submitted through `Window::paint_quad`.
//! - `canvas(prepaint, paint)` is used for the low-level paint pass; the paint
//!   closure receives the element bounds and the value returned by prepaint.

use gpui::{
    App, Bounds, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Font, Hsla, Pixels,
    ShapedLine, SharedString, Styled, TextAlign, TextRun, Window, canvas, fill, font, point, px,
    rgb, size,
};

use manja_editor::TextRange;

use crate::highlight::{TokenClass, TokenSpan, normalize_spans};

/// Monospace font family for editor and gutter text.
pub const EDITOR_FONT_FAMILY: &str = "monospace";
/// Editor font size in logical pixels.
pub const FONT_SIZE: f32 = 14.0;
/// Height of one logical line in logical pixels.
pub const LINE_HEIGHT: f32 = 20.0;
/// Fixed line-number gutter width in logical pixels.
pub const GUTTER_WIDTH: f32 = 56.0;
/// Left padding between the gutter separator and text.
pub const TEXT_PADDING: f32 = 8.0;

const COLOR_BG: u32 = 0x1e1e1e;
const COLOR_GUTTER_BG: u32 = 0x1b1b1b;
const COLOR_BORDER: u32 = 0x333333;
const COLOR_TEXT: u32 = 0xd4d4d4;
const COLOR_MUTED: u32 = 0x858585;
const COLOR_CURRENT_LINE: u32 = 0x2a2d2e;
const COLOR_SELECTION: u32 = 0x264f78;
const COLOR_SEARCH_MATCH: u32 = 0x5a4a1f;
const COLOR_CARET: u32 = 0xaeafad;
const COLOR_CARET_UNFOCUSED: u32 = 0x5a5a5a;

/// One logical line passed to the editor view for painting.
#[derive(Clone, Debug)]
pub struct RenderRow {
    /// Zero-based logical line number.
    pub line: usize,
    /// Line text without its line ending.
    pub text: String,
    /// Absolute byte offset of the line content start in the document.
    pub content_start: usize,
    /// Semantic highlight spans for this line, relative to the line text.
    pub spans: Vec<TokenSpan>,
}

/// Snapshot of everything the editor view needs to paint one frame.
#[derive(Clone, Debug)]
pub struct EditorRenderData {
    /// First visible logical line (top of the editor surface).
    pub scroll_top: usize,
    /// Logical line containing the active cursor.
    pub cursor_line: usize,
    /// Cursor byte column within its line content.
    pub cursor_byte_column: usize,
    /// Selection ranges to highlight (absolute document byte offsets).
    pub selection_ranges: Vec<TextRange>,
    /// Find/search match ranges to highlight (absolute document byte offsets).
    pub search_ranges: Vec<TextRange>,
    /// Visible lines plus overscan from `Editor::visible_lines`.
    pub rows: Vec<RenderRow>,
    /// Whether the editor owns keyboard focus (dims the caret when false).
    pub focused: bool,
}

/// Color for a semantic token class. Theme mapping lives in the app, not in
/// any future syntax provider.
pub fn token_color(class: TokenClass) -> u32 {
    match class {
        TokenClass::Keyword | TokenClass::Tag => 0x569cd6,
        TokenClass::String => 0xce9178,
        TokenClass::Comment => 0x6a9955,
        TokenClass::Number => 0xb5cea8,
        TokenClass::Function => 0xdcdcaa,
        TokenClass::Type => 0x4ec9b0,
        TokenClass::Variable | TokenClass::Attribute => 0x9cdcfe,
        TokenClass::Constant => 0x4fc1ff,
        TokenClass::Operator | TokenClass::Other => COLOR_TEXT,
        TokenClass::Punctuation => 0x808080,
        TokenClass::Invalid => 0xf44747,
    }
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Focus and entity registration used to install the IME/text input handler
/// while the editor surface paints.
pub struct EditorInput<V: EntityInputHandler + 'static> {
    /// Focused shell handle that receives text input.
    pub focus_handle: FocusHandle,
    /// Root shell entity implementing `EntityInputHandler`.
    pub view: Entity<V>,
}

/// Builds the GPUI element for one editor surface frame.
///
/// The returned element is a single `canvas`; row counts stay bounded by the
/// viewport plus overscan regardless of document length. When `input` is
/// supplied, the paint pass registers the shell's `EntityInputHandler` with
/// `Window::handle_input` for IME composition and platform text input.
pub fn editor_view<V: EntityInputHandler + 'static>(
    data: EditorRenderData,
    input: Option<EditorInput<V>>,
) -> impl gpui::IntoElement {
    canvas(
        move |bounds, window, _cx| prepare_editor(bounds, &data, window),
        move |bounds, prepared, window, cx| {
            if let Some(input) = input.as_ref() {
                window.handle_input(
                    &input.focus_handle,
                    ElementInputHandler::new(bounds, input.view.clone()),
                    cx,
                );
            }
            paint_editor(bounds, prepared, window, cx);
        },
    )
    .size_full()
}

struct PreparedEditor {
    rows: Vec<PreparedRow>,
    cursor_line: usize,
    focused: bool,
    content_left: Pixels,
    text_area_width: Pixels,
}

struct PreparedRow {
    line: usize,
    y: Pixels,
    visible: bool,
    shaped: ShapedLine,
    gutter: ShapedLine,
    selections: Vec<(Pixels, Pixels)>,
    search_highlights: Vec<(Pixels, Pixels)>,
    caret_x: Option<Pixels>,
}

fn prepare_editor(
    bounds: Bounds<Pixels>,
    data: &EditorRenderData,
    window: &mut Window,
) -> PreparedEditor {
    let text_system = window.text_system().clone();
    let mono = font(EDITOR_FONT_FAMILY);
    let font_size = px(FONT_SIZE);
    let line_height = px(LINE_HEIGHT);
    let content_left = bounds.left() + px(GUTTER_WIDTH + TEXT_PADDING);
    let text_area_width = (bounds.right() - content_left).max(px(0.0));

    let mut rows = Vec::with_capacity(data.rows.len());
    for row in &data.rows {
        let y = bounds.top() + px((row.line as f32 - data.scroll_top as f32) * LINE_HEIGHT);
        let visible = y + line_height > bounds.top() && y < bounds.bottom();

        let spans = normalize_spans(&row.text, &row.spans);
        let runs = build_line_runs(&row.text, &spans, &mono);
        let shaped =
            text_system.shape_line(SharedString::from(row.text.clone()), font_size, &runs, None);

        let gutter_text = (row.line + 1).to_string();
        let gutter_runs = vec![TextRun {
            len: gutter_text.len(),
            font: mono.clone(),
            color: color(COLOR_MUTED),
            background_color: None,
            underline: None,
            strikethrough: None,
        }];
        let gutter = text_system.shape_line(
            SharedString::from(gutter_text),
            font_size,
            &gutter_runs,
            None,
        );

        let content_end = row.content_start + row.text.len();
        let selections = clip_highlight_ranges(
            &row.text,
            row.content_start,
            content_end,
            &data.selection_ranges,
            &shaped,
            content_left,
            true,
        );
        let search_highlights = clip_highlight_ranges(
            &row.text,
            row.content_start,
            content_end,
            &data.search_ranges,
            &shaped,
            content_left,
            false,
        );

        let caret_x = if row.line == data.cursor_line {
            let local = clamp_boundary(&row.text, data.cursor_byte_column);
            Some(content_left + shaped.x_for_index(local))
        } else {
            None
        };

        rows.push(PreparedRow {
            line: row.line,
            y,
            visible,
            shaped,
            gutter,
            selections,
            search_highlights,
            caret_x,
        });
    }

    PreparedEditor {
        rows,
        cursor_line: data.cursor_line,
        focused: data.focused,
        content_left,
        text_area_width,
    }
}

#[allow(clippy::too_many_arguments)]
fn clip_highlight_ranges(
    text: &str,
    content_start: usize,
    content_end: usize,
    ranges: &[TextRange],
    shaped: &ShapedLine,
    content_left: Pixels,
    show_empty_lines: bool,
) -> Vec<(Pixels, Pixels)> {
    let mut highlights = Vec::new();
    for range in ranges {
        let start = range.start.min(range.end);
        let end = range.start.max(range.end);
        let lo = start.max(content_start);
        let hi = end.min(content_end);
        if lo < hi {
            let local_start = clamp_boundary(text, lo - content_start);
            let local_end = clamp_boundary(text, hi - content_start);
            let x1 = shaped.x_for_index(local_start);
            let x2 = shaped.x_for_index(local_end);
            if x2 > x1 {
                highlights.push((content_left + x1, content_left + x2));
            }
        } else if show_empty_lines && start <= content_start && end > content_end && text.is_empty()
        {
            // Empty selected line: show a small block so linewise/range
            // selections remain visible.
            highlights.push((content_left, content_left + px(8.0)));
        }
    }
    highlights
}

fn clamp_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

fn build_line_runs(text: &str, normalized_spans: &[TokenSpan], mono: &Font) -> Vec<TextRun> {
    if text.is_empty() {
        return Vec::new();
    }
    let base = TextRun {
        len: text.len(),
        font: mono.clone(),
        color: color(COLOR_TEXT),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    if normalized_spans.is_empty() {
        return vec![base];
    }

    let mut runs = Vec::with_capacity(normalized_spans.len() + 1);
    let mut cursor = 0usize;
    for span in normalized_spans {
        if span.start > cursor {
            runs.push(TextRun {
                len: span.start - cursor,
                ..base.clone()
            });
        }
        runs.push(TextRun {
            len: span.end - span.start,
            color: color(token_color(span.class)),
            ..base.clone()
        });
        cursor = span.end;
    }
    if cursor < text.len() {
        runs.push(TextRun {
            len: text.len() - cursor,
            ..base
        });
    }
    runs
}

fn paint_editor(
    bounds: Bounds<Pixels>,
    prepared: PreparedEditor,
    window: &mut Window,
    cx: &mut App,
) {
    let line_height = px(LINE_HEIGHT);

    window.paint_quad(fill(bounds, rgb(COLOR_BG)));
    let gutter_bounds = Bounds::new(bounds.origin, size(px(GUTTER_WIDTH), bounds.size.height));
    window.paint_quad(fill(gutter_bounds, rgb(COLOR_GUTTER_BG)));
    let separator_x = bounds.left() + px(GUTTER_WIDTH);
    let separator = Bounds::new(
        point(separator_x - px(0.5), bounds.top()),
        size(px(1.0), bounds.size.height),
    );
    window.paint_quad(fill(separator, rgb(COLOR_BORDER)));

    for row in &prepared.rows {
        if !row.visible {
            continue;
        }
        let row_bounds = Bounds::new(
            point(prepared.content_left, row.y),
            size(prepared.text_area_width, line_height),
        );
        if row.line == prepared.cursor_line {
            window.paint_quad(fill(row_bounds, rgb(COLOR_CURRENT_LINE)));
        }
        for &(x1, x2) in &row.search_highlights {
            let highlight = Bounds::new(point(x1, row.y), size(x2 - x1, line_height));
            window.paint_quad(fill(highlight, rgb(COLOR_SEARCH_MATCH)));
        }
        for &(x1, x2) in &row.selections {
            let selection = Bounds::new(point(x1, row.y), size(x2 - x1, line_height));
            window.paint_quad(fill(selection, rgb(COLOR_SELECTION)));
        }
    }

    for row in &prepared.rows {
        if !row.visible {
            continue;
        }
        let _ = row.gutter.paint(
            point(separator_x - px(GUTTER_WIDTH), row.y),
            line_height,
            TextAlign::Right,
            Some(px(GUTTER_WIDTH - 12.0)),
            window,
            cx,
        );
        let _ = row.shaped.paint(
            point(prepared.content_left, row.y),
            line_height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
        if let Some(caret_x) = row.caret_x
            && caret_x <= bounds.right()
        {
            let caret_color = if prepared.focused {
                COLOR_CARET
            } else {
                COLOR_CARET_UNFOCUSED
            };
            let caret = Bounds::new(point(caret_x, row.y), size(px(2.0), line_height));
            window.paint_quad(fill(caret, rgb(caret_color)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::highlight::TokenClass;

    #[test]
    fn token_runs_cover_text_and_apply_spans() {
        let mono = font(EDITOR_FONT_FAMILY);
        let text = "fn x";
        let base_runs = build_line_runs(text, &[], &mono);
        assert_eq!(base_runs.len(), 1);
        assert_eq!(base_runs[0].len, text.len());
        assert_eq!(base_runs[0].color, color(COLOR_TEXT));

        let spans = normalize_spans(
            text,
            &[
                TokenSpan::new(0, 2, TokenClass::Keyword),
                TokenSpan::new(3, 4, TokenClass::Variable),
            ],
        );
        let runs = build_line_runs(text, &spans, &mono);
        assert_eq!(runs.iter().map(|run| run.len).sum::<usize>(), text.len());
        assert_eq!(runs[0].color, color(token_color(TokenClass::Keyword)));
        assert_eq!(runs[1].len, 1);
        assert_eq!(runs[1].color, color(COLOR_TEXT));
        assert_eq!(runs[2].color, color(token_color(TokenClass::Variable)));
    }

    #[test]
    fn empty_lines_need_no_runs() {
        let mono = font(EDITOR_FONT_FAMILY);
        assert!(build_line_runs("", &[], &mono).is_empty());
    }
}
