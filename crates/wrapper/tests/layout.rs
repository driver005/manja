#[allow(dead_code)]
#[path = "support/audit.rs"]
mod audit;

use std::fs;

use audit::Audit;

#[test]
fn source_layout_avoids_tests_nested_types_and_single_file_dirs() {
    let root = Audit::workspace_root();
    for crate_name in ["wrapper", "abi"] {
        let crate_root = root.join("crates").join(crate_name);
        let src = crate_root.join("src");
        let tests = crate_root.join("tests");
        let expected_types = src.join("types.rs");

        for path in Audit::rust_files(&src) {
            let contents = fs::read_to_string(&path).expect("read source file");
            assert!(
                path.file_name().and_then(|name| name.to_str()) != Some("tests.rs"),
                "{} must not be a production tests.rs file",
                path.display()
            );
            assert!(
                !path.components().any(|part| part.as_os_str() == "tests"),
                "{} lives in a tests directory under src",
                path.display()
            );
            assert!(
                !contents.contains("#[test]"),
                "{} defines test functions inside src",
                path.display()
            );
            if crate_name == "wrapper"
                && path.file_name().and_then(|name| name.to_str()) != Some("types.rs")
                && path.file_name().and_then(|name| name.to_str()) != Some("error.rs")
            {
                let parsed = syn::parse_file(&contents).expect("parse wrapper source file");
                let type_count = parsed
                    .items
                    .iter()
                    .filter(|item| {
                        matches!(
                            item,
                            syn::Item::Struct(_)
                                | syn::Item::Enum(_)
                                | syn::Item::Union(_)
                                | syn::Item::Trait(_)
                        )
                    })
                    .count();
                assert!(
                    type_count <= 1,
                    "{} defines {type_count} types outside root types.rs/error.rs",
                    path.display()
                );
            }
        }

        let mut all_rust = Audit::rust_files(&src);
        all_rust.extend(Audit::rust_files(&tests));
        assert!(
            !all_rust.is_empty(),
            "crate {crate_name} must have Rust files"
        );
        for path in &all_rust {
            let stem = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("utf8 file stem");
            assert!(
                stem == stem.to_ascii_lowercase()
                    && !stem.contains('_')
                    && stem.chars().all(|ch| ch.is_ascii_alphanumeric()),
                "{} must use a one-word lowercase filename",
                path.display()
            );
            if path.file_name().and_then(|name| name.to_str()) == Some("types.rs") {
                assert_eq!(
                    path,
                    &expected_types,
                    "{} must be the only types.rs and live at the crate root",
                    path.display()
                );
            }
        }

        let mut directories = Audit::directories(&src);
        directories.extend(Audit::directories(&tests));
        for directory in directories {
            let entries = fs::read_dir(&directory).expect("read directory").count();
            assert!(
                entries != 1,
                "{} contains only one entry and must be folded into its parent",
                directory.display()
            );
        }
    }
}

#[test]
fn wrapper_sources_avoid_direct_line_formatting_and_use_prettyplease() {
    let root = Audit::workspace_root();
    let crate_root = root.join("crates/wrapper");
    let src_root = crate_root.join("src");
    let banned = concat!("write", "ln", "!");

    let mut files = Audit::rust_files(&src_root);
    files.extend(Audit::rust_files(&crate_root.join("tests")));
    assert!(!files.is_empty(), "wrapper source files must exist");
    for path in &files {
        let contents = fs::read_to_string(path).expect("read wrapper file");
        assert!(
            !contents.contains(banned),
            "{} must not emit lines with formatting macros",
            path.display()
        );
        if path.starts_with(&src_root) {
            assert!(
                !contents.contains("#[test]"),
                "{} defines test functions inside wrapper/src",
                path.display()
            );
        }
    }

    for name in [
        "emit/rust.rs",
        "emit/convert.rs",
        "emit/glue.rs",
        "emit/service.rs",
        "emit/contract.rs",
    ] {
        let contents = fs::read_to_string(src_root.join(name)).expect("read Rust emitter");
        assert!(
            contents.contains("quote!"),
            "{name} must build tokens with quote!"
        );
        assert!(
            contents.contains("format_ident!"),
            "{name} must derive identifiers with format_ident!"
        );
        assert!(
            contents.contains("RustSupport"),
            "{name} must render through the shared prettyplease pipeline"
        );
        assert!(
            !contents.contains("push_str("),
            "{name} must not build Rust source with direct string appends"
        );
    }
    let support =
        fs::read_to_string(src_root.join("support.rs")).expect("read Rust support module");
    assert!(support.contains("prettyplease::unparse"));
    assert!(support.contains("syn::parse2"));
    assert!(support.contains("quote_spanned!"));

    let emitter =
        fs::read_to_string(src_root.join("emit/contract.rs")).expect("read contract emitter");
    assert!(emitter.contains("use abi::*;"));
    assert!(!emitter.contains("use crate::*;"));
    assert!(emitter.contains("abi::export_plugin_descriptor!"));
}
