use std::borrow::Cow;
use std::ffi::c_void;
use std::ops::Range;

use abi::{ManjaLanguageDescriptorV1, ManjaString};
use tree_sitter::Parser;

use crate::types::LineColumn;

use super::*;

#[allow(dead_code)]
struct TestDescriptor {
    id: String,
    highlights: String,
    injections: String,
    locals: String,
    tags: String,
    descriptor: ManjaLanguageDescriptorV1,
}

impl TestDescriptor {
    fn new(tags: &str) -> Self {
        let id = "rust".to_owned();
        let highlights = tree_sitter_rust::HIGHLIGHTS_QUERY.to_owned();
        let injections = String::new();
        let locals = String::new();
        let tags = tags.to_owned();
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString::from_text(&id);
        descriptor.display_name = ManjaString::from_text(&id);
        descriptor.highlights_query = ManjaString::from_text(&highlights);
        descriptor.injections_query = ManjaString::from_text(&injections);
        descriptor.locals_query = ManjaString::from_text(&locals);
        descriptor.tags_query = ManjaString::from_text(&tags);
        descriptor.get_grammar = Some(Self::grammar);
        Self {
            id,
            highlights,
            injections,
            locals,
            tags,
            descriptor,
        }
    }

    fn runtime(&self) -> LanguageRuntime {
        LanguageRuntime::from_descriptor(&self.descriptor).expect("runtime")
    }

    fn parse(runtime: &LanguageRuntime, source: &str) -> Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&runtime.language)
            .expect("set language");
        parser.parse(source, None).expect("tree")
    }

    unsafe extern "C" fn grammar() -> *const c_void {
        let grammar = tree_sitter_rust::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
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

struct EmptySnapshot;

impl TextSnapshot for EmptySnapshot {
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

#[test]
fn scan_lines_reports_offsets_indents_and_blank_flags() {
    let mut lines = Vec::new();
    IndentationFolds::scan_lines("", |line| lines.push(line));
    assert!(lines.is_empty());

    let source = "  a\n\tb \n \t \nlast";
    let mut scanned = Vec::new();
    IndentationFolds::scan_lines(source, |line| {
        scanned.push((line.start_byte, line.indent, line.blank, line.row));
    });
    assert_eq!(
        scanned,
        vec![
            (0, 2, false, 0),
            (4, 4, false, 1),
            (8, 5, true, 2),
            (12, 0, false, 3)
        ]
    );

    let mut crlf = Vec::new();
    IndentationFolds::scan_lines(" \r\na\r\nb", |line| {
        crlf.push((line.start_byte, line.indent, line.blank, line.row));
    });
    assert_eq!(
        crlf,
        vec![(0, 1, true, 0), (3, 0, false, 1), (6, 0, false, 2)]
    );

    let mut content_tab = Vec::new();
    IndentationFolds::scan_lines("a\tb\n", |line| {
        content_tab.push((line.start_byte, line.indent, line.blank, line.row));
    });
    assert_eq!(content_tab, vec![(0, 0, false, 0)]);
}

#[test]
fn compute_folds_nested_blank_tabs_and_eof() {
    assert!(IndentationFolds::compute("").is_empty());
    assert!(IndentationFolds::compute("single line").is_empty());

    let source = "root\n    child\n        grand\n    back\nroot2\n";
    let child = source.find("    child").expect("child");
    let back = source.find("    back").expect("back");
    let root2 = source.find("root2").expect("root2");
    let folds = IndentationFolds::compute(source);
    assert_eq!(
        folds,
        vec![
            FoldRegion {
                start_byte: 0,
                end_byte: root2,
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

    let tabbed = "a\n\tb\n\t\tc\n";
    let folds = IndentationFolds::compute(tabbed);
    assert!(
        folds
            .iter()
            .any(|fold| fold.start_row == 1 && fold.end_row == 2)
    );
    assert!(
        folds
            .iter()
            .any(|fold| fold.start_row == 0 && fold.end_row == 2)
    );

    let eof_source = "a\n    b";
    let folds = IndentationFolds::compute(eof_source);
    assert_eq!(
        folds,
        vec![FoldRegion {
            start_byte: 0,
            end_byte: eof_source.len(),
            start_row: 0,
            end_row: 1,
        }]
    );

    let blank = "a\n    b\n\n      c\n";
    let folds = IndentationFolds::compute(blank);
    assert!(folds.iter().any(|fold| fold.start_row == 0));
    assert!(folds.iter().all(|fold| fold.start_row != 2));

    let rope = floem_rope::Rope::from(source);
    assert_eq!(
        IndentationFolds::compute(&rope),
        IndentationFolds::compute(source)
    );
}

#[test]
fn outline_extractor_handles_queries_and_edges() {
    let no_tags = TestDescriptor::new("");
    let runtime = no_tags.runtime();
    let source = "fn helper() {}\n";
    let tree = TestDescriptor::parse(&runtime, source);
    assert!(OutlineExtractor::tags(&runtime, &tree, source).is_empty());

    let query = "\
        (function_item name: (identifier) @name) @definition.function\n\
        (struct_item name: (type_identifier) @name) @definition.class\n\
        (function_item) @definition.noname\n\
        (identifier) @name\n\
        (source_file) @name @definition.file\n\
        (function_item name: (identifier) @name) @definition.function\n";
    let tagged = TestDescriptor::new(query);
    let runtime = tagged.runtime();
    assert!(runtime.tags_query.is_some());
    let source = "  fn helper() {}\n";
    let tree = TestDescriptor::parse(&runtime, source);
    let outline = OutlineExtractor::tags(&runtime, &tree, source);
    assert!(outline.windows(2).all(|pair| pair[0] <= pair[1]));
    let helper_items: Vec<&OutlineItem> = outline
        .iter()
        .filter(|item| item.name == "helper" && item.kind == "function")
        .collect();
    assert_eq!(helper_items.len(), 1);
    let helper = helper_items[0];
    assert!(helper.start_byte < helper.end_byte);
    assert_eq!(helper.start_row, 0);
    let file = outline
        .iter()
        .find(|item| item.kind == "file")
        .expect("file item");
    assert_eq!(file.name, "fn helper() {}");
    assert_eq!(
        file.start_byte,
        source.find("fn helper").expect("helper start")
    );
    assert_eq!(file.end_byte, source.len());
    assert!(!outline.iter().any(|item| item.kind == "noname"));

    let empty_name_source = "   \n";
    let tree = TestDescriptor::parse(&runtime, empty_name_source);
    assert!(OutlineExtractor::tags(&runtime, &tree, empty_name_source).is_empty());

    let tree = TestDescriptor::parse(&runtime, source);
    let no_boundary = NoBoundary { text: source };
    assert!(OutlineExtractor::tags(&runtime, &tree, &no_boundary).is_empty());
    let empty = EmptySnapshot;
    assert!(OutlineExtractor::tags(&runtime, &tree, &empty).is_empty());
}
