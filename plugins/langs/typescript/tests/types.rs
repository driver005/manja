use std::mem::size_of;

use abi::{ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1, PluginAbi};

use crate::QuerySource;
use crate::types::{QuerySet, SyncStatic};

struct SyncView;

impl SyncView {
    fn assert_sync<T: Sync>() {}
}

const SAMPLE: QuerySource = QuerySource::mit(
    "(identifier) @variable",
    "https://github.com/example/tree-sitter-demo",
    "tree-sitter-demo 1.2.3",
    "0123456789012345678901234567890123456789",
    "queries/highlights.scm",
    "assets/licenses/demo.LICENSE",
);

static PLUGIN_STORAGE: SyncStatic<ManjaPluginDescriptorV1> =
    SyncStatic(ManjaPluginDescriptorV1::empty());
static LANGUAGE_STORAGE: SyncStatic<ManjaLanguageDescriptorV1> =
    SyncStatic(ManjaLanguageDescriptorV1::empty());

#[test]
fn query_set_exposes_all_query_slots_and_value_semantics() {
    let set = QuerySet {
        highlights: Some(SAMPLE),
        injections: None,
        locals: Some(SAMPLE),
        tags: None,
    };
    assert_eq!(set.highlights, Some(SAMPLE));
    assert!(set.injections.is_none());
    assert_eq!(set.locals, Some(SAMPLE));
    assert!(set.tags.is_none());
    let copied = set;
    assert_eq!(copied.highlights, set.highlights);
    let different = QuerySet {
        highlights: Some(SAMPLE),
        injections: Some(SAMPLE),
        locals: Some(SAMPLE),
        tags: Some(SAMPLE),
    };
    assert_ne!(different, set);
    let debug = format!("{set:?}");
    assert!(debug.contains("QuerySet"));
}

#[test]
fn sync_static_wraps_descriptors_for_process_wide_immutable_access() {
    SyncView::assert_sync::<SyncStatic<ManjaPluginDescriptorV1>>();
    SyncView::assert_sync::<SyncStatic<ManjaLanguageDescriptorV1>>();
    let plugin = &PLUGIN_STORAGE.0;
    assert_eq!(
        plugin.struct_size as usize,
        size_of::<ManjaPluginDescriptorV1>()
    );
    assert_eq!(plugin.abi_major, PluginAbi::MAJOR);
    assert_eq!(plugin.abi_minor, PluginAbi::MINOR);
    let language = &LANGUAGE_STORAGE.0;
    assert_eq!(
        language.struct_size as usize,
        size_of::<ManjaLanguageDescriptorV1>()
    );
    assert_eq!(language.abi_major, PluginAbi::MAJOR);
    assert_eq!(language.abi_minor, PluginAbi::MINOR);
    assert_eq!(language.grammar_abi_version, PluginAbi::GRAMMAR_ABI_VERSION);
    let local = SyncStatic(7_u32);
    assert_eq!(local.0, 7);
}

#[test]
fn mit_marks_sources_as_mit_and_preserves_metadata() {
    assert_eq!(SAMPLE.text, "(identifier) @variable");
    assert_eq!(
        SAMPLE.upstream,
        "https://github.com/example/tree-sitter-demo"
    );
    assert_eq!(SAMPLE.crate_version, "tree-sitter-demo 1.2.3");
    assert_eq!(SAMPLE.commit, "0123456789012345678901234567890123456789");
    assert_eq!(SAMPLE.path, "queries/highlights.scm");
    assert_eq!(SAMPLE.license, "MIT");
    assert_eq!(SAMPLE.license_file, "assets/licenses/demo.LICENSE");
}

#[test]
fn sources_support_copy_equality_and_debug() {
    let copied = SAMPLE;
    assert_eq!(copied, SAMPLE);
    let different = QuerySource::mit(
        "",
        SAMPLE.upstream,
        SAMPLE.crate_version,
        SAMPLE.commit,
        SAMPLE.path,
        SAMPLE.license_file,
    );
    assert_ne!(different, SAMPLE);
    let debug = format!("{SAMPLE:?}");
    assert!(debug.contains("MIT"));
    assert!(debug.contains("queries/highlights.scm"));
}
