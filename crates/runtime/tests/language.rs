use runtime::{BracketPairInfo, GrammarAbi, LanguageInfo, PluginKind, PluginRuntime};

use support::TestWorkspace;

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

#[test]
fn language_registration_activation_copy_and_lookup() {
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
    assert!(runtime.languages().is_empty());

    runtime.activate("lang_plugin").expect("activate");
    let plugin = runtime.plugin("lang_plugin").expect("plugin");
    assert!(plugin.active);
    assert_eq!(plugin.kind, PluginKind::General);

    let alpha = runtime.find_language("alpha").expect("alpha language");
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

    let beta = runtime.find_language_by_id("beta").expect("beta language");
    assert_eq!(beta.display_name, "Beta Language");
    assert_eq!(beta.extensions, vec!["bet"]);
    assert!(beta.filenames.is_empty());
    assert!(beta.brackets.is_empty());
    assert_eq!(beta.line_comment, "//");
    assert_eq!(beta.block_comment_start, "/*");
    assert_eq!(beta.block_comment_end, "*/");
    assert_eq!(beta.grammar_abi_version, 15);
    assert_eq!(runtime.languages().len(), 2);

    let by_id = runtime.find_language("alpha").expect("by id");
    assert_eq!(by_id, alpha);
    let by_id_alias = runtime.find_language_by_id("alpha").expect("by id alias");
    assert_eq!(by_id_alias, alpha);
    let listed = runtime.languages();
    assert_eq!(
        listed
            .iter()
            .map(|language| language.id.as_str())
            .collect::<Vec<_>>(),
        vec!["alpha", "beta"]
    );

    assert_eq!(
        runtime
            .find_language_by_extension("alp")
            .expect("extension lookup")
            .id,
        "alpha"
    );
    assert_eq!(
        runtime
            .find_language_by_extension(".ALPHA")
            .expect("case-insensitive extension lookup")
            .id,
        "alpha"
    );
    assert_eq!(
        runtime
            .find_language_by_extension("BET")
            .expect("case-insensitive beta")
            .id,
        "beta"
    );
    assert!(runtime.find_language_by_extension("").is_none());
    assert!(runtime.find_language_by_extension(".").is_none());
    assert!(runtime.find_language_by_extension("missing").is_none());
    assert_eq!(
        runtime
            .find_language_by_path("/tmp/project/AlphaFile")
            .expect("filename lookup")
            .id,
        "alpha"
    );
    assert_eq!(
        runtime
            .find_language_by_path("/tmp/project/main.BET")
            .expect("path extension lookup")
            .id,
        "beta"
    );
    assert_eq!(
        runtime
            .find_language_by_path("AlphaFile.alp")
            .expect("filename miss falls back to extension")
            .id,
        "alpha"
    );
    assert!(
        runtime
            .find_language_by_path("/tmp/project/unknown.xyz")
            .is_none()
    );
    assert!(runtime.find_language_by_path("/").is_none());
    assert!(runtime.find_language("missing").is_none());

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
        runtime.languages().len(),
        2,
        "repeated activation must not duplicate languages"
    );

    runtime.deactivate("lang_plugin").expect("deactivate");
    assert!(!runtime.plugin("lang_plugin").expect("plugin").active);
    assert!(runtime.languages().is_empty());
    assert!(runtime.find_language("alpha").is_none());
    assert!(runtime.find_language_by_path("AlphaFile").is_none());

    runtime.activate("lang_plugin").expect("reactivate");
    assert_eq!(
        runtime.find_language("alpha").expect("reactivated").id,
        "alpha"
    );
    runtime.shutdown().expect("shutdown");
    assert!(runtime.languages().is_empty());
    assert!(runtime.syntax_service().is_none());
}

#[test]
fn language_info_value_traits() {
    let info = LanguageInfo {
        id: "demo".to_owned(),
        display_name: "Demo".to_owned(),
        extensions: vec!["dm".to_owned()],
        filenames: vec!["DemoFile".to_owned()],
        line_comment: "//".to_owned(),
        block_comment_start: "/*".to_owned(),
        block_comment_end: "*/".to_owned(),
        brackets: vec![BracketPairInfo {
            open: "(".to_owned(),
            close: ")".to_owned(),
        }],
        highlights_query: String::new(),
        injections_query: String::new(),
        locals_query: String::new(),
        tags_query: String::new(),
        grammar_abi_version: 15,
    };
    let cloned = info.clone();
    assert_eq!(info, cloned);
    assert!(format!("{info:?}").contains("Demo"));
}
