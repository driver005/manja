use abi::ManjaStatus;
use syntax::{
    ByteEdit, LineColumn, SnapshotOptions, SyntaxError, SyntaxService, SyntaxSession, TextEdit,
};

mod fixture;
use fixture::LanguageFixture;

#[test]
fn service_new_default_clone_copy_and_open() {
    let fixture = LanguageFixture::rust();
    let source = "fn main() {}\n";
    let service = SyntaxService::new();
    let copy = service;
    #[allow(clippy::clone_on_copy)]
    let cloned = service.clone();
    assert_eq!(format!("{service:?}"), "SyntaxService");
    assert_eq!(format!("{copy:?}"), "SyntaxService");
    assert_eq!(format!("{cloned:?}"), "SyntaxService");
    #[allow(clippy::default_constructed_unit_structs)]
    let default = SyntaxService::default();
    let session = default
        .open(&fixture.descriptor, 3, source)
        .expect("open session");
    assert_eq!(session.language_id(), "rust");
    assert_eq!(session.version(), 3);
    assert_eq!(session.text_len(), source.len());
    assert!(!session.has_errors());
    assert_eq!(session.tree().root_node().kind(), "source_file");

    let invalid = LanguageFixture::rust().with_descriptor_abi_major(2);
    let error = service
        .open(&invalid.descriptor, 1, source)
        .expect_err("descriptor ABI mismatch");
    assert_eq!(error.status_code(), ManjaStatus::ABI_MISMATCH);
}

#[test]
fn session_debug_malformed_source_and_empty_document() {
    let fixture = LanguageFixture::rust();
    let malformed = "fn broken( {";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, malformed)
        .expect("malformed session");
    assert!(session.has_errors());
    assert!(format!("{session:?}").contains("SyntaxSession"));
    assert!(format!("{session:?}").contains("language_id: \"rust\""));
    assert!(format!("{session:?}").contains("has_errors: true"));

    let empty_session =
        SyntaxSession::from_descriptor(&fixture.descriptor, 0, "").expect("empty session");
    assert_eq!(empty_session.version(), 0);
    assert_eq!(empty_session.text_len(), 0);
    assert!(!empty_session.has_errors());
    assert!(
        empty_session
            .highlight_contiguous("")
            .expect("empty")
            .is_empty()
    );
    let snapshot = empty_session.full_snapshot("").expect("empty snapshot");
    assert!(snapshot.highlights().is_empty());
    assert!(snapshot.folds().is_empty());
    assert!(snapshot.outline().is_empty());
}

#[test]
fn session_descriptor_error_variants() {
    let source = "fn main() {}\n";

    let tiny = LanguageFixture::rust().with_struct_size(4);
    let error =
        SyntaxSession::from_descriptor(&tiny.descriptor, 1, source).expect_err("tiny descriptor");
    assert!(matches!(error, SyntaxError::InvalidDescriptor(_)));
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);

    let mismatch = LanguageFixture::rust().with_descriptor_abi_major(2);
    assert_eq!(
        SyntaxSession::from_descriptor(&mismatch.descriptor, 1, source).expect_err("abi mismatch"),
        SyntaxError::DescriptorAbiMismatch {
            expected: 1,
            actual: 2,
        }
    );

    let bad_grammar = LanguageFixture::rust().with_grammar_abi(14);
    let error = SyntaxSession::from_descriptor(&bad_grammar.descriptor, 1, source)
        .expect_err("grammar abi");
    assert!(matches!(error, SyntaxError::InvalidDescriptor(_)));
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);

    let no_grammar = LanguageFixture::new("none", "", "", "", "", None);
    let error = SyntaxSession::from_descriptor(&no_grammar.descriptor, 1, source)
        .expect_err("missing grammar");
    assert!(matches!(error, SyntaxError::GrammarUnavailable { .. }));
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);

    let null_grammar = LanguageFixture::rust().with_null_grammar();
    let error = SyntaxSession::from_descriptor(&null_grammar.descriptor, 1, source)
        .expect_err("null grammar");
    assert!(matches!(error, SyntaxError::GrammarUnavailable { .. }));
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);

    let invalid_id = LanguageFixture::rust().with_invalid_id_bytes();
    let error =
        SyntaxSession::from_descriptor(&invalid_id.descriptor, 1, source).expect_err("invalid id");
    assert!(matches!(error, SyntaxError::InvalidDescriptor(_)));

    let invalid_query = LanguageFixture::rust().with_invalid_utf8_highlights();
    let error = SyntaxSession::from_descriptor(&invalid_query.descriptor, 1, source)
        .expect_err("invalid query utf8");
    assert!(matches!(error, SyntaxError::InvalidDescriptor(_)));

    let bad_highlights = LanguageFixture::rust().with_query_text("(not_a_node) @x", "", "", "");
    let error = SyntaxSession::from_descriptor(&bad_highlights.descriptor, 1, source)
        .expect_err("bad highlights");
    assert!(matches!(
        error,
        SyntaxError::Query {
            kind: "highlights",
            ..
        }
    ));
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);

    let bad_injections = LanguageFixture::rust().with_query_text(
        tree_sitter_rust::HIGHLIGHTS_QUERY,
        "(not_a_node) @injection.content",
        "",
        "",
    );
    let error = SyntaxSession::from_descriptor(&bad_injections.descriptor, 1, source)
        .expect_err("bad injections");
    assert!(matches!(
        error,
        SyntaxError::Query {
            kind: "injections",
            ..
        }
    ));

    let bad_locals = LanguageFixture::rust().with_query_text(
        tree_sitter_rust::HIGHLIGHTS_QUERY,
        "",
        "(not_a_node) @local.definition",
        "",
    );
    let error =
        SyntaxSession::from_descriptor(&bad_locals.descriptor, 1, source).expect_err("bad locals");
    assert!(matches!(error, SyntaxError::Query { .. }));
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);

    let bad_tags = LanguageFixture::rust().with_query_text(
        tree_sitter_rust::HIGHLIGHTS_QUERY,
        "",
        "",
        "(not_a_node) @name",
    );
    let session = SyntaxSession::from_descriptor(&bad_tags.descriptor, 1, source)
        .expect("invalid tags query is ignored");
    assert!(
        session
            .full_snapshot(source)
            .expect("snapshot")
            .outline()
            .is_empty()
    );
}

#[test]
fn session_apply_edit_and_stale_errors() {
    let fixture = LanguageFixture::rust();
    let old = "fn main() {\n    let value = 1;\n}\n";
    let new = old.replace('1', "42");
    let offset = old.find('1').expect("digit");
    let mut session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, old).expect("session");
    let edit =
        TextEdit::from_byte_edit(ByteEdit::replace(offset, 1, 2), old, &new).expect("text edit");
    session.apply_edit(2, &edit, &new).expect("apply edit");
    assert_eq!(session.version(), 2);
    assert_eq!(session.text_len(), new.len());

    assert_eq!(
        session.apply_edit(2, &edit, &new),
        Err(SyntaxError::StaleVersion {
            current: 2,
            requested: 2,
        })
    );
    assert_eq!(
        session.apply_edit(1, &edit, &new),
        Err(SyntaxError::StaleVersion {
            current: 2,
            requested: 1,
        })
    );
    assert_eq!(session.version(), 2);
    assert_eq!(session.text_len(), new.len());
    assert!(
        session
            .highlight_contiguous(&new)
            .expect("highlight after edit")
            .spans()
            .iter()
            .any(|span| span.start_byte == offset && span.end_byte == offset + 2)
    );

    let invalid_edit = TextEdit {
        start_byte: 0,
        old_end_byte: new.len() + 1,
        new_end_byte: 0,
        start_position: LineColumn::new(0, 0),
        old_end_position: LineColumn::new(0, new.len() + 1),
        new_end_position: LineColumn::new(0, 0),
    };
    let error = session
        .apply_edit(3, &invalid_edit, &new)
        .expect_err("invalid edit");
    assert!(matches!(error, SyntaxError::InvalidEdit(_)));
    assert_eq!(session.version(), 2);
}

#[test]
fn session_apply_byte_edit_errors_and_success() {
    let fixture = LanguageFixture::rust();
    let old = "fn main() { let x = 1; }\n";
    let new = "fn main() { let x = 42; }\n";
    let offset = old.find('1').expect("digit");
    let mut session = SyntaxSession::from_descriptor(&fixture.descriptor, 4, old).expect("session");
    assert_eq!(
        session.apply_byte_edit(4, ByteEdit::replace(offset, 1, 2), old, new),
        Err(SyntaxError::StaleVersion {
            current: 4,
            requested: 4,
        })
    );
    assert_eq!(
        session.apply_byte_edit(5, ByteEdit::replace(offset, 1, 2), "wrong length", new),
        Err(SyntaxError::TextLengthMismatch {
            expected: old.len(),
            actual: "wrong length".len(),
        })
    );
    let bad = ByteEdit::new(1, 0, 1);
    assert!(matches!(
        session.apply_byte_edit(5, bad, old, new),
        Err(SyntaxError::InvalidEdit(_))
    ));
    assert_eq!(session.version(), 4);

    session
        .apply_byte_edit(5, ByteEdit::replace(offset, 1, 2), old, new)
        .expect("apply byte edit");
    assert_eq!(session.version(), 5);
    assert_eq!(session.text_len(), new.len());
    let snapshot = session
        .snapshot(new, SnapshotOptions::full())
        .expect("snapshot");
    assert_eq!(snapshot.version(), 5);
    assert!(!snapshot.has_errors());
}

#[test]
fn session_highlight_contiguous_and_snapshot_query_options() {
    let fixture = LanguageFixture::rust();
    let source = "fn first() -> i32 {\n    1\n}\n\nfn second() -> i32 {\n    2\n}\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 2, source).expect("session");
    let highlights = session.highlight_contiguous(source).expect("highlights");
    assert!(!highlights.is_empty());
    assert_eq!(
        session.highlight_contiguous("short"),
        Err(SyntaxError::TextLengthMismatch {
            expected: source.len(),
            actual: 5,
        })
    );

    let split = source.find("fn second").expect("second");
    let visible = session
        .visible_snapshot(source, 0..split)
        .expect("visible snapshot");
    assert!(visible.folds().is_empty());
    assert!(visible.outline().is_empty());
    assert!(
        visible
            .highlights()
            .spans()
            .iter()
            .all(|span| span.end_byte <= split)
    );

    let matched = session
        .snapshot_at(2, source, SnapshotOptions::full())
        .expect("matching version");
    assert_eq!(matched.version(), 2);
    assert_eq!(
        session
            .snapshot_at(1, source, SnapshotOptions::full())
            .expect_err("stale snapshot"),
        SyntaxError::StaleVersion {
            current: 2,
            requested: 1,
        }
    );

    let custom = session
        .snapshot(
            source,
            SnapshotOptions::visible(0..split)
                .with_folds(true)
                .with_outline(false)
                .with_highlight_range(Some(0..0)),
        )
        .expect("custom snapshot");
    assert!(custom.highlights().is_empty());
    assert!(!custom.folds().is_empty());
    assert!(custom.outline().is_empty());
}

#[test]
fn pure_session_injection_queries_are_unresolved() {
    let fixture = LanguageFixture::markdown();
    let source = "# Title\n\n```rust\nfn injected() -> i32 {\n    42\n}\n```\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    assert!(snapshot.highlights().spans().iter().all(|span| {
        snapshot
            .highlight_name(span.highlight)
            .is_none_or(|name| !name.starts_with("keyword"))
    }));
}
