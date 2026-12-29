use tree_sitter::{Parser, Point, TextProvider};

use super::*;

#[allow(dead_code)]
struct Truncated<'a> {
    text: &'a str,
}

impl TextSnapshot for Truncated<'_> {
    fn len(&self) -> usize {
        0
    }

    fn slice_to_cow(&self, _range: Range<usize>) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    fn is_char_boundary(&self, _offset: usize) -> bool {
        true
    }

    fn point_at(&self, _byte_offset: usize) -> LineColumn {
        LineColumn::new(0, 0)
    }
}

struct NoBoundary<'a> {
    text: &'a str,
}

impl TextSnapshot for NoBoundary<'_> {
    fn len(&self) -> usize {
        self.text.len()
    }

    fn slice_to_cow(&self, range: Range<usize>) -> Cow<'_, str> {
        Cow::Borrowed(&self.text[range])
    }

    fn is_char_boundary(&self, _offset: usize) -> bool {
        false
    }

    fn point_at(&self, byte_offset: usize) -> LineColumn {
        LineColumn::new(0, byte_offset)
    }
}

#[test]
fn line_column_to_point_matches_tree_sitter() {
    let point = LineColumn::new(4, 9).to_point();
    assert_eq!(point, Point::new(4, 9));
    assert_eq!(LineColumn::default().to_point(), Point::new(0, 0));
}

#[test]
fn validate_range_checks_order_bounds_and_boundaries() {
    let text = "aé";
    for range in [0..0, 0..1, 0..3, 1..1, 1..3, 3..3] {
        assert_eq!(TextSnapshotExt::validate_range(text, &range), Ok(()));
    }
    for range in [Range { start: 2, end: 1 }, 0..4, 4..4, 2..3, 2..2, 0..2] {
        let error = TextSnapshotExt::validate_range(text, &range).expect_err("invalid range");
        assert_eq!(
            error,
            SyntaxError::InvalidRange {
                start: range.start,
                end: range.end,
                len: 3,
            }
        );
    }
    let rope = floem_rope::Rope::from(text);
    assert_eq!(TextSnapshotExt::validate_range(&rope, &(0..3)), Ok(()));
    assert!(matches!(
        TextSnapshotExt::validate_range(&rope, &(0..2)),
        Err(SyntaxError::InvalidRange { .. })
    ));
}

#[test]
fn node_bytes_and_node_text_trimmed_validate_ranges() {
    let source = "  fn main() {}  ";
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("rust language");
    let tree = parser.parse(source, None).expect("tree");
    let root = tree.root_node();
    assert_eq!(
        TextSnapshotExt::node_bytes(source, root),
        source.as_bytes()[2..].to_vec()
    );
    assert_eq!(
        TextSnapshotExt::node_text_trimmed(source, root),
        "fn main() {}"
    );
    let function = root.named_child(0).expect("function item");
    let name = function.child_by_field_name("name").expect("function name");
    assert_eq!(TextSnapshotExt::node_bytes(source, name), b"main".to_vec());
    assert_eq!(TextSnapshotExt::node_text_trimmed(source, name), "main");

    let string = source.to_owned();
    assert_eq!(TextSnapshotExt::node_bytes(&string, name), b"main".to_vec());
    assert_eq!(TextSnapshotExt::node_text_trimmed(&string, name), "main");

    let truncated = Truncated { text: source };
    assert!(TextSnapshotExt::node_bytes(&truncated, root).is_empty());
    assert!(TextSnapshotExt::node_text_trimmed(&truncated, root).is_empty());

    let no_boundary = NoBoundary { text: source };
    assert!(TextSnapshotExt::node_bytes(&no_boundary, root).is_empty());
    assert!(TextSnapshotExt::node_text_trimmed(&no_boundary, root).is_empty());

    let out_of_bounds = NoBoundary { text: "short" };
    assert!(TextSnapshotExt::node_bytes(&out_of_bounds, root).is_empty());
}

#[test]
fn node_text_provider_yields_matching_node_bytes() {
    let source = "fn answer() -> i32 { 42 }";
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("rust language");
    let tree = parser.parse(source, None).expect("tree");
    let root = tree.root_node();
    let mut provider = NodeTextProvider::new(source);
    let provided = provider.text(root).next().expect("one chunk from provider");
    assert_eq!(provided, source.as_bytes());

    let no_boundary = NoBoundary { text: source };
    let mut provider = NodeTextProvider::new(&no_boundary);
    let provided = provider
        .text(root)
        .next()
        .expect("one chunk from invalid provider");
    assert!(provided.is_empty());
}
