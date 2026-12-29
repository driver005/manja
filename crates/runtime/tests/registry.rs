use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::ptr;

use ::abi::{
    BracketPairInfo, ManjaBracketPairV1, ManjaLanguageDescriptorV1, ManjaStatus, ManjaString,
    PluginAbi,
};

use super::*;

static GRAMMAR_MARKER: u8 = 15;

struct TestGrammar;

impl TestGrammar {
    unsafe extern "C" fn get_grammar() -> *const c_void {
        ptr::from_ref(&GRAMMAR_MARKER).cast::<c_void>()
    }
}

fn language_descriptor(
    id: &str,
    extensions: &[&str],
    filenames: &[&str],
    with_grammar: bool,
) -> ::abi::LanguageDescriptor {
    ::abi::LanguageDescriptor {
        id: id.to_owned(),
        display_name: format!("{id} display"),
        extensions: extensions.iter().map(|value| (*value).to_owned()).collect(),
        filenames: filenames.iter().map(|value| (*value).to_owned()).collect(),
        line_comment: "//".to_owned(),
        block_comment_start: "/*".to_owned(),
        block_comment_end: "*/".to_owned(),
        brackets: vec![BracketPairInfo {
            open: "(".to_owned(),
            close: ")".to_owned(),
        }],
        highlights_query: "(id) @var".to_owned(),
        injections_query: String::new(),
        locals_query: String::new(),
        tags_query: String::new(),
        grammar_abi_version: 15,
        get_grammar: with_grammar.then_some(TestGrammar::get_grammar),
    }
}

fn slot(id: &str, extensions: &[&str], filenames: &[&str]) -> Box<LanguageSlot> {
    LanguageSlot::new(language_descriptor(id, extensions, filenames, true))
}

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn language_registry_register_order_infos_and_duplicates() {
    let mut registry = LanguageRegistry::new();
    assert!(registry.entries_in_order().next().is_none());
    assert!(registry.infos().is_empty());
    registry
        .register(slot("one", &["rs"], &["OneFile"]), "owner_a")
        .expect("register one");
    registry
        .register(slot("two", &["py"], &[]), "owner_b")
        .expect("register two");
    assert_eq!(
        registry.register(slot("one", &["x"], &[]), "owner_c"),
        Err(ManjaStatus::ALREADY_EXISTS)
    );
    assert_eq!(
        registry
            .entries_in_order()
            .map(|entry| entry.info.id.as_str())
            .collect::<Vec<_>>(),
        vec!["one", "two"]
    );
    assert_eq!(registry.get("one").expect("get one").info.id, "one");
    assert!(registry.get("missing").is_none());
    let infos = registry.infos();
    assert_eq!(infos.len(), 2);
    assert_eq!(infos[0].id, "one");
    assert_eq!(infos[1].id, "two");
    assert_eq!(registry.slots.len(), 2);
    assert_eq!(registry.active.get("one"), Some(&0));
    assert_eq!(registry.active.get("two"), Some(&1));
    assert_eq!(registry.order, vec![0, 1]);
    assert_eq!(registry.by_plugin.get("owner_a"), Some(&vec![0]));
    assert_eq!(registry.by_plugin.get("owner_b"), Some(&vec![1]));
}

#[test]
fn language_registry_finds_extensions_and_paths() {
    let mut registry = LanguageRegistry::new();
    registry
        .register(slot("one", &["rs", "rust"], &["OneFile"]), "owner_a")
        .expect("register one");
    registry
        .register(slot("two", &["py"], &["file.py"]), "owner_b")
        .expect("register two");

    assert_eq!(registry.find_by_extension("rs").expect("rs").info.id, "one");
    assert_eq!(
        registry.find_by_extension("RS").expect("case").info.id,
        "one"
    );
    assert_eq!(
        registry.find_by_extension(".rust").expect("dot").info.id,
        "one"
    );
    assert_eq!(registry.find_by_extension("py").expect("py").info.id, "two");
    assert!(registry.find_by_extension("").is_none());
    assert!(registry.find_by_extension(".").is_none());
    assert!(registry.find_by_extension("missing").is_none());

    assert_eq!(
        registry
            .find_by_path(Path::new("/tmp/OneFile"))
            .expect("name")
            .info
            .id,
        "one"
    );
    assert_eq!(
        registry
            .find_by_path(Path::new("/tmp/main.rs"))
            .expect("ext")
            .info
            .id,
        "one"
    );
    assert_eq!(
        registry
            .find_by_path(Path::new("file.py"))
            .expect("exact filename")
            .info
            .id,
        "two"
    );
    assert!(
        registry
            .find_by_path(Path::new("/tmp/unknown.xyz"))
            .is_none()
    );
    assert!(
        registry
            .find_by_path(Path::new("/tmp/OneFile.unknown"))
            .is_none()
    );
    assert!(registry.find_by_path(Path::new("noextension")).is_none());
    assert!(registry.find_by_path(Path::new("/")).is_none());
    assert!(registry.find_by_path(Path::new("")).is_none());
}

#[test]
fn language_registry_retires_owners_and_all_without_dropping_slots() {
    let mut registry = LanguageRegistry::new();
    registry
        .register(slot("a1", &["a1"], &[]), "a")
        .expect("a1");
    registry
        .register(slot("b1", &["b1"], &[]), "b")
        .expect("b1");
    registry
        .register(slot("a2", &["a2"], &[]), "a")
        .expect("a2");
    registry.retire_owner("unknown");
    assert_eq!(
        registry
            .entries_in_order()
            .map(|entry| entry.info.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a1", "b1", "a2"]
    );
    assert_eq!(registry.slots.len(), 3);

    registry.retire_owner("a");
    assert_eq!(
        registry
            .entries_in_order()
            .map(|entry| entry.info.id.as_str())
            .collect::<Vec<_>>(),
        vec!["b1"]
    );
    assert!(registry.get("a1").is_none());
    assert!(registry.get("a2").is_none());
    assert_eq!(registry.get("b1").expect("b1").info.id, "b1");
    assert_eq!(registry.order, vec![1]);
    assert_eq!(registry.by_plugin.get("a"), None);
    assert_eq!(registry.by_plugin.get("b"), Some(&vec![1]));
    assert_eq!(registry.slots.len(), 3);

    registry
        .register(slot("a1", &["a1"], &[]), "a")
        .expect("reregister a1");
    assert_eq!(
        registry
            .entries_in_order()
            .map(|entry| entry.info.id.as_str())
            .collect::<Vec<_>>(),
        vec!["b1", "a1"]
    );
    assert_eq!(registry.active.get("a1"), Some(&3));
    assert_eq!(registry.by_plugin.get("a"), Some(&vec![3]));
    assert_eq!(registry.slots.len(), 4);

    registry.retire_all();
    assert!(registry.entries_in_order().next().is_none());
    assert!(registry.get("b1").is_none());
    assert!(registry.get("a1").is_none());
    assert!(registry.active.is_empty());
    assert!(registry.by_plugin.is_empty());
    assert!(registry.order.is_empty());
    assert_eq!(registry.slots.len(), 4);
}

#[test]
fn language_registry_slot_pointers_stay_stable_across_growth_and_retirement() {
    let mut registry = LanguageRegistry::new();
    registry
        .register(slot("stable", &["st"], &["StableFile"]), "owner")
        .expect("register stable");
    let stable_pointer = registry
        .get("stable")
        .expect("stable slot")
        .descriptor_pointer();
    // SAFETY: pointer refers to host-owned slot storage kept by the registry.
    let stable_id_pointer = unsafe { (*stable_pointer).id.data };
    for index in 0..64 {
        let id = format!("extra_{index}");
        registry
            .register(slot(&id, &["ext"], &[]), "owner")
            .expect("register extra");
    }
    assert_eq!(registry.slots.len(), 65);
    assert_eq!(
        registry
            .get("stable")
            .expect("stable slot")
            .descriptor_pointer(),
        stable_pointer
    );
    // SAFETY: descriptor and borrowed string bytes remain owned by the slot.
    unsafe {
        assert_eq!((*stable_pointer).id.as_bytes(), b"stable");
        assert_eq!((*stable_pointer).id.data, stable_id_pointer);
    }

    registry.retire_owner("owner");
    assert!(registry.get("stable").is_none());
    assert!(registry.order.is_empty());
    assert_eq!(registry.slots.len(), 65);
    // SAFETY: retired slots stay allocated until registry destroy.
    unsafe {
        assert_eq!((*stable_pointer).id.as_bytes(), b"stable");
    }

    registry
        .register(slot("stable", &["st"], &[]), "owner")
        .expect("register replacement");
    let replacement_pointer = registry
        .get("stable")
        .expect("replacement")
        .descriptor_pointer();
    assert_ne!(replacement_pointer, stable_pointer);
    // SAFETY: old and replacement slots both remain allocated.
    unsafe {
        assert_eq!((*stable_pointer).id.as_bytes(), b"stable");
        assert_eq!((*replacement_pointer).id.as_bytes(), b"stable");
    }

    registry.retire_all();
    // SAFETY: clear/retire_all leaves slot storage alive until destroy.
    unsafe {
        assert_eq!((*stable_pointer).id.as_bytes(), b"stable");
        assert_eq!((*replacement_pointer).id.as_bytes(), b"stable");
    }
    registry.destroy();
}

#[test]
fn language_slot_builds_stable_owned_descriptor() {
    assert_send_sync::<LanguageSlot>();
    let stored = slot("rich", &["rs", "rust"], &["RichFile"]);
    assert_eq!(stored.info.id, "rich");
    let pointer = stored.descriptor_pointer();
    assert_eq!(pointer, ptr::from_ref(&stored.descriptor));
    // SAFETY: descriptor lives inside the live boxed language slot.
    let descriptor = unsafe { &*pointer };
    assert_eq!(
        descriptor.struct_size as usize,
        size_of::<ManjaLanguageDescriptorV1>()
    );
    assert_eq!(descriptor.abi_major, PluginAbi::MAJOR);
    assert_eq!(descriptor.abi_minor, PluginAbi::MINOR);
    assert_eq!(descriptor.id.as_bytes(), b"rich");
    assert_eq!(descriptor.display_name.as_bytes(), b"rich display");
    assert_eq!(descriptor.extension_count, 2);
    // SAFETY: extension array is owned by the stored language.
    let extensions =
        unsafe { std::slice::from_raw_parts(descriptor.extensions, descriptor.extension_count) };
    assert_eq!(extensions[0].as_bytes(), b"rs");
    assert_eq!(extensions[1].as_bytes(), b"rust");
    assert_eq!(descriptor.filename_count, 1);
    // SAFETY: filename array is owned by the stored language.
    let filenames =
        unsafe { std::slice::from_raw_parts(descriptor.filenames, descriptor.filename_count) };
    assert_eq!(filenames[0].as_bytes(), b"RichFile");
    assert_eq!(descriptor.line_comment.as_bytes(), b"//");
    assert_eq!(descriptor.block_comment_start.as_bytes(), b"/*");
    assert_eq!(descriptor.block_comment_end.as_bytes(), b"*/");
    assert_eq!(descriptor.bracket_count, 1);
    // SAFETY: bracket array is owned by the stored language.
    let brackets =
        unsafe { std::slice::from_raw_parts(descriptor.brackets, descriptor.bracket_count) };
    assert_eq!(brackets[0].open.as_bytes(), b"(");
    assert_eq!(brackets[0].close.as_bytes(), b")");
    assert_eq!(descriptor.highlights_query.as_bytes(), b"(id) @var");
    assert!(descriptor.injections_query.as_bytes().is_empty());
    assert!(descriptor.locals_query.as_bytes().is_empty());
    assert!(descriptor.tags_query.as_bytes().is_empty());
    assert_eq!(descriptor.grammar_abi_version, 15);
    let get_grammar = descriptor.get_grammar.expect("grammar callback");
    // SAFETY: test callback has no preconditions.
    assert_eq!(
        unsafe { get_grammar() },
        ptr::from_ref(&GRAMMAR_MARKER).cast::<c_void>()
    );

    let mut empty_descriptor = language_descriptor("empty", &[], &[], false);
    empty_descriptor.brackets.clear();
    let empty = LanguageSlot::new(empty_descriptor);
    // SAFETY: descriptor lives inside the live boxed language slot.
    let descriptor = unsafe { &*empty.descriptor_pointer() };
    assert!(descriptor.extensions.is_null());
    assert_eq!(descriptor.extension_count, 0);
    assert!(descriptor.filenames.is_null());
    assert_eq!(descriptor.filename_count, 0);
    assert!(descriptor.brackets.is_null());
    assert_eq!(descriptor.bracket_count, 0);
    assert!(descriptor.get_grammar.is_none());
}

#[test]
fn language_slot_from_ffi_validates_descriptor() {
    let mut descriptor = ManjaLanguageDescriptorV1::empty();
    let id = ManjaString::from_text("ffi_lang");
    let display = ManjaString::from_text("FFI Lang");
    let extensions = [ManjaString::from_text("ffi")];
    let filenames = [ManjaString::from_text("FFIFile")];
    let brackets = [ManjaBracketPairV1 {
        open: ManjaString::from_text("["),
        close: ManjaString::from_text("]"),
    }];
    descriptor.id = id;
    descriptor.display_name = display;
    descriptor.extension_count = extensions.len();
    descriptor.extensions = extensions.as_ptr();
    descriptor.filename_count = filenames.len();
    descriptor.filenames = filenames.as_ptr();
    descriptor.bracket_count = brackets.len();
    descriptor.brackets = brackets.as_ptr();
    descriptor.line_comment = ManjaString::from_text("#");
    descriptor.block_comment_start = ManjaString::from_text("<!--");
    descriptor.block_comment_end = ManjaString::from_text("-->");
    descriptor.highlights_query = ManjaString::from_text("(id)");
    descriptor.grammar_abi_version = 14;
    descriptor.get_grammar = Some(TestGrammar::get_grammar);

    // SAFETY: descriptor and arrays live for the call.
    let stored = unsafe { LanguageSlot::from_ffi(&descriptor) }.expect("stored");
    assert_eq!(stored.info.id, "ffi_lang");
    assert_eq!(stored.info.display_name, "FFI Lang");
    assert_eq!(stored.info.extensions, vec!["ffi"]);
    assert_eq!(stored.info.filenames, vec!["FFIFile"]);
    assert_eq!(stored.info.brackets[0].open, "[");
    assert_eq!(stored.info.brackets[0].close, "]");
    assert_eq!(stored.info.line_comment, "#");
    assert_eq!(stored.info.grammar_abi_version, 14);

    // SAFETY: null pointer is rejected.
    assert_eq!(
        unsafe { LanguageSlot::from_ffi(ptr::null()) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut bad_size = descriptor;
    bad_size.struct_size -= 4;
    // SAFETY: malformed descriptor is rejected.
    assert_eq!(
        unsafe { LanguageSlot::from_ffi(&bad_size) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_major = descriptor;
    bad_major.abi_major = PluginAbi::MAJOR + 1;
    // SAFETY: incompatible ABI major is rejected.
    assert_eq!(
        unsafe { LanguageSlot::from_ffi(&bad_major) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_minor = descriptor;
    bad_minor.abi_minor = PluginAbi::MINOR + 1;
    // SAFETY: newer ABI minor is rejected.
    assert_eq!(
        unsafe { LanguageSlot::from_ffi(&bad_minor) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut bad_id = descriptor;
    bad_id.id = ManjaString::empty();
    // SAFETY: invalid language id is rejected.
    assert_eq!(
        unsafe { LanguageSlot::from_ffi(&bad_id) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut bad_grammar = descriptor;
    bad_grammar.grammar_abi_version = 12;
    // SAFETY: unsupported grammar ABI is rejected.
    assert_eq!(
        unsafe { LanguageSlot::from_ffi(&bad_grammar) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );
    let mut no_grammar = descriptor;
    no_grammar.get_grammar = None;
    // SAFETY: missing grammar callback is rejected.
    assert_eq!(
        unsafe { LanguageSlot::from_ffi(&no_grammar) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );
}
