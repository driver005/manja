use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use ::abi::{ManjaBracketPairV1, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaSyntaxSession};

use super::*;
use crate::consts::{MAX_ARRAY_ITEMS, MAX_STRING_BYTES};

static GRAMMAR_MARKER: u8 = 15;

struct TestAbi;

impl TestAbi {
    unsafe extern "C" fn get_grammar() -> *const c_void {
        ptr::from_ref(&GRAMMAR_MARKER).cast::<c_void>()
    }

    unsafe extern "C" fn null_grammar() -> *const c_void {
        ptr::null()
    }

    unsafe extern "C" fn activate(_host: *const ::abi::ManjaHostApiV1) -> i32 {
        0
    }

    unsafe extern "C" fn create_session(
        _instance: *mut c_void,
        _host: *const ::abi::ManjaHostApiV1,
        _language_id: ManjaString,
        _document: u64,
        _version: u64,
        _out_session: *mut ManjaSyntaxSession,
    ) -> i32 {
        0
    }

    unsafe extern "C" fn apply_edit(
        _instance: *mut c_void,
        _session: ManjaSyntaxSession,
        _document: u64,
        _delta: *const ManjaEditDeltaV1,
    ) -> i32 {
        0
    }

    unsafe extern "C" fn highlight(
        _instance: *mut c_void,
        _session: ManjaSyntaxSession,
        _document: u64,
        _version: u64,
        _range: ::abi::ManjaByteRange,
        _sink: *const ManjaHighlightSinkV1,
    ) -> i32 {
        0
    }

    unsafe extern "C" fn destroy_session(_instance: *mut c_void, _session: ManjaSyntaxSession) {}

    fn base_language() -> ManjaLanguageDescriptorV1 {
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString::from_text("lang");
        descriptor.display_name = ManjaString::from_text("Lang");
        descriptor.line_comment = ManjaString::from_text("//");
        descriptor.block_comment_start = ManjaString::from_text("/*");
        descriptor.block_comment_end = ManjaString::from_text("*/");
        descriptor.highlights_query = ManjaString::from_text("(id) @var");
        descriptor.injections_query = ManjaString::from_text("(inj)");
        descriptor.locals_query = ManjaString::from_text("(loc)");
        descriptor.tags_query = ManjaString::from_text("(tag)");
        descriptor.grammar_abi_version = 15;
        descriptor.get_grammar = Some(Self::get_grammar);
        descriptor
    }

    fn valid_descriptor() -> ManjaPluginDescriptorV1 {
        let mut descriptor = ManjaPluginDescriptorV1::empty();
        descriptor.plugin_id = ManjaString::from_text("demo");
        descriptor.version = ManjaString::from_text("1.0.0");
        descriptor.activate = Some(Self::activate);
        descriptor
    }

    fn syntax_service() -> ManjaSyntaxServiceV1 {
        ManjaSyntaxServiceV1 {
            struct_size: size_of::<ManjaSyntaxServiceV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            instance: ptr::null_mut(),
            create_session: Some(Self::create_session),
            apply_edit: Some(Self::apply_edit),
            highlight: Some(Self::highlight),
            destroy_session: Some(Self::destroy_session),
        }
    }
}

#[test]
fn loader_string_and_strings_validation() {
    // SAFETY: pointer/len pairs reference live test data or are rejected before reads.
    unsafe {
        assert_eq!(
            PluginLoader::string(ManjaString::empty()).expect("empty string"),
            ""
        );
        assert_eq!(
            PluginLoader::string(ManjaString::from_text("h\u{e9}llo")).expect("utf8"),
            "h\u{e9}llo"
        );
        assert_eq!(
            PluginLoader::string(ManjaString {
                data: ptr::null(),
                len: 1,
            }),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );
        assert_eq!(
            PluginLoader::string(ManjaString {
                data: b"x".as_ptr().cast(),
                len: MAX_STRING_BYTES + 1,
            }),
            Err(ManjaStatus::LIMIT)
        );
        let invalid = [0xff_u8];
        assert_eq!(
            PluginLoader::string(ManjaString::from_bytes(&invalid)),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );

        assert!(
            PluginLoader::strings(ptr::null(), 0)
                .expect("zero count")
                .is_empty()
        );
        assert_eq!(
            PluginLoader::strings(ptr::null(), 1),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );
        let dummy = [ManjaString::empty()];
        assert_eq!(
            PluginLoader::strings(dummy.as_ptr(), MAX_ARRAY_ITEMS + 1),
            Err(ManjaStatus::LIMIT)
        );
        let values = [ManjaString::from_text("one"), ManjaString::from_text("two")];
        assert_eq!(
            PluginLoader::strings(values.as_ptr(), values.len()).expect("strings"),
            vec!["one", "two"]
        );
        let bad_values = [
            ManjaString::from_text("ok"),
            ManjaString::from_bytes(&invalid),
        ];
        assert_eq!(
            PluginLoader::strings(bad_values.as_ptr(), bad_values.len()),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );
        let null_values = [ManjaString {
            data: ptr::null(),
            len: 2,
        }];
        assert_eq!(
            PluginLoader::strings(null_values.as_ptr(), 1),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );
    }
}

#[test]
fn loader_copies_valid_language_descriptor() {
    let extensions = [ManjaString::from_text("rs"), ManjaString::from_text("rust")];
    let filenames = [ManjaString::from_text("RustFile")];
    let brackets = [ManjaBracketPairV1 {
        open: ManjaString::from_text("{"),
        close: ManjaString::from_text("}"),
    }];
    let mut descriptor = TestAbi::base_language();
    descriptor.extensions = extensions.as_ptr();
    descriptor.extension_count = extensions.len();
    descriptor.filenames = filenames.as_ptr();
    descriptor.filename_count = filenames.len();
    descriptor.brackets = brackets.as_ptr();
    descriptor.bracket_count = brackets.len();
    // SAFETY: descriptor and borrowed arrays remain live for the call.
    let validated = unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }
        .expect("valid descriptor");
    assert_eq!(validated.info.id, "lang");
    assert_eq!(validated.info.display_name, "Lang");
    assert_eq!(validated.info.extensions, vec!["rs", "rust"]);
    assert_eq!(validated.info.filenames, vec!["RustFile"]);
    assert_eq!(validated.info.line_comment, "//");
    assert_eq!(validated.info.block_comment_start, "/*");
    assert_eq!(validated.info.block_comment_end, "*/");
    assert_eq!(validated.info.brackets.len(), 1);
    assert_eq!(validated.info.brackets[0].open, "{");
    assert_eq!(validated.info.brackets[0].close, "}");
    assert_eq!(validated.info.highlights_query, "(id) @var");
    assert_eq!(validated.info.injections_query, "(inj)");
    assert_eq!(validated.info.locals_query, "(loc)");
    assert_eq!(validated.info.tags_query, "(tag)");
    assert_eq!(validated.info.grammar_abi_version, 15);
    let get_grammar = validated.get_grammar.expect("grammar callback");
    // SAFETY: test callback has no preconditions.
    assert_eq!(
        unsafe { get_grammar() },
        ptr::from_ref(&GRAMMAR_MARKER).cast::<c_void>()
    );

    let minimal = TestAbi::base_language();
    // SAFETY: descriptor has no borrowed arrays.
    let validated = unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&minimal) }
        .expect("minimal descriptor");
    assert!(validated.info.extensions.is_empty());
    assert!(validated.info.filenames.is_empty());
    assert!(validated.info.brackets.is_empty());
}

#[test]
fn loader_rejects_invalid_language_descriptors() {
    // SAFETY: null pointer is validated.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(ptr::null()) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let mut bad_size = TestAbi::base_language();
    bad_size.struct_size -= 4;
    // SAFETY: malformed descriptor validated before reads.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&bad_size) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_major = TestAbi::base_language();
    bad_major.abi_major = 2;
    // SAFETY: malformed descriptor validated before reads.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&bad_major) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_minor = TestAbi::base_language();
    bad_minor.abi_minor = PluginAbi::MINOR + 1;
    // SAFETY: malformed descriptor validated before reads.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&bad_minor) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );

    let mut descriptor = TestAbi::base_language();
    descriptor.id = ManjaString::empty();
    // SAFETY: malformed descriptor validated.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut descriptor = TestAbi::base_language();
    descriptor.id = ManjaString::from_text("bad/id");
    // SAFETY: malformed descriptor validated.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let invalid = [0xff_u8];
    let mut descriptor = TestAbi::base_language();
    descriptor.id = ManjaString::from_bytes(&invalid);
    // SAFETY: malformed descriptor validated.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut descriptor = TestAbi::base_language();
    descriptor.display_name = ManjaString::empty();
    // SAFETY: malformed descriptor validated.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut descriptor = TestAbi::base_language();
    descriptor.line_comment = ManjaString {
        data: b"x".as_ptr().cast(),
        len: MAX_STRING_BYTES + 1,
    };
    // SAFETY: oversized string rejected before dereference.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::LIMIT)
    );
    let mut descriptor = TestAbi::base_language();
    descriptor.highlights_query = ManjaString::from_bytes(&invalid);
    // SAFETY: malformed string rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let bad_extension = [ManjaString::from_text(".bad")];
    let mut descriptor = TestAbi::base_language();
    descriptor.extensions = bad_extension.as_ptr();
    descriptor.extension_count = 1;
    // SAFETY: extension array live for call.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let empty_extension = [ManjaString::empty()];
    descriptor.extensions = empty_extension.as_ptr();
    descriptor.extension_count = 1;
    // SAFETY: extension array live for call.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let slash_extension = [ManjaString::from_text("a/b")];
    descriptor.extensions = slash_extension.as_ptr();
    descriptor.extension_count = 1;
    // SAFETY: extension array live for call.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    descriptor.extensions = ptr::null();
    descriptor.extension_count = 1;
    // SAFETY: null array rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let dummy_string = [ManjaString::empty()];
    descriptor.extensions = dummy_string.as_ptr();
    descriptor.extension_count = MAX_ARRAY_ITEMS + 1;
    // SAFETY: oversized count rejected before slice creation.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::LIMIT)
    );

    let mut descriptor = TestAbi::base_language();
    let empty_filename = [ManjaString::empty()];
    descriptor.filenames = empty_filename.as_ptr();
    descriptor.filename_count = 1;
    // SAFETY: filename array live for call.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    descriptor.filenames = ptr::null();
    descriptor.filename_count = 1;
    // SAFETY: null array rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    descriptor.filenames = dummy_string.as_ptr();
    descriptor.filename_count = MAX_ARRAY_ITEMS + 1;
    // SAFETY: oversized count rejected before slice creation.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::LIMIT)
    );

    let mut descriptor = TestAbi::base_language();
    descriptor.brackets = ptr::null();
    descriptor.bracket_count = 1;
    // SAFETY: null bracket array rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let dummy_bracket = [ManjaBracketPairV1 {
        open: ManjaString::empty(),
        close: ManjaString::empty(),
    }];
    descriptor.brackets = dummy_bracket.as_ptr();
    descriptor.bracket_count = MAX_ARRAY_ITEMS + 1;
    // SAFETY: oversized count rejected before slice creation.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::LIMIT)
    );
    let empty_open = [ManjaBracketPairV1 {
        open: ManjaString::empty(),
        close: ManjaString::from_text(")"),
    }];
    descriptor.brackets = empty_open.as_ptr();
    descriptor.bracket_count = 1;
    // SAFETY: bracket array live for call.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let empty_close = [ManjaBracketPairV1 {
        open: ManjaString::from_text("("),
        close: ManjaString::empty(),
    }];
    descriptor.brackets = empty_close.as_ptr();
    // SAFETY: bracket array live for call.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let mut bad_grammar = TestAbi::base_language();
    bad_grammar.grammar_abi_version = 12;
    // SAFETY: unsupported grammar version rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&bad_grammar) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut no_grammar = TestAbi::base_language();
    no_grammar.get_grammar = None;
    // SAFETY: missing grammar callback rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&no_grammar) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut null_grammar = TestAbi::base_language();
    null_grammar.get_grammar = Some(TestAbi::null_grammar);
    // SAFETY: callback returns null pointer.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(&null_grammar) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
}

#[test]
fn loader_validates_syntax_service_layout_version_and_callbacks() {
    // SAFETY: null pointer validated.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(ptr::null()) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut bad_size = TestAbi::syntax_service();
    bad_size.struct_size -= 4;
    // SAFETY: malformed vtable validated before use.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(&bad_size) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_major = TestAbi::syntax_service();
    bad_major.abi_major = 2;
    // SAFETY: malformed vtable validated before use.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(&bad_major) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_minor = TestAbi::syntax_service();
    bad_minor.abi_minor = PluginAbi::MINOR + 1;
    // SAFETY: malformed vtable validated before use.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(&bad_minor) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );

    let mut missing_create = TestAbi::syntax_service();
    missing_create.create_session = None;
    // SAFETY: incomplete vtable rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(&missing_create) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut missing_apply = TestAbi::syntax_service();
    missing_apply.apply_edit = None;
    // SAFETY: incomplete vtable rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(&missing_apply) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut missing_highlight = TestAbi::syntax_service();
    missing_highlight.highlight = None;
    // SAFETY: incomplete vtable rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(&missing_highlight) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut missing_destroy = TestAbi::syntax_service();
    missing_destroy.destroy_session = None;
    // SAFETY: incomplete vtable rejected.
    assert_eq!(
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(&missing_destroy) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let service = TestAbi::syntax_service();
    // SAFETY: valid vtable copied for the call.
    let copied =
        unsafe { PluginLoader::read::<ManjaSyntaxServiceV1>(&service) }.expect("valid service");
    assert_eq!(copied.struct_size, service.struct_size);
    assert_eq!(copied.abi_major, PluginAbi::MAJOR);
    assert_eq!(copied.abi_minor, PluginAbi::MINOR);
    assert!(copied.create_session.is_some());
    assert!(copied.apply_edit.is_some());
    assert!(copied.highlight.is_some());
    assert!(copied.destroy_session.is_some());
}

#[test]
fn plugin_descriptor_loader_validates_fields_and_copies() {
    let descriptor = TestAbi::valid_descriptor();
    // SAFETY: descriptor is live for the call.
    let copied =
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&descriptor) }.expect("valid");
    assert_eq!(copied.id, "demo");
    assert_eq!(copied.version, "1.0.0");

    let mut bad_size = descriptor;
    bad_size.struct_size -= 4;
    match unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_size) } {
        Err(RuntimeError::AbiMismatch {
            subject,
            expected,
            found,
        }) => {
            assert!(subject.contains("struct_size"));
            assert_eq!(expected, size_of::<ManjaPluginDescriptorV1>().to_string());
            assert_eq!(found, bad_size.struct_size.to_string());
        }
        other => panic!(
            "unexpected result: {}",
            matches!(other, Err(RuntimeError::AbiMismatch { .. }))
        ),
    }
    let mut bad_major = descriptor;
    bad_major.abi_major = PluginAbi::MAJOR + 1;
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_major) },
        Err(RuntimeError::AbiMismatch { ref subject, .. }) if subject.contains("abi_major")
    ));
    let mut bad_minor = descriptor;
    bad_minor.abi_minor = PluginAbi::MINOR + 1;
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_minor) },
        Err(RuntimeError::AbiMismatch { ref subject, .. }) if subject.contains("abi_minor")
    ));

    let mut bad_id_null = descriptor;
    bad_id_null.plugin_id = ManjaString {
        data: ptr::null(),
        len: 4,
    };
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_id_null) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));
    let invalid = [0xff_u8];
    let mut bad_id_utf8 = descriptor;
    bad_id_utf8.plugin_id = ManjaString::from_bytes(&invalid);
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_id_utf8) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));
    let mut bad_id_value = descriptor;
    bad_id_value.plugin_id = ManjaString::from_text("bad/id");
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_id_value) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));

    let mut bad_version_null = descriptor;
    bad_version_null.version = ManjaString {
        data: ptr::null(),
        len: 4,
    };
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_version_null) },
        Err(RuntimeError::InvalidDescriptor { plugin: Some(plugin), field, .. })
            if plugin == "demo" && field == "version"
    ));
    let mut bad_version_utf8 = descriptor;
    bad_version_utf8.version = ManjaString::from_bytes(&invalid);
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_version_utf8) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "version"
    ));
    let mut bad_version_value = descriptor;
    bad_version_value.version = ManjaString::from_text("1.0");
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_version_value) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "version"
    ));
    let mut missing_activate = descriptor;
    missing_activate.activate = None;
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&missing_activate) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "activate"
    ));

    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(ptr::null()) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "descriptor"
    ));
    let mut pointer_bad_size = descriptor;
    pointer_bad_size.struct_size -= 4;
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&pointer_bad_size) },
        Err(RuntimeError::AbiMismatch { .. })
    ));
    let copied = unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&descriptor) }
        .expect("valid descriptor copy");
    assert_eq!(copied.id, "demo");
    assert_eq!(copied.version, "1.0.0");
    assert_eq!(copied.descriptor.plugin_id.as_bytes(), b"demo");
    assert_eq!(copied.descriptor.version.as_bytes(), b"1.0.0");
    assert!(matches!(
        unsafe { PluginLoader::read::<ManjaPluginDescriptorV1>(&bad_version_value) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "version"
    ));
}

#[test]
fn descriptor_version_and_plugin_id_helpers() {
    for valid in [
        "1.0.0",
        "0.0.0",
        "1.2.3-alpha.1",
        "1.2.3+build.5",
        "1.2.3-rc.1+meta-1",
        "999999.0.0",
    ] {
        assert!(PluginLoader::valid_semver(valid), "{valid}");
    }
    for invalid in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "1..0",
        "1.a.0",
        "1.2.3-",
        "1.2.3-a_b",
        "-1.0.0",
        " 1.0.0",
    ] {
        assert!(!PluginLoader::valid_semver(invalid), "{invalid}");
    }
    for valid in ["a", "a_b-c.d", "ABC123", "0"] {
        assert!(PluginLoader::valid_plugin_id(valid), "{valid}");
    }
    for invalid in ["", "a/b", "a b", "caf\u{e9}", "a=b"] {
        assert!(!PluginLoader::valid_plugin_id(invalid), "{invalid}");
    }
}

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct TestLibraryWorkspace {
    dir: PathBuf,
}

impl TestLibraryWorkspace {
    fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stem = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = stem.join("../../target/runtime-tests").join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            name
        ));
        fs::create_dir_all(&dir).expect("create library test workspace");
        Self { dir }
    }

    fn compile_c(&self, source: &str, output: &str, extra: &[&str]) -> PathBuf {
        let source_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(source);
        let output_path = self.dir.join(output);
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent).expect("create output directory");
        }
        let include_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("include");
        let compiler = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
        let mut command = Command::new(compiler);
        command
            .arg("-shared")
            .arg("-fPIC")
            .arg("-O2")
            .arg("-std=c11")
            .arg("-I")
            .arg(include_path);
        command.args(extra);
        command.arg(source_path).arg("-o").arg(&output_path);
        let result = command.output().expect("run C compiler");
        assert!(
            result.status.success(),
            "C compilation failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        output_path
    }
}

impl Drop for TestLibraryWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn plugin_loader_loads_valid_descriptor_and_owns_handle() {
    let workspace = TestLibraryWorkspace::new("library_ok");
    let path = workspace.compile_c(
        "record.c",
        "librecord.so",
        &["-DRECORD_N=1", "-DPLUGIN_ID=\"lib_plugin\""],
    );
    let library = PluginLoader::new(&path).expect("load library");
    assert_eq!(library.descriptor().id, "lib_plugin");
    assert_eq!(library.descriptor().version, "1.0.0");
    assert_eq!(
        library.descriptor().descriptor.plugin_id.as_bytes(),
        b"lib_plugin"
    );
    assert!(library.descriptor().descriptor.activate.is_some());
    assert!(library.descriptor().descriptor.deactivate.is_some());

    let second = PluginLoader::new(&path).expect("load second handle");
    assert_eq!(second.descriptor().id, library.descriptor().id);
    drop(library);
    assert_eq!(second.descriptor().id, "lib_plugin");
    drop(second);
}

#[test]
fn plugin_loader_reports_failing_loads() {
    let workspace = TestLibraryWorkspace::new("library_failures");
    let missing = workspace.dir.join("missing.so");
    match PluginLoader::new(&missing)
        .err()
        .expect("missing library must fail")
    {
        RuntimeError::LibraryLoad { path, message } => {
            assert_eq!(path, missing);
            assert!(!message.is_empty());
        }
        other => panic!("unexpected error: {other:?}"),
    }

    let directory = workspace.dir.join("directory.so");
    fs::create_dir_all(&directory).expect("create directory");
    assert!(matches!(
        PluginLoader::new(&directory),
        Err(RuntimeError::LibraryLoad { .. })
    ));

    let missing_symbol = workspace.compile_c("missing.c", "libmissing.so", &[]);
    match PluginLoader::new(&missing_symbol)
        .err()
        .expect("missing symbol must fail")
    {
        RuntimeError::MissingSymbol { path, symbol } => {
            assert_eq!(path, missing_symbol);
            assert_eq!(symbol, "manja_plugin_descriptor_v1");
        }
        other => panic!("unexpected error: {other:?}"),
    }

    let bad_size = workspace.compile_c("badabi.c", "libbad_size.so", &["-DBAD_STRUCT_SIZE"]);
    assert!(matches!(
        PluginLoader::new(&bad_size),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("struct_size")
    ));

    let bad_id = workspace.compile_c("badabi.c", "libbad_id.so", &["-DBAD_ID_EMPTY"]);
    assert!(matches!(
        PluginLoader::new(&bad_id),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));

    let bad_major = workspace.compile_c("badabi.c", "libbad_major.so", &["-DBAD_MAJOR"]);
    assert!(matches!(
        PluginLoader::new(&bad_major),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("abi_major")
    ));

    let bad_minor = workspace.compile_c("badabi.c", "libbad_minor.so", &["-DBAD_MINOR"]);
    assert!(matches!(
        PluginLoader::new(&bad_minor),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("abi_minor")
    ));

    let bad_version = workspace.compile_c("badabi.c", "libbad_version.so", &["-DBAD_VERSION"]);
    assert!(matches!(
        PluginLoader::new(&bad_version),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "version"
    ));

    let bad_activate =
        workspace.compile_c("badabi.c", "libbad_activate.so", &["-DBAD_NO_ACTIVATE"]);
    assert!(matches!(
        PluginLoader::new(&bad_activate),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "activate"
    ));
}
