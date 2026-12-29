use std::path::Path;

use abi::ManjaLanguageDescriptorV1;
use runtime::PluginRuntime;

use super::*;
use crate::fixture::PluginFixture;

fn descriptor_ids(pointers: &[*const ManjaLanguageDescriptorV1]) -> Vec<String> {
    pointers
        .iter()
        .map(|pointer| {
            // SAFETY: pointers come from active validated language services.
            unsafe { ManjaLanguageDescriptorV1::to_rust(*pointer) }
                .expect("valid descriptor")
                .id
        })
        .collect()
}

#[test]
fn resolves_exact_filenames_case_insensitive_extensions_and_empty_paths() {
    let plugin = PluginFixture::new();
    let mut runtime = PluginRuntime::new();
    runtime
        .load_plugins_dir(plugin.path())
        .expect("load fixture plugin");
    runtime
        .activate("syntax.fixture")
        .expect("activate fixture plugin");
    let resolver = LanguageResolver::new();

    let cases = [
        ("/tmp/main.rs", Some("rust")),
        ("/tmp/main.RS", Some("rust")),
        ("/tmp/main.JSON", Some("json")),
        ("/tmp/script.rs", Some("json")),
        ("/tmp/Script.rs", Some("rust")),
        ("/tmp/RustFile", Some("rust")),
        ("/tmp/JsonFile", Some("json")),
        ("/tmp/unknown.xyz", None),
        ("/tmp/noextension", None),
        ("/", None),
        ("", None),
    ];
    for (path, expected) in cases {
        let resolution = resolver.resolve(&runtime, Some(Path::new(path)));
        assert_eq!(
            resolution.as_ref().map(|found| found.id.as_str()),
            expected,
            "path {path:?}"
        );
    }
    assert!(resolver.resolve(&runtime, None).is_none());

    let resolution = resolver
        .resolve(&runtime, Some(Path::new("/tmp/main.rs")))
        .expect("rust resolution");
    assert_eq!(resolution.id, "rust");
    assert_eq!(resolution.languages.len(), 2);
    assert!(resolution.languages.contains(&resolution.primary));
    assert_eq!(
        descriptor_ids(&resolution.languages),
        vec!["rust".to_owned(), "json".to_owned()]
    );
    let catalog = LanguageResolver::catalog(&resolution);
    assert_eq!(catalog.primary, resolution.primary);
    assert_eq!(catalog.language_count, resolution.languages.len());
    // SAFETY: the catalog array is backed by the live resolution.
    let listed = unsafe { std::slice::from_raw_parts(catalog.languages, catalog.language_count) };
    assert_eq!(listed, resolution.languages.as_slice());
}

#[test]
fn deactivation_removes_language_from_resolution_and_catalog() {
    let plugin = PluginFixture::new();
    let mut runtime = PluginRuntime::new();
    runtime
        .load_plugins_dir(plugin.path())
        .expect("load fixture plugin");
    runtime
        .activate("syntax.fixture")
        .expect("activate fixture plugin");
    let resolver = LanguageResolver::new();
    assert!(
        resolver
            .resolve(&runtime, Some(Path::new("/tmp/main.rs")))
            .is_some()
    );

    runtime
        .deactivate("syntax.fixture")
        .expect("deactivate fixture plugin");
    assert!(
        resolver
            .resolve(&runtime, Some(Path::new("/tmp/main.rs")))
            .is_none()
    );
    assert!(
        resolver
            .resolve(&runtime, Some(Path::new("/tmp/script.rs")))
            .is_none()
    );
}

#[test]
fn invalid_language_services_are_skipped_from_resolution_and_catalog() {
    let plugin = PluginFixture::invalid_languages();
    let mut runtime = PluginRuntime::new();
    runtime
        .load_plugins_dir(plugin.path())
        .expect("load invalid-language fixture plugin");
    runtime
        .activate("language.invalid")
        .expect("activate invalid-language fixture plugin");
    assert_eq!(runtime.services::<abi::LanguageService>().len(), 5);

    let resolver = LanguageResolver::new();
    let resolution = resolver
        .resolve(&runtime, Some(Path::new("/tmp/main.val")))
        .expect("valid language resolution");
    assert_eq!(resolution.id, "valid");
    assert_eq!(resolution.languages.len(), 1);
    assert_eq!(resolution.primary, resolution.languages[0]);
    assert_eq!(
        descriptor_ids(&resolution.languages),
        vec!["valid".to_owned()]
    );

    let catalog = LanguageResolver::catalog(&resolution);
    assert_eq!(catalog.language_count, 1);
    assert_eq!(catalog.primary, resolution.primary);
    assert!(
        resolver
            .resolve(&runtime, Some(Path::new("/tmp/bad_size.bad_size")))
            .is_none()
    );

    runtime
        .deactivate("language.invalid")
        .expect("deactivate invalid-language fixture plugin");
    assert!(
        resolver
            .resolve(&runtime, Some(Path::new("/tmp/main.val")))
            .is_none()
    );
}
