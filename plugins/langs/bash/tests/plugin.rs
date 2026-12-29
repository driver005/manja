use std::mem::size_of;
use std::ptr;

use abi::{
    ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1, ManjaStatus, ManjaString,
    PluginAbi,
};

use crate::LanguagePlugin;
use crate::consts::{
    BLOCK_COMMENT, DISPLAY_NAME, EXTENSIONS, FILENAMES, LANGUAGE_ID, LINE_COMMENT, PLUGIN_ID,
    PLUGIN_VERSION, QUERIES,
};
use crate::support::{MockHost, TestView};

#[test]
fn descriptor_metadata_matches_language_values() {
    let plugin = LanguagePlugin::descriptor();
    assert_eq!(plugin.plugin_id.to_str(), Some("language.bash"));
    assert_eq!(plugin.version.to_str(), Some(env!("CARGO_PKG_VERSION")));
    assert!(plugin.activate.is_some());
    assert!(plugin.deactivate.is_some());
    let expected_activate: unsafe extern "C" fn(*const ManjaHostApiV1) -> i32 =
        LanguagePlugin::activate;
    let expected_deactivate: unsafe extern "C" fn() -> i32 = LanguagePlugin::deactivate;
    assert!(std::ptr::fn_addr_eq(
        plugin.activate.expect("activate callback"),
        expected_activate
    ));
    assert!(std::ptr::fn_addr_eq(
        plugin.deactivate.expect("deactivate callback"),
        expected_deactivate
    ));

    assert_eq!(PLUGIN_ID, "language.bash");
    assert_eq!(PLUGIN_VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(LANGUAGE_ID, "bash");
    assert_eq!(DISPLAY_NAME, "Bash");
    assert_eq!(LINE_COMMENT, Some("#"));
    assert_eq!(BLOCK_COMMENT, None);

    let language = LanguagePlugin::language();
    assert_eq!(language.id.to_str(), Some("bash"));
    assert_eq!(language.display_name.to_str(), Some("Bash"));
    assert_eq!(
        TestView::extensions(language),
        vec![
            "sh".to_owned(),
            "bash".to_owned(),
            "zsh".to_owned(),
            "ksh".to_owned()
        ]
    );
    assert_eq!(
        TestView::filenames(language),
        vec![
            ".bashrc".to_owned(),
            ".bash_profile".to_owned(),
            ".bash_logout".to_owned(),
            ".profile".to_owned(),
            ".zshrc".to_owned(),
            ".zshenv".to_owned()
        ]
    );
    assert_eq!(
        TestView::extensions(language),
        TestView::strings(EXTENSIONS.as_ptr(), EXTENSIONS.len())
    );
    assert_eq!(
        TestView::filenames(language),
        TestView::strings(FILENAMES.as_ptr(), FILENAMES.len())
    );
    assert_eq!(language.line_comment.to_str(), Some("#"));
    assert_eq!(language.block_comment_start.to_str(), Some(""));
    assert_eq!(language.block_comment_end.to_str(), Some(""));
    assert_eq!(
        TestView::brackets(language),
        vec![
            ("(".to_owned(), ")".to_owned()),
            ("[".to_owned(), "]".to_owned()),
            ("{".to_owned(), "}".to_owned())
        ]
    );
    TestView::assert_query_field(QUERIES.highlights, language.highlights_query);
    TestView::assert_query_field(QUERIES.injections, language.injections_query);
    TestView::assert_query_field(QUERIES.locals, language.locals_query);
    TestView::assert_query_field(QUERIES.tags, language.tags_query);
    assert!(
        !language
            .highlights_query
            .to_str()
            .expect("highlights UTF-8")
            .trim()
            .is_empty()
    );
    assert_eq!(language.grammar_abi_version, PluginAbi::GRAMMAR_ABI_VERSION);
}

#[test]
fn descriptor_abi_layout_and_version_match() {
    assert_eq!(PluginAbi::MAJOR, 1);
    assert_eq!(PluginAbi::MINOR, 1);
    assert_eq!(PluginAbi::GRAMMAR_ABI_VERSION, 15);
    assert!(PluginAbi::HEADER.contains("MANJA_GRAMMAR_ABI_VERSION 15u"));
    assert_eq!(size_of::<ManjaString>(), 2 * size_of::<usize>());
    if size_of::<usize>() == 8 {
        assert_eq!(size_of::<ManjaLanguageDescriptorV1>(), 224);
        assert_eq!(size_of::<ManjaPluginDescriptorV1>(), 64);
    }

    let plugin = LanguagePlugin::descriptor();
    assert_eq!(
        plugin.struct_size as usize,
        size_of::<ManjaPluginDescriptorV1>()
    );
    assert_eq!(plugin.abi_major, PluginAbi::MAJOR);
    assert_eq!(plugin.abi_minor, PluginAbi::MINOR);

    let language = LanguagePlugin::language();
    assert_eq!(
        language.struct_size as usize,
        size_of::<ManjaLanguageDescriptorV1>()
    );
    assert_eq!(language.abi_major, PluginAbi::MAJOR);
    assert_eq!(language.abi_minor, PluginAbi::MINOR);
    assert_eq!(language.grammar_abi_version, 15);
}

#[test]
fn static_pointers_are_stable_and_descriptor_symbol_is_exported() {
    let descriptor = LanguagePlugin::descriptor();
    let language = LanguagePlugin::language();
    assert!(ptr::eq(descriptor, LanguagePlugin::descriptor()));
    assert!(ptr::eq(language, LanguagePlugin::language()));
    // SAFETY: exported ABI entry takes no arguments and returns a static pointer.
    let exported = unsafe { crate::manja_plugin_descriptor_v1() };
    assert!(ptr::eq(exported, descriptor));
}

#[test]
fn deactivate_reports_ok_without_releasing_state() {
    let deactivate = LanguagePlugin::descriptor()
        .deactivate
        .expect("deactivate callback");
    // SAFETY: deactivate takes no arguments and owns no state to release.
    assert_eq!(unsafe { deactivate() }, ManjaStatus::OK);
    // SAFETY: repeated deactivation is also safe.
    assert_eq!(unsafe { deactivate() }, ManjaStatus::OK);
    // SAFETY: the associated callback is the same stateless function.
    assert_eq!(unsafe { LanguagePlugin::deactivate() }, ManjaStatus::OK);
}

#[test]
fn activation_validates_host_and_registers_language() {
    let activate = LanguagePlugin::descriptor()
        .activate
        .expect("activate callback");
    let language = LanguagePlugin::language();
    // SAFETY: null host pointer is explicitly accepted by the callback contract.
    assert_eq!(
        unsafe { activate(ptr::null()) },
        ManjaStatus::INVALID_ARGUMENT
    );

    let mut mock = MockHost::new();
    let mut host = mock.api();
    host.abi_major = PluginAbi::MAJOR + 1;
    // SAFETY: `host` is a valid readable host API table for this call.
    assert_eq!(unsafe { activate(&host) }, ManjaStatus::ABI_MISMATCH);
    host.abi_major = 0;
    // SAFETY: `host` is a valid readable host API table for this call.
    assert_eq!(unsafe { activate(&host) }, ManjaStatus::ABI_MISMATCH);
    host.abi_major = PluginAbi::MAJOR;
    host.struct_size = 0;
    // SAFETY: `host` is a valid readable host API table for this call.
    assert_eq!(unsafe { activate(&host) }, ManjaStatus::ABI_MISMATCH);
    host.struct_size = size_of::<ManjaHostApiV1>() as u32 - 1;
    // SAFETY: `host` is a valid readable host API table for this call.
    assert_eq!(unsafe { activate(&host) }, ManjaStatus::ABI_MISMATCH);
    assert_eq!(mock.register_calls, 0);

    let mut no_register = mock.api();
    no_register.register_language_service = None;
    // SAFETY: `no_register` has the full V1 layout and a null callback.
    assert_eq!(unsafe { activate(&no_register) }, ManjaStatus::UNSUPPORTED);
    assert_eq!(mock.register_calls, 0);

    let valid = mock.api();
    // SAFETY: `valid` points at the live `mock` handler for this call.
    assert_eq!(unsafe { activate(&valid) }, ManjaStatus::OK);
    assert_eq!(mock.register_calls, 1);
    let first = mock.registered.expect("language service vtable");
    assert_eq!(
        first.struct_size as usize,
        size_of::<abi::ManjaLanguageServiceV1>()
    );
    assert_eq!(first.abi_major, PluginAbi::MAJOR);
    assert_eq!(first.abi_minor, PluginAbi::MINOR);
    assert!(!first.instance.is_null());
    let first_descriptor = first.descriptor.expect("descriptor callback");
    let mut returned: *const ManjaLanguageDescriptorV1 = ptr::null();
    // SAFETY: callback writes the static language descriptor to `returned`.
    assert_eq!(
        unsafe { first_descriptor(first.instance, &mut returned) },
        ManjaStatus::OK
    );
    assert!(ptr::eq(returned, language));
    // SAFETY: null output pointer must be rejected without writing.
    assert_eq!(
        unsafe { first_descriptor(first.instance, ptr::null_mut()) },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null instance must be rejected by generated glue.
    assert_eq!(
        unsafe { first_descriptor(ptr::null_mut(), &mut returned) },
        ManjaStatus::INVALID_ARGUMENT
    );

    // SAFETY: `valid` still points at the live `mock` handler for this call.
    assert_eq!(unsafe { activate(&valid) }, ManjaStatus::OK);
    assert_eq!(mock.register_calls, 2);
    let second = mock.registered.expect("language service vtable");
    assert_eq!(second.struct_size, first.struct_size);
    assert_eq!(second.abi_major, first.abi_major);
    assert_eq!(second.abi_minor, first.abi_minor);
    assert_eq!(second.instance, first.instance);
    let second_descriptor = second.descriptor.expect("descriptor callback");
    assert!(std::ptr::fn_addr_eq(second_descriptor, first_descriptor));

    mock.register_status = ManjaStatus::ALREADY_EXISTS;
    let failing = mock.api();
    // SAFETY: `failing` points at the live `mock` handler for this call.
    assert_eq!(unsafe { activate(&failing) }, ManjaStatus::ALREADY_EXISTS);
    assert_eq!(mock.register_calls, 3);
    mock.register_status = ManjaStatus::INTERNAL;
    let failing_internal = mock.api();
    // SAFETY: `failing_internal` points at the live `mock` handler for this call.
    assert_eq!(
        unsafe { activate(&failing_internal) },
        ManjaStatus::INTERNAL
    );
    assert_eq!(mock.register_calls, 4);
    let last = mock.registered.expect("language service vtable");
    let last_descriptor = last.descriptor.expect("descriptor callback");
    let mut last_returned: *const ManjaLanguageDescriptorV1 = ptr::null();
    // SAFETY: callback writes the static language descriptor to `last_returned`.
    assert_eq!(
        unsafe { last_descriptor(last.instance, &mut last_returned) },
        ManjaStatus::OK
    );
    assert!(ptr::eq(last_returned, language));
}
