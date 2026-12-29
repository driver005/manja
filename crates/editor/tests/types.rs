use std::borrow::Cow;
use std::ops::Range;

use editor::{
    Command, CommandResult, DisplayLine, DocumentId, EditDelta, LineEnding, Mode, Rope,
    SearchMatch, SearchOptions, SelectionInfo, TextPosition, TextRange, Viewport, VisualMode,
};

#[test]
fn document_id_allocates_unique_ids_and_displays_number() {
    let first = DocumentId::new();
    let second = DocumentId::new();
    assert_ne!(first, second);
    assert!(first.get() > 0);
    assert_eq!(first.to_string(), first.get().to_string());
    let default = DocumentId::default();
    assert_ne!(default, first);
    assert_ne!(default, second);
}

#[test]
fn mode_and_visual_mode_predicates_and_defaults() {
    assert_eq!(Mode::default(), Mode::Normal);
    assert_eq!(VisualMode::default(), VisualMode::Character);
    assert!(Mode::Normal.is_normal());
    assert!(!Mode::Normal.is_insert());
    assert!(!Mode::Normal.is_visual());
    assert!(Mode::Insert.is_insert());
    assert!(!Mode::Insert.is_normal());
    assert!(Mode::Visual(VisualMode::Linewise).is_visual());
    assert!(!Mode::Visual(VisualMode::Blockwise).is_normal());
}

#[test]
fn line_ending_accessors_and_display() {
    let lf: &'static str = LineEnding::Lf.into();
    assert_eq!(lf, "\n");
    assert_eq!(LineEnding::Lf.byte_len(), 1);
    assert_eq!(LineEnding::Lf.to_string(), "\n");
    let crlf: &'static str = LineEnding::CrLf.into();
    assert_eq!(crlf, "\r\n");
    assert_eq!(LineEnding::CrLf.byte_len(), 2);
    assert_eq!(LineEnding::CrLf.to_string(), "\r\n");
    assert_eq!(LineEnding::default(), LineEnding::Lf);
}

#[test]
fn text_range_normalizes_and_converts_to_std_range() {
    let range = TextRange::new(10, 4);
    assert_eq!(range, TextRange { start: 4, end: 10 });
    assert_eq!(range.len(), 6);
    assert!(!range.is_empty());
    assert_eq!(range.as_range(), 4..10);
    assert_eq!(Range::from(range), 4..10);
    assert_eq!(TextRange::from(4..10), range);
    assert_eq!(TextRange::from(Range { start: 10, end: 4 }), range);
    let caret = TextRange::caret(7);
    assert_eq!(caret, TextRange { start: 7, end: 7 });
    assert!(caret.is_empty());
    assert_eq!(caret.len(), 0);
}

#[test]
fn search_options_builders_and_match_staleness() {
    let options = SearchOptions::default();
    assert!(!options.case_sensitive);
    assert!(!options.wrap);
    let options = options.with_case_sensitive(true).with_wrap(true);
    assert_eq!(options, SearchOptions::new(true, true));
    assert!(options.case_sensitive);
    assert!(options.wrap);

    let found = SearchMatch {
        range: TextRange::new(0, 1),
        start: TextPosition {
            line: 0,
            byte_column: 0,
        },
        end: TextPosition {
            line: 0,
            byte_column: 1,
        },
        version: 3,
    };
    assert!(!found.is_stale(3));
    assert!(found.is_stale(4));
}

#[test]
fn selection_info_default_and_has_selection() {
    let info = SelectionInfo::default();
    assert!(!info.has_selection());
    assert_eq!(info.mode, Mode::Normal);
    let selected = SelectionInfo {
        ranges: vec![TextRange::new(0, 2)],
        ..SelectionInfo::default()
    };
    assert!(selected.has_selection());
}

#[test]
fn edit_delta_range_and_kind_accessors() {
    let insert = EditDelta {
        start_byte: 2,
        old_end_byte: 2,
        new_end_byte: 5,
        inserted: Rope::from("abc"),
        version: 1,
    };
    assert_eq!(insert.removed_len(), 0);
    assert_eq!(insert.inserted_len(), 3);
    assert_eq!(insert.old_range(), TextRange::new(2, 2));
    assert_eq!(insert.new_range(), TextRange::new(2, 5));
    assert_eq!(insert.inserted_text(), "abc");
    assert!(insert.is_insert());
    assert!(!insert.is_delete());
    assert!(!insert.is_replace());
    assert!(!insert.is_empty());

    let delete = EditDelta {
        start_byte: 2,
        old_end_byte: 5,
        new_end_byte: 2,
        inserted: Rope::from(""),
        version: 2,
    };
    assert_eq!(delete.removed_len(), 3);
    assert_eq!(delete.inserted_len(), 0);
    assert!(delete.is_delete());
    assert!(!delete.is_replace());
    assert!(!delete.is_insert());
    assert_eq!(delete.old_range(), TextRange::new(2, 5));
    assert_eq!(delete.new_range(), TextRange::new(2, 2));

    let replace = EditDelta {
        start_byte: 1,
        old_end_byte: 4,
        new_end_byte: 3,
        inserted: Rope::from("xy"),
        version: 3,
    };
    assert_eq!(replace.removed_len(), 3);
    assert_eq!(replace.inserted_len(), 2);
    assert!(replace.is_replace());
    assert!(!replace.is_insert());
    assert!(!replace.is_delete());
    assert_eq!(replace.inserted_text(), "xy");

    let empty = EditDelta {
        start_byte: 1,
        old_end_byte: 1,
        new_end_byte: 1,
        inserted: Rope::from(""),
        version: 4,
    };
    assert!(empty.is_empty());
    assert!(!empty.is_insert());
    assert!(!empty.is_delete());
    assert!(!empty.is_replace());

    assert_eq!(insert, insert.clone());
    assert_ne!(insert, delete);
}

#[test]
fn display_line_as_str_returns_text() {
    let line = DisplayLine {
        line: 0,
        text: Cow::Borrowed("hello"),
        range: TextRange::new(0, 5),
        full_range: TextRange::new(0, 6),
        has_line_ending: true,
    };
    assert_eq!(line.as_str(), "hello");
    let owned = DisplayLine {
        text: Cow::Owned(String::from("world")),
        ..line
    };
    assert_eq!(owned.as_str(), "world");
}

#[test]
fn viewport_and_command_result_value_types() {
    let default = Viewport::default();
    assert_eq!(default, Viewport::new(0, 0));
    let viewport = Viewport::new(3, 7);
    assert_eq!(viewport.first_line, 3);
    assert_eq!(viewport.line_count, 7);

    let result = CommandResult {
        changed: true,
        version: 2,
        mode: Mode::Insert,
    };
    assert!(result.changed);
    assert_eq!(result.version, 2);
    assert_eq!(result.mode, Mode::Insert);
    let command = Command::InsertText(String::from("x"));
    assert_eq!(command, Command::InsertText(String::from("x")));
}
