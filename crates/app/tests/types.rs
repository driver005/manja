use editor::{Editor, TextRange};

use super::*;
use crate::find::{FindResults, SelectionSnapshot};

#[test]
fn binding_spec_and_render_rows_expose_their_fields() {
    let spec = BindingSpec {
        mode: BindingMode::Normal,
        chord: "j",
        behavior: KeyBehavior::Move(editor::Motion::Down),
    };
    assert_eq!(spec.mode, BindingMode::Normal);
    assert_eq!(spec.chord, "j");
    assert_eq!(spec.behavior, KeyBehavior::Move(editor::Motion::Down));

    let row = RenderRow {
        line: 2,
        text: String::from("abc"),
        content_start: 10,
        spans: Vec::new(),
    };
    let data = EditorRenderData {
        scroll_top: 1,
        cursor_line: 2,
        cursor_byte_column: 1,
        selection_ranges: vec![TextRange::new(10, 11)],
        search_ranges: vec![TextRange::new(11, 13)],
        rows: vec![row],
        focused: true,
    };
    assert_eq!(data.scroll_top, 1);
    assert_eq!(data.cursor_line, 2);
    assert_eq!(data.cursor_byte_column, 1);
    assert_eq!(data.selection_ranges, vec![TextRange::new(10, 11)]);
    assert_eq!(data.search_ranges, vec![TextRange::new(11, 13)]);
    assert_eq!(data.rows.len(), 1);
    assert_eq!(data.rows[0].line, 2);
    assert_eq!(data.rows[0].text, "abc");
    assert_eq!(data.rows[0].content_start, 10);
    assert!(data.focused);
    assert!(data.clone().rows[0].spans.is_empty());
}

#[test]
fn find_session_stores_initial_search_state() {
    let editor = Editor::new("abc");
    let prior_selection = SelectionSnapshot::capture(&editor);
    let session = FindSession {
        case_sensitive: true,
        results: FindResults::empty(),
        prior_selection,
        applied_selection: false,
    };
    assert!(session.case_sensitive);
    assert_eq!(session.results.len(), 0);
    assert!(!session.applied_selection);
    assert_eq!(session.prior_selection, SelectionSnapshot::capture(&editor));
}
