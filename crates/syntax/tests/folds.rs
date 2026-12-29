use syntax::{FoldRegion, OutlineItem, SyntaxSession};

mod fixture;
use fixture::LanguageFixture;

#[test]
fn empty_and_single_line_documents_have_no_folds() {
    let fixture = LanguageFixture::rust();
    for source in ["", "fn main() {}\n", "fn main() {}"] {
        let session =
            SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
        let snapshot = session.full_snapshot(source).expect("snapshot");
        assert!(snapshot.folds().is_empty(), "source {source:?}");
    }
}

#[test]
fn nested_indentation_folds_cover_rows_and_bytes() {
    let fixture = LanguageFixture::rust();
    let source = "root\n    child\n        grand\n    back\nroot2\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    let folds = snapshot.folds();
    let row0 = 0usize;
    let row1 = source.find("    child").expect("child");
    let row3 = source.find("    back").expect("back");
    let row4 = source.find("root2").expect("root2");
    assert_eq!(
        folds,
        &[
            FoldRegion {
                start_byte: row0,
                end_byte: row4,
                start_row: 0,
                end_row: 3,
            },
            FoldRegion {
                start_byte: row1,
                end_byte: row3,
                start_row: 1,
                end_row: 2,
            },
        ]
    );
}

#[test]
fn tabs_blank_lines_crlf_and_eof_closing_folds() {
    let fixture = LanguageFixture::rust();
    let source = "a\r\n\tb\r\n\r\n\t\tc\r\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    let folds = snapshot.folds();
    assert_eq!(
        folds,
        &[
            FoldRegion {
                start_byte: 0,
                end_byte: source.len(),
                start_row: 0,
                end_row: 3,
            },
            FoldRegion {
                start_byte: 3,
                end_byte: source.len(),
                start_row: 1,
                end_row: 3,
            },
        ]
    );
    assert_eq!(
        folds.iter().map(|fold| fold.start_row).collect::<Vec<_>>(),
        vec![0, 1]
    );
}

#[test]
fn dedent_closes_nested_fold_regions() {
    let fixture = LanguageFixture::rust();
    let source = "a\n    b\n        c\n    d\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    let folds = snapshot.folds();
    let child = source.find("    b").expect("b");
    let back = source.find("    d").expect("d");
    assert_eq!(
        folds,
        &[
            FoldRegion {
                start_byte: 0,
                end_byte: source.len(),
                start_row: 0,
                end_row: 3,
            },
            FoldRegion {
                start_byte: child,
                end_byte: back,
                start_row: 1,
                end_row: 2,
            },
        ]
    );
}

#[test]
fn large_unicode_document_scans_across_chunks() {
    let fixture = LanguageFixture::rust();
    let mut source = String::new();
    source.push_str("root\n");
    source.push_str(&" ".repeat(4094));
    source.push('é');
    source.push_str(" content\n");
    source.push_str("  tail\n");
    assert!(source.len() > 4096);
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, &source).expect("session");
    let snapshot = session.full_snapshot(&source).expect("snapshot");
    let folds = snapshot.folds();
    assert!(!folds.is_empty());
    let root = folds
        .iter()
        .find(|fold| fold.start_row == 0 && fold.start_byte == 0)
        .expect("root fold");
    assert_eq!(root.end_byte, source.len());
    assert_eq!(root.end_row, 2);
}

#[test]
fn full_outline_extracts_sorted_rust_symbols() {
    let fixture = LanguageFixture::rust();
    let source = "fn helper(x: i32) -> i32 {\n    x\n}\n\nstruct Thing {\n    value: i32,\n}\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    let outline = snapshot.outline();
    assert!(!outline.is_empty());
    assert!(outline.windows(2).all(|pair| pair[0] <= pair[1]));
    let helper = outline
        .iter()
        .find(|item| item.name == "helper")
        .expect("helper");
    assert_eq!(helper.kind, "function");
    assert!(helper.start_byte < helper.end_byte);
    assert_eq!(helper.start_row, 0);
    assert!(helper.end_row >= 2);
    let thing = outline
        .iter()
        .find(|item| item.name == "Thing")
        .expect("Thing");
    assert_eq!(thing.kind, "class");
    let mut deduped = outline.to_vec();
    deduped.dedup();
    assert_eq!(deduped, outline);
}

#[test]
fn custom_tags_query_handles_missing_captures_trimming_and_duplicates() {
    let query = "\
        (function_item name: (identifier) @name) @definition.function\n\
        (struct_item name: (type_identifier) @name) @definition.class\n\
        (function_item) @definition.noname\n\
        (identifier) @name\n\
        (source_file) @name @definition.file\n\
        (function_item name: (identifier) @name) @definition.function\n";
    let fixture = LanguageFixture::rust().with_query_text(query, "", "", query);
    let source = "  fn helper() {}\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    let outline = snapshot.outline();
    assert!(
        outline
            .iter()
            .any(|item| item.name == "helper" && item.kind == "function")
    );
    let file = outline
        .iter()
        .find(|item| item.kind == "file")
        .expect("file outline item");
    assert_eq!(file.name, source.trim());
    assert_eq!(
        file.start_byte,
        source.find("fn helper").expect("helper start")
    );
    assert_eq!(file.end_byte, source.len());
    assert!(!outline.iter().any(|item| item.kind == "noname"));
    let mut counted: Vec<&OutlineItem> = outline
        .iter()
        .filter(|item| item.name == "helper" && item.kind == "function")
        .collect();
    let before = counted.len();
    counted.dedup();
    assert_eq!(before, 1);
}

#[test]
fn empty_tag_names_and_invalid_tags_query_are_ignored() {
    let query = "(source_file) @name @definition.file\n";
    let fixture = LanguageFixture::rust().with_query_text(query, "", "", query);
    let source = "   \n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    assert!(snapshot.outline().is_empty());

    let invalid = LanguageFixture::rust().with_query_text(
        tree_sitter_rust::HIGHLIGHTS_QUERY,
        "",
        "",
        "(not_a_real_node) @name @definition.bad",
    );
    let session = SyntaxSession::from_descriptor(&invalid.descriptor, 1, "fn helper() {}\n")
        .expect("session");
    let snapshot = session.full_snapshot("fn helper() {}\n").expect("snapshot");
    assert!(snapshot.outline().is_empty());
}

#[test]
fn outline_and_fold_types_expose_ordering() {
    let left = FoldRegion {
        start_byte: 0,
        end_byte: 10,
        start_row: 0,
        end_row: 2,
    };
    let right = FoldRegion {
        start_byte: 1,
        end_byte: 5,
        start_row: 1,
        end_row: 1,
    };
    assert!(left < right);
    let mut folds = vec![right, left];
    folds.sort();
    assert_eq!(folds, vec![left, right]);

    let a = OutlineItem {
        name: "a".into(),
        kind: "function".into(),
        start_byte: 0,
        end_byte: 1,
        start_row: 0,
        end_row: 0,
    };
    let b = OutlineItem {
        name: "b".into(),
        ..a.clone()
    };
    assert!(a < b);
    assert_eq!(a.clone(), a);
    assert!(format!("{a:?}").contains("OutlineItem"));
}
