use std::hint::black_box;
use std::time::Instant;

use floem_rope::Rope;
use syntax::{ByteEdit, SnapshotOptions, SyntaxService, SyntaxSession, TextSnapshot};
use wrapper::{ManjaLanguageDescriptorV1, ManjaString, PluginAbi};

struct RustFixture {
    descriptor: ManjaLanguageDescriptorV1,
    _id: String,
    _highlights: String,
    _injections: String,
    _tags: String,
}

impl RustFixture {
    fn new() -> Self {
        let id = "rust".to_owned();
        let highlights = tree_sitter_rust::HIGHLIGHTS_QUERY.to_owned();
        let injections = tree_sitter_rust::INJECTIONS_QUERY.to_owned();
        let tags = tree_sitter_rust::TAGS_QUERY.to_owned();
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString::from_text(&id);
        descriptor.highlights_query = ManjaString::from_text(&highlights);
        descriptor.injections_query = ManjaString::from_text(&injections);
        descriptor.tags_query = ManjaString::from_text(&tags);
        descriptor.grammar_abi_version = PluginAbi::GRAMMAR_ABI_VERSION;
        descriptor.get_grammar = Some(Self::grammar);
        Self {
            descriptor,
            _id: id,
            _highlights: highlights,
            _injections: injections,
            _tags: tags,
        }
    }

    unsafe extern "C" fn grammar() -> *const std::ffi::c_void {
        let grammar = tree_sitter_rust::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<std::ffi::c_void>()
    }

    fn source(repeats: usize) -> String {
        let mut source = String::new();
        for index in 0..repeats {
            source.push_str(&format!(
                "/// Computes value {index}.\npub fn compute_{index}(input: i64) -> i64 {{\n    let doubled = input * 2;\n    if doubled > {index} {{\n        doubled + 1\n    }} else {{\n        doubled - 1\n    }}\n}}\n\n"
            ));
        }
        source
    }
}

struct Measure;

impl Measure {
    fn run(label: &str, iterations: usize, mut operation: impl FnMut()) {
        operation();
        let start = Instant::now();
        for _ in 0..iterations {
            operation();
        }
        let elapsed = start.elapsed();
        let per_iteration = elapsed.as_secs_f64() * 1000.0 / iterations as f64;
        println!("{label}: {per_iteration:.3} ms/iteration ({iterations} iterations)");
    }
}

fn main() {
    let fixture = RustFixture::new();
    let source = RustFixture::source(120);
    let rope = Rope::from(source.as_str());
    let len = rope.len();
    let mid = len / 2;
    let mid = (mid..len)
        .find(|offset| rope.is_char_boundary(*offset))
        .unwrap_or(len);
    let insert_text = "\n// benchmark insertion\n";
    let inserted_len = insert_text.len();

    println!("document: {len} bytes, {} lines", rope.lines(..).count());
    let service = SyntaxService::new();
    let descriptor = &fixture.descriptor;

    Measure::run("parse/init (rope)", 20, || {
        let session = service.open(descriptor, 1, &rope).expect("open");
        black_box(session.tree().root_node().child_count());
    });

    Measure::run("parse/reparse incremental edit (rope)", 200, || {
        let mut session = SyntaxSession::from_descriptor(descriptor, 1, &rope).expect("open");
        let mut current = rope.clone();
        for (next_version, round) in (2u64..).zip(0..4) {
            let old = current.clone();
            if round % 2 == 0 {
                current.edit(mid..mid, insert_text);
                session
                    .apply_byte_edit(
                        next_version,
                        ByteEdit::insert(mid, inserted_len),
                        &old,
                        &current,
                    )
                    .expect("insert edit");
            } else {
                current.edit(mid..mid + inserted_len, "");
                session
                    .apply_byte_edit(
                        next_version,
                        ByteEdit::delete(mid, inserted_len),
                        &old,
                        &current,
                    )
                    .expect("delete edit");
            }
        }
        black_box(session.tree().root_node().child_count());
    });

    let session = SyntaxSession::from_descriptor(descriptor, 1, &rope).expect("open");
    Measure::run("highlight full snapshot (rope)", 50, || {
        let snapshot = session
            .snapshot(&rope, SnapshotOptions::full())
            .expect("snapshot");
        black_box(snapshot.highlights().spans().len());
    });

    let visible = mid.saturating_sub(512)..(mid + 512).min(len);
    let visible = (visible.start..visible.end)
        .find(|offset| rope.is_char_boundary(*offset))
        .map(|start| start..(visible.end.min(len)))
        .unwrap_or(0..len);
    Measure::run("highlight visible 1KiB snapshot (rope)", 200, || {
        let snapshot = session
            .snapshot(&rope, SnapshotOptions::visible(visible.clone()))
            .expect("snapshot");
        black_box(snapshot.highlights().spans().len());
    });

    Measure::run("highlight contiguous query walker", 20, || {
        let highlights = session.highlight_contiguous(&source).expect("highlights");
        black_box(highlights.spans().len());
    });
}
