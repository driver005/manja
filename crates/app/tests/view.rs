use super::*;
use editor::Motion;

#[test]
fn viewport_requests_visible_lines_plus_overscan() {
    let viewport = ViewportState::new(5);
    assert_eq!(viewport.first_line(), 0);
    assert_eq!(viewport.visible_rows(), 5);
    assert_eq!(
        viewport.render_viewport(100),
        Viewport::new(0, 5 + OVERSCAN_LINES * 2)
    );

    let mut scrolled = ViewportState::new(5);
    scrolled.scroll_lines(10, 100);
    assert_eq!(scrolled.first_line(), 10);
    assert_eq!(scrolled.render_viewport(100), Viewport::new(8, 9));
}

#[test]
fn cursor_movement_adjusts_scroll_and_clamps() {
    let mut viewport = ViewportState::new(5);
    viewport.ensure_line_visible(10, 100);
    assert_eq!(viewport.first_line(), 6);

    viewport.ensure_line_visible(4, 100);
    assert_eq!(viewport.first_line(), 4);

    viewport.ensure_line_visible(2, 100);
    assert_eq!(viewport.first_line(), 2);

    viewport.ensure_line_visible(2, 100);
    assert_eq!(viewport.first_line(), 2);

    viewport.scroll_lines(1_000, 100);
    assert_eq!(viewport.first_line(), 95);
    viewport.scroll_lines(-1_000, 100);
    assert_eq!(viewport.first_line(), 0);

    // Empty/single-line documents still clamp at line zero.
    viewport.scroll_lines(5, 1);
    assert_eq!(viewport.first_line(), 0);
    viewport.ensure_line_visible(0, 1);
    assert_eq!(viewport.render_viewport(1), Viewport::new(0, 9));
}

#[test]
fn wheel_scroll_accumulates_fractional_lines() {
    let mut viewport = ViewportState::new(10);
    viewport.scroll_by_lines(0.4, 100);
    assert_eq!(viewport.first_line(), 0);
    viewport.scroll_by_lines(0.7, 100);
    assert_eq!(viewport.first_line(), 1);
    viewport.scroll_by_lines(-1.0, 100);
    assert_eq!(viewport.first_line(), 0);
    viewport.scroll_by_lines(f32::NAN, 100);
    assert_eq!(viewport.first_line(), 0);
}

#[test]
fn page_scroll_and_resize_adjust_viewport() {
    let mut viewport = ViewportState::new(10);
    viewport.scroll_page(1, 100);
    assert_eq!(viewport.first_line(), 9);
    viewport.scroll_page(-1, 100);
    assert_eq!(viewport.first_line(), 0);

    viewport.scroll_lines(20, 100);
    assert_eq!(viewport.first_line(), 20);
    viewport.resize(4, 100, 24);
    assert_eq!(viewport.first_line(), 21);
    assert_eq!(viewport.visible_rows(), 4);
    viewport.resize(20, 100, 24);
    assert_eq!(viewport.first_line(), 21);
    viewport.resize(20, 100, 1);
    assert_eq!(viewport.first_line(), 1);
}

#[test]
fn visible_row_count_handles_tiny_windows() {
    assert_eq!(visible_row_count(800.0, 60.0, 20.0), 37);
    assert_eq!(visible_row_count(10.0, 60.0, 20.0), 1);
    assert_eq!(visible_row_count(100.0, 0.0, 0.0), 1);
}

#[test]
fn path_and_title_formatting() {
    assert_eq!(path_label(None), "untitled");
    assert_eq!(path_label(Some(Path::new("/tmp/demo.rs"))), "/tmp/demo.rs");
    assert_eq!(document_label(None, false), "untitled [clean]");
    assert_eq!(
        document_label(Some(Path::new("/tmp/demo.rs")), true),
        "/tmp/demo.rs [modified]"
    );
    assert_eq!(document_title(None, false), "untitled [clean] - Manja");
    assert_eq!(
        document_title(Some(Path::new("/tmp/demo.rs")), true),
        "/tmp/demo.rs [modified] - Manja"
    );
}

#[test]
fn cursor_and_status_formatting_handles_empty_and_unicode_lines() {
    let editor = Editor::new("");
    assert_eq!(cursor_status(&editor), "Ln 1, Col 1");
    assert_eq!(status_right(&editor), "NORMAL  Ln 1, Col 1  v0  clean");

    let mut editor = Editor::new("é😀\nabc");
    editor.set_mode(Mode::Insert);
    editor.set_cursor(6);
    assert_eq!(editor.cursor_position().line, 0);
    assert_eq!(editor.cursor_position().byte_column, 6);
    assert_eq!(cursor_status(&editor), "Ln 1, Col 3");

    editor.move_cursor(Motion::Down, 1, false);
    assert_eq!(cursor_status(&editor), "Ln 2, Col 3");
    assert_eq!(mode_label(Mode::Insert), "INSERT");
    assert_eq!(
        mode_label(Mode::Visual(editor::VisualMode::Blockwise)),
        "V-BLOCK"
    );

    editor.insert_text("!");
    assert_eq!(cursor_status(&editor), "Ln 2, Col 4");
    assert!(status_right(&editor).contains("v1"));
    assert!(status_right(&editor).ends_with("modified"));
}

#[test]
fn viewport_helpers_clamp_zero_dimensions_and_invalid_scroll() {
    let viewport = ViewportState::new(0);
    assert_eq!(viewport.visible_rows(), 1);
    assert_eq!(viewport.max_first_line(0), 0);
    assert_eq!(viewport.max_first_line(10), 9);

    let mut viewport = ViewportState::new(5);
    viewport.scroll_page(0, 100);
    assert_eq!(viewport.first_line(), 0);
    viewport.scroll_by_lines(f32::INFINITY, 100);
    assert_eq!(viewport.first_line(), 0);
    viewport.resize(0, 100, 0);
    assert_eq!(viewport.visible_rows(), 1);
    viewport.scroll_lines(500, 100);
    assert_eq!(viewport.first_line(), 99);
    assert_eq!(viewport.render_viewport(100), Viewport::new(97, 5));
}

#[test]
fn visible_row_count_rejects_negative_dimensions() {
    assert_eq!(visible_row_count(100.0, 200.0, 20.0), 1);
    assert_eq!(visible_row_count(100.0, 0.0, -20.0), 1);
    assert_eq!(visible_row_count(80.0, 0.0, 20.0), 4);
}

#[test]
fn mode_labels_cover_all_modes() {
    assert_eq!(mode_label(Mode::Normal), "NORMAL");
    assert_eq!(mode_label(Mode::Insert), "INSERT");
    assert_eq!(
        mode_label(Mode::Visual(editor::VisualMode::Character)),
        "VISUAL"
    );
    assert_eq!(
        mode_label(Mode::Visual(editor::VisualMode::Linewise)),
        "V-LINE"
    );
    assert_eq!(
        mode_label(Mode::Visual(editor::VisualMode::Blockwise)),
        "V-BLOCK"
    );
}

#[test]
fn character_column_handles_unicode_and_out_of_range_offsets() {
    assert_eq!(character_column("", 0), 1);
    assert_eq!(character_column("é😀", 0), 1);
    assert_eq!(character_column("é😀", 1), 1);
    assert_eq!(character_column("é😀", 2), 2);
    assert_eq!(character_column("é😀", 3), 2);
    assert_eq!(character_column("é😀", 6), 3);
    assert_eq!(character_column("é😀", 999), 3);
}
