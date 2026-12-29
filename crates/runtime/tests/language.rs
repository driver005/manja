use abi::{
    BracketPairInfo, LanguageCall, LanguageDescriptor, LanguageService, ManjaLanguageDescriptorV1,
    SyntaxService,
};
use runtime::{GrammarAbi, PluginKind, PluginRuntime, PluginService, RuntimeError};

use support::{TestWorkspace, language_descriptor};

mod support;

#[test]
fn grammar_abi_support_boundaries() {
    assert!(GrammarAbi::supports(GrammarAbi::MIN));
    assert!(GrammarAbi::supports(GrammarAbi::MAX));
    assert!(GrammarAbi::supports(14));
    assert!(!GrammarAbi::supports(GrammarAbi::MIN - 1));
    assert!(!GrammarAbi::supports(GrammarAbi::MAX + 1));
    assert_eq!(GrammarAbi::MIN, 13);
    assert_eq!(GrammarAbi::MAX, 15);
}

fn descriptor_info(service: &PluginService<LanguageService>) -> LanguageDescriptor {
    let pointer = language_descriptor(service);
    // SAFETY: active language services return borrowed descriptor pointers
    // owned by the plugin for the lifetime of the loaded library.
    unsafe { ManjaLanguageDescriptorV1::to_rust(pointer) }.expect("valid language descriptor")
}

fn descriptor_ids(runtime: &PluginRuntime) -> Vec<String> {
    runtime
        .services::<LanguageService>()
        .iter()
        .map(|service| descriptor_info(service).id)
        .collect()
}

#[test]
fn language_plugin_services_descriptor_and_lifecycle() {
    let workspace = TestWorkspace::new("language_plugin");
    workspace.compile_c("language.c", "liblanguage.so", &[]);
    let manifest_path = workspace.write_manifest(
        "plugin.toml",
        "lang_plugin",
        "1.0.0",
        "general",
        "liblanguage.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    let loaded = runtime
        .load_manifest(&manifest_path)
        .expect("load language plugin");
    assert_eq!(loaded, "lang_plugin");
    assert!(!runtime.plugin("lang_plugin").expect("plugin").active);
    assert!(runtime.services::<LanguageService>().is_empty());

    runtime.activate("lang_plugin").expect("activate");
    let plugin = runtime.plugin("lang_plugin").expect("plugin");
    assert!(plugin.active);
    assert_eq!(plugin.kind, PluginKind::General);

    let services = runtime.services::<LanguageService>();
    assert_eq!(services.len(), 2);
    assert!(
        services
            .iter()
            .all(|service| service.plugin_id() == "lang_plugin")
    );
    assert!(services.iter().all(PluginService::is_available));

    let alpha = descriptor_info(&services[0]);
    assert_eq!(alpha.id, "alpha");
    assert_eq!(alpha.display_name, "Alpha Language");
    assert_eq!(alpha.extensions, vec!["alp", "alpha"]);
    assert_eq!(alpha.filenames, vec!["AlphaFile"]);
    assert_eq!(alpha.line_comment, "#");
    assert_eq!(alpha.block_comment_start, "<!--");
    assert_eq!(alpha.block_comment_end, "-->");
    assert_eq!(
        alpha.brackets,
        vec![BracketPairInfo {
            open: "<!--".to_owned(),
            close: "-->".to_owned()
        }]
    );
    assert_eq!(alpha.highlights_query, "(identifier) @variable");
    assert_eq!(alpha.injections_query, "");
    assert_eq!(alpha.locals_query, "");
    assert_eq!(alpha.tags_query, "");
    assert_eq!(alpha.grammar_abi_version, 14);
    assert!(alpha.get_grammar.is_some());

    let beta = descriptor_info(&services[1]);
    assert_eq!(beta.id, "beta");
    assert_eq!(beta.display_name, "Beta Language");
    assert_eq!(beta.extensions, vec!["bet"]);
    assert!(beta.filenames.is_empty());
    assert!(beta.brackets.is_empty());
    assert_eq!(beta.line_comment, "//");
    assert_eq!(beta.block_comment_start, "/*");
    assert_eq!(beta.block_comment_end, "*/");
    assert_eq!(beta.grammar_abi_version, 15);
    assert!(beta.get_grammar.is_some());

    let first = runtime
        .service::<LanguageService>()
        .expect("first language service");
    assert_eq!(first.plugin_id(), "lang_plugin");
    assert_eq!(descriptor_info(&first).id, "alpha");

    let logs = runtime.logs();
    assert!(logs.iter().any(|entry| {
        entry.plugin_id.as_deref() == Some("lang_plugin")
            && entry.level == 2
            && entry.message == "language plugin active"
    }));

    runtime
        .activate("lang_plugin")
        .expect("idempotent activate");
    assert_eq!(
        runtime.services::<LanguageService>().len(),
        2,
        "repeated activation must not duplicate language services"
    );

    let held = services;
    runtime.deactivate("lang_plugin").expect("deactivate");
    assert!(!runtime.plugin("lang_plugin").expect("plugin").active);
    assert!(runtime.services::<LanguageService>().is_empty());
    assert!(runtime.service::<LanguageService>().is_none());
    assert!(held.iter().all(|service| !service.is_available()));
    assert!(matches!(
        held[0].compute(LanguageCall::Descriptor {}),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(
        held[1]
            .compute(LanguageCall::Descriptor {})
            .is_err_and(|error| matches!(error, RuntimeError::InvalidState { .. }))
    );

    runtime.activate("lang_plugin").expect("reactivate");
    assert_eq!(descriptor_ids(&runtime), vec!["alpha", "beta"]);
    assert_eq!(
        runtime
            .service::<LanguageService>()
            .expect("reactivated service")
            .plugin_id(),
        "lang_plugin"
    );
    let active_services = runtime.services::<LanguageService>();
    assert!(active_services.iter().all(PluginService::is_available));
    let last_handles = active_services;

    runtime.shutdown().expect("shutdown");
    assert!(runtime.services::<LanguageService>().is_empty());
    assert!(runtime.service::<LanguageService>().is_none());
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(last_handles.iter().all(|service| !service.is_available()));
    assert!(matches!(
        last_handles[0].compute(LanguageCall::Descriptor {}),
        Err(RuntimeError::InvalidState { .. })
    ));
}

#[test]
fn language_services_track_generic_entries_across_plugins() {
    let workspace = TestWorkspace::new("language_services_multi_plugin");
    workspace.compile_c("language.c", "liblanguage.so", &[]);
    workspace.compile_c("cplugin.c", "libc_fixture.so", &[]);
    let language_manifest = workspace.write_manifest(
        "language.toml",
        "lang_plugin",
        "1.0.0",
        "general",
        "liblanguage.so",
        "explicit",
        &[],
    );
    let c_manifest = workspace.write_manifest(
        "cplugin.toml",
        "c_fixture",
        "1.0.0",
        "mixed",
        "libc_fixture.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    runtime
        .load_manifest(&language_manifest)
        .expect("load language plugin");
    runtime.load_manifest(&c_manifest).expect("load C plugin");
    runtime
        .activate("lang_plugin")
        .expect("activate language plugin");
    runtime.activate("c_fixture").expect("activate C plugin");

    let services = runtime.services::<LanguageService>();
    assert_eq!(services.len(), 3);
    assert_eq!(
        services
            .iter()
            .map(|service| service.plugin_id())
            .collect::<Vec<_>>(),
        vec!["lang_plugin", "lang_plugin", "c_fixture"]
    );
    assert_eq!(descriptor_ids(&runtime), vec!["alpha", "beta", "c_fixture"]);
    assert_eq!(
        runtime
            .service::<LanguageService>()
            .expect("first active language service")
            .plugin_id(),
        "lang_plugin"
    );

    let c_descriptor = descriptor_info(&services[2]);
    assert_eq!(c_descriptor.id, "c_fixture");
    assert_eq!(c_descriptor.display_name, "C Fixture");
    assert_eq!(c_descriptor.extensions, vec!["cfix"]);
    assert_eq!(c_descriptor.filenames, vec!["CPluginFixture"]);
    assert_eq!(
        c_descriptor.brackets,
        vec![BracketPairInfo {
            open: "(".to_owned(),
            close: ")".to_owned()
        }]
    );
    assert_eq!(c_descriptor.grammar_abi_version, 15);

    let syntax_services = runtime.services::<SyntaxService>();
    assert_eq!(syntax_services.len(), 1);
    assert_eq!(syntax_services[0].plugin_id(), "c_fixture");

    runtime
        .deactivate("lang_plugin")
        .expect("deactivate language plugin");
    assert!(!services[0].is_available());
    assert!(!services[1].is_available());
    assert!(
        services[0]
            .compute(LanguageCall::Descriptor {})
            .is_err_and(|error| matches!(error, RuntimeError::InvalidState { .. }))
    );
    let remaining = runtime.services::<LanguageService>();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].plugin_id(), "c_fixture");
    assert_eq!(descriptor_info(&remaining[0]).id, "c_fixture");
    assert_eq!(
        runtime
            .service::<LanguageService>()
            .expect("remaining language service")
            .plugin_id(),
        "c_fixture"
    );
    let syntax_services = runtime.services::<SyntaxService>();
    assert_eq!(syntax_services.len(), 1);
    assert_eq!(syntax_services[0].plugin_id(), "c_fixture");

    runtime
        .deactivate("c_fixture")
        .expect("deactivate C plugin");
    assert!(runtime.services::<LanguageService>().is_empty());
    assert!(runtime.services::<SyntaxService>().is_empty());
    assert!(runtime.service::<LanguageService>().is_none());
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(!remaining[0].is_available());

    runtime
        .activate("lang_plugin")
        .expect("reactivate language plugin");
    assert_eq!(descriptor_ids(&runtime), vec!["alpha", "beta"]);
    runtime
        .shutdown()
        .expect("shutdown clears remaining services");
    assert!(runtime.services::<LanguageService>().is_empty());
    assert!(runtime.services::<SyntaxService>().is_empty());
}
