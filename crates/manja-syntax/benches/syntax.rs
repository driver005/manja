use std::hint::black_box;
use std::time::Instant;

use floem_rope::Rope;
use manja_syntax::{ByteEdit, SnapshotOptions, SyntaxService, TextSnapshot};

fn rust_source(repeats: usize) -> String {
    let mut source = String::new();
    for index in 0..repeats {
        source.push_str(&format!(
            "/// Computes value {index}.\npub fn compute_{index}(input: i64) -> i64 {{\n    let doubled = input * 2;\n    if doubled > {index} {{\n        doubled + 1\n    }} else {{\n        doubled - 1\n    }}\n}}\n\n"
        ));
    }
    source
}

fn measure(label: &str, iterations: usize, mut run: impl FnMut()) {
    run();
    let start = Instant::now();
    for _ in 0..iterations {
        run();
    }
    let elapsed = start.elapsed();
    let per_iteration = elapsed.as_secs_f64() * 1000.0 / iterations as f64;
    println!("{label}: {per_iteration:.3} ms/iteration ({iterations} iterations)");
}

fn main() {
    let source = rust_source(120);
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

    measure("parse/init (rope)", 20, || {
        let session = service.open("rust", 1, &rope).expect("open");
        black_box(session.tree().root_node().child_count());
    });

    measure("parse/reparse incremental edit (rope)", 200, || {
        let mut session = service.open("rust", 1, &rope).expect("open");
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

    let session = service.open("rust", 1, &rope).expect("open");
    measure("highlight full snapshot (rope)", 50, || {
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
    measure("highlight visible 1KiB snapshot (rope)", 200, || {
        let snapshot = session
            .snapshot(&rope, SnapshotOptions::visible(visible.clone()))
            .expect("snapshot");
        black_box(snapshot.highlights().spans().len());
    });

    measure("highlight contiguous tree-sitter-highlight", 20, || {
        let highlights = session.highlight_contiguous(&source).expect("highlights");
        black_box(highlights.spans().len());
    });
}
