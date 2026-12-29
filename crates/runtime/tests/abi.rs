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
fn abi_reader_string_and_strings_validation() {
    // SAFETY: pointer/len pairs reference live test data or are rejected before reads.
    unsafe {
        assert_eq!(
            AbiReader::string(ManjaString::empty(), "test").expect("empty string"),
            ""
        );
        assert_eq!(
            AbiReader::string(ManjaString::from_text("h\u{e9}llo"), "test").expect("utf8"),
            "h\u{e9}llo"
        );
        assert_eq!(
            AbiReader::string(
                ManjaString {
                    data: ptr::null(),
                    len: 1,
                },
                "test",
            ),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );
        assert_eq!(
            AbiReader::string(
                ManjaString {
                    data: b"x".as_ptr().cast(),
                    len: MAX_STRING_BYTES + 1,
                },
                "test",
            ),
            Err(ManjaStatus::LIMIT)
        );
        let invalid = [0xff_u8];
        assert_eq!(
            AbiReader::string(ManjaString::from_bytes(&invalid), "test"),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );

        assert!(
            AbiReader::strings(ptr::null(), 0, "test")
                .expect("zero count")
                .is_empty()
        );
        assert_eq!(
            AbiReader::strings(ptr::null(), 1, "test"),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );
        let dummy = [ManjaString::empty()];
        assert_eq!(
            AbiReader::strings(dummy.as_ptr(), MAX_ARRAY_ITEMS + 1, "test"),
            Err(ManjaStatus::LIMIT)
        );
        let values = [ManjaString::from_text("one"), ManjaString::from_text("two")];
        assert_eq!(
            AbiReader::strings(values.as_ptr(), values.len(), "test").expect("strings"),
            vec!["one", "two"]
        );
        let bad_values = [
            ManjaString::from_text("ok"),
            ManjaString::from_bytes(&invalid),
        ];
        assert_eq!(
            AbiReader::strings(bad_values.as_ptr(), bad_values.len(), "test"),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );
        let null_values = [ManjaString {
            data: ptr::null(),
            len: 2,
        }];
        assert_eq!(
            AbiReader::strings(null_values.as_ptr(), 1, "test"),
            Err(ManjaStatus::INVALID_ARGUMENT)
        );
    }
}

#[test]
fn language_descriptor_reader_copies_valid_descriptor() {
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
    let validated =
        unsafe { LanguageDescriptorReader::read(&descriptor) }.expect("valid descriptor");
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
    let validated =
        unsafe { LanguageDescriptorReader::read(&minimal) }.expect("minimal descriptor");
    assert!(validated.info.extensions.is_empty());
    assert!(validated.info.filenames.is_empty());
    assert!(validated.info.brackets.is_empty());
}

#[test]
fn language_descriptor_reader_rejects_invalid_descriptors() {
    // SAFETY: null pointer is validated.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(ptr::null()) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let mut bad_size = TestAbi::base_language();
    bad_size.struct_size -= 4;
    // SAFETY: malformed descriptor validated before reads.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&bad_size) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_major = TestAbi::base_language();
    bad_major.abi_major = 2;
    // SAFETY: malformed descriptor validated before reads.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&bad_major) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_minor = TestAbi::base_language();
    bad_minor.abi_minor = PluginAbi::MINOR + 1;
    // SAFETY: malformed descriptor validated before reads.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&bad_minor) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );

    let mut descriptor = TestAbi::base_language();
    descriptor.id = ManjaString::empty();
    // SAFETY: malformed descriptor validated.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut descriptor = TestAbi::base_language();
    descriptor.id = ManjaString::from_text("bad/id");
    // SAFETY: malformed descriptor validated.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let invalid = [0xff_u8];
    let mut descriptor = TestAbi::base_language();
    descriptor.id = ManjaString::from_bytes(&invalid);
    // SAFETY: malformed descriptor validated.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut descriptor = TestAbi::base_language();
    descriptor.display_name = ManjaString::empty();
    // SAFETY: malformed descriptor validated.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut descriptor = TestAbi::base_language();
    descriptor.line_comment = ManjaString {
        data: b"x".as_ptr().cast(),
        len: MAX_STRING_BYTES + 1,
    };
    // SAFETY: oversized string rejected before dereference.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::LIMIT)
    );
    let mut descriptor = TestAbi::base_language();
    descriptor.highlights_query = ManjaString::from_bytes(&invalid);
    // SAFETY: malformed string rejected.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let bad_extension = [ManjaString::from_text(".bad")];
    let mut descriptor = TestAbi::base_language();
    descriptor.extensions = bad_extension.as_ptr();
    descriptor.extension_count = 1;
    // SAFETY: extension array live for call.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let empty_extension = [ManjaString::empty()];
    descriptor.extensions = empty_extension.as_ptr();
    descriptor.extension_count = 1;
    // SAFETY: extension array live for call.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let slash_extension = [ManjaString::from_text("a/b")];
    descriptor.extensions = slash_extension.as_ptr();
    descriptor.extension_count = 1;
    // SAFETY: extension array live for call.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    descriptor.extensions = ptr::null();
    descriptor.extension_count = 1;
    // SAFETY: null array rejected.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let dummy_string = [ManjaString::empty()];
    descriptor.extensions = dummy_string.as_ptr();
    descriptor.extension_count = MAX_ARRAY_ITEMS + 1;
    // SAFETY: oversized count rejected before slice creation.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::LIMIT)
    );

    let mut descriptor = TestAbi::base_language();
    let empty_filename = [ManjaString::empty()];
    descriptor.filenames = empty_filename.as_ptr();
    descriptor.filename_count = 1;
    // SAFETY: filename array live for call.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    descriptor.filenames = ptr::null();
    descriptor.filename_count = 1;
    // SAFETY: null array rejected.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    descriptor.filenames = dummy_string.as_ptr();
    descriptor.filename_count = MAX_ARRAY_ITEMS + 1;
    // SAFETY: oversized count rejected before slice creation.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::LIMIT)
    );

    let mut descriptor = TestAbi::base_language();
    descriptor.brackets = ptr::null();
    descriptor.bracket_count = 1;
    // SAFETY: null bracket array rejected.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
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
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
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
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let empty_close = [ManjaBracketPairV1 {
        open: ManjaString::from_text("("),
        close: ManjaString::empty(),
    }];
    descriptor.brackets = empty_close.as_ptr();
    // SAFETY: bracket array live for call.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&descriptor) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let mut bad_grammar = TestAbi::base_language();
    bad_grammar.grammar_abi_version = 12;
    // SAFETY: unsupported grammar version rejected.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&bad_grammar) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut no_grammar = TestAbi::base_language();
    no_grammar.get_grammar = None;
    // SAFETY: missing grammar callback rejected.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&no_grammar) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut null_grammar = TestAbi::base_language();
    null_grammar.get_grammar = Some(TestAbi::null_grammar);
    // SAFETY: callback returns null pointer.
    assert_eq!(
        unsafe { LanguageDescriptorReader::read(&null_grammar) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
}

#[test]
fn syntax_service_reader_validates_layout_version_and_callbacks() {
    // SAFETY: null pointer validated.
    assert_eq!(
        unsafe { SyntaxServiceReader::read(ptr::null()) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut bad_size = TestAbi::syntax_service();
    bad_size.struct_size -= 4;
    // SAFETY: malformed vtable validated before use.
    assert_eq!(
        unsafe { SyntaxServiceReader::read(&bad_size) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_major = TestAbi::syntax_service();
    bad_major.abi_major = 2;
    // SAFETY: malformed vtable validated before use.
    assert_eq!(
        unsafe { SyntaxServiceReader::read(&bad_major) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_minor = TestAbi::syntax_service();
    bad_minor.abi_minor = PluginAbi::MINOR + 1;
    // SAFETY: malformed vtable validated before use.
    assert_eq!(
        unsafe { SyntaxServiceReader::read(&bad_minor) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );

    let mut missing_create = TestAbi::syntax_service();
    missing_create.create_session = None;
    // SAFETY: incomplete vtable rejected.
    assert_eq!(
        unsafe { SyntaxServiceReader::read(&missing_create) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut missing_apply = TestAbi::syntax_service();
    missing_apply.apply_edit = None;
    // SAFETY: incomplete vtable rejected.
    assert_eq!(
        unsafe { SyntaxServiceReader::read(&missing_apply) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut missing_highlight = TestAbi::syntax_service();
    missing_highlight.highlight = None;
    // SAFETY: incomplete vtable rejected.
    assert_eq!(
        unsafe { SyntaxServiceReader::read(&missing_highlight) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut missing_destroy = TestAbi::syntax_service();
    missing_destroy.destroy_session = None;
    // SAFETY: incomplete vtable rejected.
    assert_eq!(
        unsafe { SyntaxServiceReader::read(&missing_destroy) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let service = TestAbi::syntax_service();
    // SAFETY: valid vtable copied for the call.
    let copied = unsafe { SyntaxServiceReader::read(&service) }.expect("valid service");
    assert_eq!(copied.struct_size, service.struct_size);
    assert_eq!(copied.abi_major, PluginAbi::MAJOR);
    assert_eq!(copied.abi_minor, PluginAbi::MINOR);
    assert!(copied.create_session.is_some());
    assert!(copied.apply_edit.is_some());
    assert!(copied.highlight.is_some());
    assert!(copied.destroy_session.is_some());
}

#[test]
fn plugin_descriptor_validator_checks_fields_and_copies_pointer() {
    let descriptor = TestAbi::valid_descriptor();
    let (id, version) = PluginDescriptorValidator::check_value(&descriptor).expect("valid");
    assert_eq!(id, "demo");
    assert_eq!(version, "1.0.0");

    let mut bad_size = descriptor;
    bad_size.struct_size -= 4;
    match PluginDescriptorValidator::check_value(&bad_size) {
        Err(RuntimeError::AbiMismatch {
            subject,
            expected,
            found,
        }) => {
            assert!(subject.contains("struct_size"));
            assert_eq!(expected, size_of::<ManjaPluginDescriptorV1>().to_string());
            assert_eq!(found, bad_size.struct_size.to_string());
        }
        other => panic!("unexpected result: {other:?}"),
    }
    let mut bad_major = descriptor;
    bad_major.abi_major = PluginAbi::MAJOR + 1;
    assert!(matches!(
        PluginDescriptorValidator::check_value(&bad_major),
        Err(RuntimeError::AbiMismatch { ref subject, .. }) if subject.contains("abi_major")
    ));
    let mut bad_minor = descriptor;
    bad_minor.abi_minor = PluginAbi::MINOR + 1;
    assert!(matches!(
        PluginDescriptorValidator::check_value(&bad_minor),
        Err(RuntimeError::AbiMismatch { ref subject, .. }) if subject.contains("abi_minor")
    ));

    let mut bad_id_null = descriptor;
    bad_id_null.plugin_id = ManjaString {
        data: ptr::null(),
        len: 4,
    };
    assert!(matches!(
        PluginDescriptorValidator::check_value(&bad_id_null),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));
    let invalid = [0xff_u8];
    let mut bad_id_utf8 = descriptor;
    bad_id_utf8.plugin_id = ManjaString::from_bytes(&invalid);
    assert!(matches!(
        PluginDescriptorValidator::check_value(&bad_id_utf8),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));
    let mut bad_id_value = descriptor;
    bad_id_value.plugin_id = ManjaString::from_text("bad/id");
    assert!(matches!(
        PluginDescriptorValidator::check_value(&bad_id_value),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));

    let mut bad_version_null = descriptor;
    bad_version_null.version = ManjaString {
        data: ptr::null(),
        len: 4,
    };
    assert!(matches!(
        PluginDescriptorValidator::check_value(&bad_version_null),
        Err(RuntimeError::InvalidDescriptor { plugin: Some(plugin), field, .. })
            if plugin == "demo" && field == "version"
    ));
    let mut bad_version_utf8 = descriptor;
    bad_version_utf8.version = ManjaString::from_bytes(&invalid);
    assert!(matches!(
        PluginDescriptorValidator::check_value(&bad_version_utf8),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "version"
    ));
    let mut bad_version_value = descriptor;
    bad_version_value.version = ManjaString::from_text("1.0");
    assert!(matches!(
        PluginDescriptorValidator::check_value(&bad_version_value),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "version"
    ));
    let mut missing_activate = descriptor;
    missing_activate.activate = None;
    assert!(matches!(
        PluginDescriptorValidator::check_value(&missing_activate),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "activate"
    ));

    // SAFETY: null pointer validated.
    assert!(matches!(
        unsafe { PluginDescriptorValidator::read(ptr::null()) },
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "descriptor"
    ));
    let mut pointer_bad_size = descriptor;
    pointer_bad_size.struct_size -= 4;
    // SAFETY: size mismatch rejected before pointer layout read.
    assert!(matches!(
        unsafe { PluginDescriptorValidator::read(&pointer_bad_size) },
        Err(RuntimeError::AbiMismatch { .. })
    ));
    // SAFETY: valid descriptor pointer live for call.
    let copied =
        unsafe { PluginDescriptorValidator::read(&descriptor) }.expect("valid descriptor copy");
    assert_eq!(copied.id, "demo");
    assert_eq!(copied.version, "1.0.0");
    assert_eq!(copied.descriptor.plugin_id.as_bytes(), b"demo");
    assert_eq!(copied.descriptor.version.as_bytes(), b"1.0.0");
    // SAFETY: invalid pointer field rejected during copy.
    assert!(matches!(
        unsafe { PluginDescriptorValidator::read(&bad_version_value) },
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
        assert!(DescriptorVersions::valid_semver(valid), "{valid}");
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
        assert!(!DescriptorVersions::valid_semver(invalid), "{invalid}");
    }
    for valid in ["a", "a_b-c.d", "ABC123", "0"] {
        assert!(DescriptorVersions::valid_plugin_id(valid), "{valid}");
    }
    for invalid in ["", "a/b", "a b", "caf\u{e9}", "a=b"] {
        assert!(!DescriptorVersions::valid_plugin_id(invalid), "{invalid}");
    }
}
