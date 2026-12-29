use tree_sitter::Point;

use super::*;

struct Ranges;

impl Ranges {
    fn range(
        start_byte: usize,
        end_byte: usize,
        start_row: usize,
        end_row: usize,
    ) -> tree_sitter::Range {
        tree_sitter::Range {
            start_byte,
            end_byte,
            start_point: Point::new(start_row, 0),
            end_point: Point::new(end_row, 0),
        }
    }
}

#[test]
fn highlight_capture_filter_accepts_semantic_names_only() {
    assert!(!HighlightBuilder::is_highlight_capture(""));
    assert!(!HighlightBuilder::is_highlight_capture("_hidden"));
    assert!(!HighlightBuilder::is_highlight_capture("none"));
    assert!(!HighlightBuilder::is_highlight_capture(
        "injection.language"
    ));
    assert!(!HighlightBuilder::is_highlight_capture("injection.content"));
    assert!(!HighlightBuilder::is_highlight_capture("local.definition"));
    assert!(HighlightBuilder::is_highlight_capture("keyword"));
    assert!(HighlightBuilder::is_highlight_capture("markup.heading"));
    assert!(HighlightBuilder::is_highlight_capture("variable.member"));
    assert!(HighlightBuilder::is_highlight_capture("injection"));
    assert!(HighlightBuilder::is_highlight_capture("local"));
    assert!(HighlightBuilder::is_highlight_capture("none.extra"));
}

#[test]
fn highlight_builder_interns_pushes_and_finishes_sorted_dedup() {
    let mut builder = HighlightBuilder::new();
    assert_eq!(builder.intern("keyword"), HighlightId(0));
    assert_eq!(builder.intern("string"), HighlightId(1));
    assert_eq!(builder.intern("keyword"), HighlightId(0));
    assert_eq!(
        builder.names,
        vec!["keyword".to_owned(), "string".to_owned()]
    );

    builder.push("keyword", 0, 3);
    builder.push("keyword", 3, 3);
    builder.push("keyword", 4, 2);
    assert_eq!(builder.names.len(), 2);
    assert_eq!(builder.spans.len(), 1);

    builder.push("string", 1, 4);
    builder.push("keyword", 0, 3);
    builder.push("keyword", 0, 5);
    let set = builder.finish();
    assert_eq!(set.names(), &["keyword".to_owned(), "string".to_owned()]);
    assert_eq!(
        set.spans(),
        &[
            HighlightSpan {
                start_byte: 0,
                end_byte: 5,
                highlight: HighlightId(0),
            },
            HighlightSpan {
                start_byte: 0,
                end_byte: 3,
                highlight: HighlightId(0),
            },
            HighlightSpan {
                start_byte: 1,
                end_byte: 4,
                highlight: HighlightId(1),
            },
        ]
    );
}

#[test]
fn normalize_ranges_filters_sorts_merges_and_drops_overlaps() {
    assert!(HighlightBuilder::normalize_ranges(Vec::new()).is_empty());
    assert!(
        HighlightBuilder::normalize_ranges(vec![
            Ranges::range(1, 1, 0, 0),
            Ranges::range(3, 2, 0, 0),
        ])
        .is_empty()
    );

    let normalized = HighlightBuilder::normalize_ranges(vec![
        Ranges::range(5, 10, 5, 5),
        Ranges::range(1, 2, 1, 1),
        Ranges::range(1, 3, 1, 1),
        Ranges::range(3, 4, 3, 3),
        Ranges::range(2, 3, 1, 1),
        Ranges::range(10, 12, 5, 5),
    ]);
    assert_eq!(normalized.len(), 3);
    assert_eq!((normalized[0].start_byte, normalized[0].end_byte), (1, 3));
    assert_eq!((normalized[1].start_byte, normalized[1].end_byte), (3, 4));
    assert_eq!((normalized[2].start_byte, normalized[2].end_byte), (5, 12));
    assert_eq!(normalized[2].start_point, Point::new(5, 0));
    assert_eq!(normalized[2].end_point, Point::new(5, 0));

    let unmerged = HighlightBuilder::normalize_ranges(vec![
        Ranges::range(1, 2, 0, 1),
        Ranges::range(2, 3, 2, 3),
    ]);
    assert_eq!(unmerged.len(), 2);
}

#[test]
fn collect_content_ranges_respects_children_and_include_flag() {
    let source = "  fn a() {}\n\nfn b() {}";
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("rust language");
    let tree = parser.parse(source, None).expect("tree");
    let root = tree.root_node();

    let mut out = Vec::new();
    HighlightBuilder::collect_content_ranges(root, false, &mut out);
    let first_function = root.named_child(0).expect("first function");
    let second_function = root.named_child(1).expect("second function");
    assert_eq!(out.len(), 1);
    assert!(out.iter().all(|range| range.start_byte < range.end_byte));
    assert_eq!(out[0].start_byte, first_function.end_byte());
    assert_eq!(out[0].end_byte, second_function.start_byte());

    let mut whole = Vec::new();
    HighlightBuilder::collect_content_ranges(root, true, &mut whole);
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0].start_byte, root.start_byte());
    assert_eq!(whole[0].end_byte, root.end_byte());

    let name = first_function
        .child_by_field_name("name")
        .expect("function name");
    let mut leaf = Vec::new();
    HighlightBuilder::collect_content_ranges(name, false, &mut leaf);
    assert_eq!(leaf.len(), 1);
    assert_eq!(leaf[0].start_byte, name.start_byte());
    assert_eq!(leaf[0].end_byte, name.end_byte());

    let mut leaf_with_children = Vec::new();
    HighlightBuilder::collect_content_ranges(name, true, &mut leaf_with_children);
    assert_eq!(leaf_with_children, leaf);
}
