use floem_rope::Rope;
use manja_syntax::{
    ByteEdit, HighlightSet, SnapshotOptions, SyntaxError, SyntaxService, SyntaxSession,
    SyntaxSnapshot, TextEdit, TextSnapshot,
};

fn normalized(highlights: &HighlightSet) -> Vec<(usize, usize, String)> {
    let mut spans: Vec<_> = highlights
        .spans()
        .iter()
        .map(|span| {
            (
                span.start_byte,
                span.end_byte,
                highlights
                    .name(span.highlight)
                    .unwrap_or("<unknown>")
                    .to_owned(),
            )
        })
        .collect();
    spans.sort();
    spans.dedup();
    spans
}

fn has_span_named(snapshot: &SyntaxSnapshot, name: &str) -> bool {
    snapshot.highlights().spans().iter().any(|span| {
        snapshot
            .highlight_name(span.highlight)
            .is_some_and(|highlight| {
                highlight == name || highlight.starts_with(&format!("{name}."))
            })
    })
}

#[test]
fn public_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<SyntaxService>();
    assert_send_sync::<SyntaxSession>();
    assert_send_sync::<SyntaxSnapshot>();
    assert_send_sync::<HighlightSet>();
}

#[test]
fn text_snapshot_implementations_agree() {
    let source = "fn main() {\n    let x = 1;\n}\n";
    let rope = Rope::from(source);
    let string = source.to_owned();

    assert_eq!(rope.len(), source.len());
    assert_eq!(string.len(), source.len());
    assert_eq!(TextSnapshot::slice_to_cow(&rope, 0..2).as_ref(), "fn");
    assert_eq!(TextSnapshot::slice_to_cow(source, 0..2).as_ref(), "fn");
    assert_eq!(TextSnapshot::slice_to_cow(&string, 0..2).as_ref(), "fn");
    for offset in [0, 3, 11, 12, 29, source.len()] {
        let expected = TextSnapshot::point_at(source, offset);
        assert_eq!(TextSnapshot::point_at(&rope, offset), expected);
        assert_eq!(TextSnapshot::point_at(&string, offset), expected);
    }
    assert!(TextSnapshot::is_char_boundary(&rope, source.len()));
    assert!(!TextSnapshot::is_char_boundary(&rope, source.len() + 1));
}

#[test]
fn rust_and_json_parse_and_highlight() {
    let service = SyntaxService::new();
    let rust_source =
        "fn main() {\n    let message = \"hello\";\n    println!(\"{}\", message);\n}\n";
    let rust_rope = Rope::from(rust_source);
    let session = service.open("rust", 1, &rust_rope).expect("rust session");
    assert_eq!(session.language_id(), "rust");
    assert!(!session.has_errors());
    let snapshot = session.full_snapshot(&rust_rope).expect("rust snapshot");
    assert_eq!(snapshot.version(), 1);
    assert!(!snapshot.has_errors());
    assert!(has_span_named(&snapshot, "keyword"), "keyword spans");
    assert!(has_span_named(&snapshot, "string"), "string spans");
    assert!(has_span_named(&snapshot, "function"), "function spans");
    assert!(
        snapshot
            .highlights()
            .name(snapshot.highlights().spans()[0].highlight)
            .is_some()
    );

    let json_source = "{\"name\": \"manja\", \"count\": 3, \"ok\": true, \"nothing\": null}\n";
    let json_session = service.open("json", 1, json_source).expect("json session");
    assert!(!json_session.has_errors());
    let json_snapshot = json_session
        .full_snapshot(json_source)
        .expect("json snapshot");
    assert!(!json_snapshot.has_errors());
    assert!(has_span_named(&json_snapshot, "string"));
    assert!(has_span_named(&json_snapshot, "number"));
    assert!(has_span_named(&json_snapshot, "constant"));
    assert!(has_span_named(&json_snapshot, "string.special.key"));
}

#[test]
fn markdown_parse_and_highlight() {
    let source = "# Heading\n\nSome **bold** text with `code`.\n\n- item\n";
    let session = SyntaxSession::open("markdown", 3, source).expect("markdown session");
    assert!(!session.has_errors());
    let snapshot = session.full_snapshot(source).expect("markdown snapshot");
    assert_eq!(snapshot.version(), 3);
    assert!(!snapshot.has_errors());
    assert!(
        has_span_named(&snapshot, "text.title") || has_span_named(&snapshot, "markup.heading"),
        "markdown heading highlight missing: {:?}",
        normalized(snapshot.highlights())
    );
}

#[test]
fn incremental_edit_reparse_rejects_stale_versions_and_updates_highlights() {
    let mut rope = Rope::from("fn main() {\n    let value = 1;\n}\n");
    let mut session = SyntaxSession::open("rust", 1, &rope).expect("session");
    let before = session.full_snapshot(&rope).expect("before snapshot");
    assert!(!before.has_errors());
    assert!(!has_span_named(&before, "string"));

    let insertion_offset = rope.len() - 2;
    let inserted = "    let text = \"incremental\";\n";
    let old_rope = rope.clone();
    rope.edit(insertion_offset..insertion_offset, inserted);
    session
        .apply_byte_edit(
            2,
            ByteEdit::insert(insertion_offset, inserted.len()),
            &old_rope,
            &rope,
        )
        .expect("incremental edit");
    assert_eq!(session.version(), 2);
    assert_eq!(session.text_len(), rope.len());
    assert!(!session.has_errors());

    let after = session.full_snapshot(&rope).expect("after snapshot");
    assert_eq!(after.version(), 2);
    assert!(!after.has_errors());
    assert!(
        has_span_named(&after, "string"),
        "new string should be highlighted"
    );
    assert!(normalized(after.highlights()).len() > normalized(before.highlights()).len());

    // Replaying the old version or an equal version is stale.
    let stale = session.apply_byte_edit(
        2,
        ByteEdit::delete(insertion_offset, inserted.len()),
        &rope,
        &old_rope,
    );
    assert!(matches!(
        stale,
        Err(SyntaxError::StaleVersion {
            current: 2,
            requested: 2
        })
    ));
    let edit = TextEdit::from_byte_edit(
        ByteEdit::insert(insertion_offset, inserted.len()),
        &old_rope,
        &rope,
    )
    .unwrap();
    assert!(matches!(
        session.apply_edit(1, &edit, &rope),
        Err(SyntaxError::StaleVersion { .. })
    ));
    assert!(matches!(
        session.snapshot_at(1, &rope, SnapshotOptions::full()),
        Err(SyntaxError::StaleVersion {
            current: 2,
            requested: 1
        })
    ));
    assert!(
        session
            .snapshot_at(2, &rope, SnapshotOptions::full())
            .is_ok()
    );

    // State was unchanged by rejected edits.
    assert_eq!(session.version(), 2);
    assert_eq!(session.text_len(), rope.len());
}

#[test]
fn text_edit_application_and_deletion() {
    let old = "fn main() {\n    let value = 1;\n}\n".to_owned();
    let new = old.replace("1", "42");
    let offset = old.find('1').unwrap();
    let byte_edit = ByteEdit::replace(offset, 1, 2);
    let edit = TextEdit::from_byte_edit(byte_edit, &old, &new).expect("valid edit");
    let mut session = SyntaxSession::open("rust", 10, &old).expect("session");
    session.apply_edit(11, &edit, &new).expect("apply edit");
    assert_eq!(session.version(), 11);
    let snapshot = session.full_snapshot(&new).expect("snapshot");
    assert!(!snapshot.has_errors());
    let number_span = snapshot
        .highlights()
        .spans()
        .iter()
        .find(|span| {
            snapshot.highlight_name(span.highlight).is_some_and(|name| {
                name.starts_with("number") || name.starts_with("constant.builtin")
            })
        })
        .expect("number highlight");
    assert_eq!(number_span.start_byte, offset);
    assert_eq!(number_span.end_byte, offset + 2);

    let delete_start = new.find("    let value = 42;\n").unwrap();
    let deleted = new.replace("    let value = 42;\n", "");
    session
        .apply_byte_edit(
            12,
            ByteEdit::delete(delete_start, new.len() - deleted.len()),
            &new,
            &deleted,
        )
        .expect("delete");
    assert_eq!(session.text_len(), deleted.len());
    assert!(!session.has_errors());
}

#[test]
fn malformed_source_is_handled_gracefully() {
    let broken = "fn main( {\n    let x = ;\n    ???\n";
    let session = SyntaxSession::open("rust", 1, broken).expect("malformed source still parses");
    assert!(session.has_errors());
    let snapshot = session.full_snapshot(broken).expect("snapshot");
    assert!(snapshot.has_errors());
    assert!(has_span_named(&snapshot, "keyword"));
    assert!(snapshot.highlights_in(broken, 0..broken.len()).is_ok());
    let visible = snapshot
        .highlights_in(broken, 0..1.min(broken.len()))
        .expect("small visible range");
    assert!(visible.spans().iter().all(|span| span.end_byte <= 1));
}

#[test]
fn visible_range_filtering_and_ranges() {
    let source = "fn first() -> i32 {\n    1\n}\n\nfn second() -> i32 {\n    2\n}\n";
    let rope = Rope::from(source);
    let session = SyntaxSession::open("rust", 1, &rope).expect("session");
    let full = session.full_snapshot(&rope).expect("full");
    let split = source.find("fn second").unwrap();
    let range = 0..split;
    let visible = session
        .snapshot(&rope, SnapshotOptions::visible(range.clone()))
        .expect("visible");
    assert!(!visible.highlights().is_empty());
    assert!(
        visible
            .highlights()
            .spans()
            .iter()
            .all(|span| span.start_byte >= range.start && span.end_byte <= range.end)
    );
    assert!(
        visible.highlights().spans().len() < full.highlights().spans().len(),
        "visible snapshot should not include later function highlights"
    );

    let requery = full
        .highlights_in(&rope, range.clone())
        .expect("range highlight");
    assert_eq!(
        normalized(&requery),
        normalized(
            session
                .visible_snapshot(&rope, range.clone())
                .unwrap()
                .highlights()
        )
    );
    assert!(
        requery
            .spans()
            .iter()
            .all(|span| span.start_byte < split && span.end_byte <= split)
    );
    assert_eq!(
        full.highlights_in(&rope, 0..source.len()).unwrap(),
        full.highlights().clone()
    );
    // Folds and outline are omitted for visible snapshots.
    assert!(visible.folds().is_empty());
    assert!(visible.outline().is_empty());

    assert!(matches!(
        session.full_snapshot(&source[..source.len() - 1]),
        Err(SyntaxError::TextLengthMismatch { .. })
    ));
    let reversed = full.highlights_in(&rope, split..0);
    assert!(matches!(reversed, Err(SyntaxError::InvalidRange { .. })));
    let outside = full.highlights_in(&rope, 0..rope.len() + 1);
    assert!(matches!(outside, Err(SyntaxError::InvalidRange { .. })));
    assert!(matches!(
        session.snapshot(&rope, SnapshotOptions::visible(1000..1001)),
        Err(SyntaxError::InvalidRange { .. })
    ));
}

#[test]
fn markdown_injection_highlights_nested_rust() {
    let source = "# Title\n\n```rust\nfn injected() -> i32 {\n    42\n}\n```\n";
    let rope = Rope::from(source);
    let session = SyntaxSession::open("markdown", 1, &rope).expect("markdown session");
    let snapshot = session.full_snapshot(&rope).expect("snapshot");
    assert!(!snapshot.has_errors());
    let content_start = source.find("fn injected").unwrap();
    let content_end = source[content_start..].find("\n```").unwrap() + content_start;

    let injected_keyword = snapshot.highlights().spans().iter().find(|span| {
        snapshot
            .highlight_name(span.highlight)
            .is_some_and(|name| name.starts_with("keyword"))
            && span.start_byte >= content_start
            && span.end_byte <= content_end
    });
    assert!(
        injected_keyword.is_some(),
        "nested rust keyword missing; spans: {:?}",
        normalized(snapshot.highlights())
    );
    assert!(
        snapshot.highlights().spans().iter().any(|span| {
            snapshot
                .highlight_name(span.highlight)
                .is_some_and(|name| name.starts_with("function"))
                && span.start_byte >= content_start
                && span.end_byte <= content_end
        }),
        "nested rust function capture missing; spans: {:?}",
        normalized(snapshot.highlights())
    );

    // Visible-range highlighting still follows the injection.
    let visible = snapshot
        .highlights_in(&rope, content_start..content_end)
        .expect("visible injected");
    assert!(visible.spans().iter().any(|span| {
        visible
            .name(span.highlight)
            .is_some_and(|name| name.starts_with("keyword"))
    }));

    // The tree-sitter-highlight contiguous path also follows the injection.
    let contiguous = session.highlight_contiguous(source).expect("contiguous");
    assert!(contiguous.spans().iter().any(|span| {
        contiguous
            .name(span.highlight)
            .is_some_and(|name| name.starts_with("keyword"))
    }));
}

#[test]
fn rust_macro_injection_self_language() {
    let source = "macro_rules! make { () => { fn generated() {} }; }\nfn main() {}\n";
    let session = SyntaxSession::open("rust", 1, source).expect("rust session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    assert!(has_span_named(&snapshot, "keyword"));
    // Self-injections must terminate at the depth limit instead of looping.
    assert!(!snapshot.highlights().is_empty());
}

#[test]
fn unknown_language_and_unknown_extension() {
    let service = SyntaxService::new();
    let error = service.open("not-a-real-language", 1, "text").unwrap_err();
    assert!(matches!(error, SyntaxError::UnknownLanguage(_)));
    assert!(service.detect_language("file.unknownext").is_none());
    assert_eq!(
        service
            .detect_language("/tmp/main.rs")
            .map(|definition| definition.id),
        Some("rust")
    );
    assert!(service.supports_language("rust"));
    assert!(!service.supports_language("not-a-real-language"));
}

#[test]
fn invalid_edits_are_rejected_without_changing_state() {
    let old = "fn main() {}\n";
    let mut session = SyntaxSession::open("rust", 1, old).expect("session");

    let too_far = ByteEdit::delete(old.len() + 5, 1);
    let error = session
        .apply_byte_edit(2, too_far, old, old)
        .expect_err("out of bounds");
    assert!(matches!(error, SyntaxError::InvalidEdit(_)));
    assert_eq!(session.version(), 1);

    let reversed = ByteEdit::new(5, 2, 5);
    assert!(matches!(
        session.apply_byte_edit(2, reversed, old, old),
        Err(SyntaxError::InvalidEdit(_))
    ));

    let mismatched = ByteEdit::insert(0, 1);
    assert!(matches!(
        session.apply_byte_edit(2, mismatched, old, old),
        Err(SyntaxError::InvalidEdit(_))
    ));

    let new = format!("x{old}");
    let edit = TextEdit::from_byte_edit(ByteEdit::insert(0, 1), old, &new).unwrap();
    let wrong_text = format!("yy{old}");
    assert!(matches!(
        session.apply_edit(2, &edit, &wrong_text),
        Err(SyntaxError::TextLengthMismatch { .. })
    ));

    let mut wrong_position = edit;
    wrong_position.start_position.column += 1;
    assert!(matches!(
        session.apply_edit(2, &wrong_position, &new),
        Err(SyntaxError::InvalidEdit(_))
    ));

    let wrong_old_text = "fn other() {}\n";
    assert!(matches!(
        session.apply_byte_edit(2, ByteEdit::insert(0, 1), wrong_old_text, &new),
        Err(SyntaxError::TextLengthMismatch { .. })
    ));

    // An edit whose offsets split a multi-byte UTF-8 character is invalid.
    let unicode_old = "// é\nfn main() {}\n";
    let mut unicode_session = SyntaxSession::open("rust", 1, unicode_old).expect("session");
    let char_start = unicode_old.find('é').unwrap();
    let split_inside_char = ByteEdit::new(char_start + 1, char_start + 2, char_start + 2);
    assert!(matches!(
        unicode_session.apply_byte_edit(2, split_inside_char, unicode_old, unicode_old),
        Err(SyntaxError::InvalidEdit(_))
    ));
    assert_eq!(unicode_session.version(), 1);
}

#[test]
fn folds_and_outline_are_available() {
    let source = "fn helper(x: i32) -> i32 {\n    if x > 0 {\n        x + 1\n    } else {\n        x - 1\n    }\n}\n\nstruct Thing {\n    value: i32,\n}\n";
    let session = SyntaxSession::open("rust", 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    assert!(!snapshot.folds().is_empty(), "expected indentation folds");
    let root_fold = snapshot
        .folds()
        .iter()
        .find(|fold| fold.start_row == 0)
        .expect("function fold");
    assert!(root_fold.end_row >= 5);
    assert!(root_fold.start_byte == 0);
    assert!(root_fold.end_byte <= source.len());

    let names: Vec<_> = snapshot
        .outline()
        .iter()
        .map(|item| (item.name.as_str(), item.kind.as_str()))
        .collect();
    assert!(
        names
            .iter()
            .any(|(name, kind)| *name == "helper" && *kind == "function"),
        "outline: {names:?}"
    );
    assert!(
        names
            .iter()
            .any(|(name, kind)| *name == "Thing" && *kind == "class"),
        "outline: {names:?}"
    );
}

#[test]
fn all_builtin_languages_open_and_produce_highlights() {
    let service = SyntaxService::new();
    let samples: &[(&str, &str)] = &[
        ("rust", "fn main() { let x = 1; }\n"),
        ("json", "{\"a\": [1, true, null]}\n"),
        ("markdown", "# Heading\n\nParagraph with `code`.\n"),
        ("markdown_inline", "**bold** and `code`\n"),
        ("toml", "[package]\nname = \"manja\"\nversion = \"0.1.0\"\n"),
        (
            "typescript",
            "const value: number = 42;\nfunction add(a: number, b: number) { return a + b; }\n",
        ),
        (
            "tsx",
            "interface Props { name: string }\nconst element: Props = <div className=\"x\">{1 + 2}</div>;\n",
        ),
        (
            "python",
            "def greet(name: str) -> str:\n    return f\"hi {name}\"\n",
        ),
        ("yaml", "name: manja\nitems:\n  - one\n  - 2\n"),
        (
            "bash",
            "#!/usr/bin/env bash\nname=\"manja\"\necho \"$name\"\n",
        ),
        (
            "javascript",
            "const add = (a, b) => a + b;\nconsole.log(add(1, 2));\n",
        ),
        ("css", "body { color: red; margin: 0; }\n"),
        (
            "html",
            "<!doctype html><html><body><script>let x = 1;</script></body></html>\n",
        ),
    ];
    for (language, sample) in samples {
        let session = service.open(language, 1, *sample).expect(language);
        assert!(!session.has_errors(), "{language} sample has errors");
        let snapshot = session.full_snapshot(*sample).expect(language);
        assert!(
            !snapshot.highlights().is_empty(),
            "{language} produced no highlights"
        );
        let contiguous = session
            .highlight_contiguous(sample)
            .expect("contiguous highlight");
        assert!(
            !contiguous.is_empty(),
            "{language} produced no contiguous highlights"
        );
    }
    // HTML injects JavaScript inside <script>.
    let html = "<html><body><script>let injected = 1;</script></body></html>";
    let session = service.open("html", 1, html).expect("html");
    let snapshot = session.full_snapshot(html).expect("html snapshot");
    let script_start = html.find("let injected").unwrap();
    assert!(snapshot.highlights().spans().iter().any(|span| {
        snapshot
            .highlight_name(span.highlight)
            .is_some_and(|name| name.starts_with("keyword"))
            && span.start_byte >= script_start
    }));
}

#[test]
fn error_query_and_stale_snapshot_do_not_panic() {
    let source = "fn main() {}\n";
    let session = SyntaxSession::open("rust", 7, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    assert!(snapshot.matches_version(7));
    assert!(!snapshot.matches_version(8));
    assert!(snapshot.highlight_contiguous(source).is_ok());
    assert!(matches!(
        snapshot.highlight_contiguous("short"),
        Err(SyntaxError::TextLengthMismatch { .. })
    ));
    let empty = session
        .visible_snapshot(source, 0..0)
        .expect("empty range snapshot");
    assert!(empty.highlights().is_empty());
}
