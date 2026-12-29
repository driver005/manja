use std::fs;
use std::path::{Path, PathBuf};

use runtime::{ActivationPolicy, PluginKind, PluginManifest, RuntimeError};

use support::TestWorkspace;

mod support;

fn base_manifest(extra: &str) -> String {
    format!(
        "[plugin]\nid = \"demo.plugin\"\nversion = \"1.2.3\"\napi_version = \"1.0\"\nkind = \"general\"\nentry = \"libdemo.so\"\n{extra}"
    )
}

fn assert_manifest_error(text: &str, source: Option<&Path>) -> String {
    let error = PluginManifest::parse_str(text, source).expect_err("manifest must be rejected");
    match error {
        RuntimeError::Manifest { path, message } => {
            let expected = source.map_or_else(|| PathBuf::from("<memory>"), Path::to_path_buf);
            assert_eq!(path, expected);
            message
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn kind_and_activation_parse_and_render_canonical_values() {
    for (text, kind) in [
        ("language", PluginKind::Language),
        ("syntax", PluginKind::Syntax),
        ("mixed", PluginKind::Mixed),
        ("general", PluginKind::General),
        ("document", PluginKind::Document),
    ] {
        assert_eq!(text.parse::<PluginKind>().ok(), Some(kind));
        assert_eq!(kind.to_string(), text);
        assert_eq!(Into::<&'static str>::into(kind), text);
    }
    assert!("".parse::<PluginKind>().is_err());
    assert!("Language".parse::<PluginKind>().is_err());
    assert!("other".parse::<PluginKind>().is_err());

    for (text, policy) in [
        ("eager", ActivationPolicy::Eager),
        ("lazy", ActivationPolicy::Lazy),
        ("explicit", ActivationPolicy::Explicit),
    ] {
        assert_eq!(text.parse::<ActivationPolicy>().ok(), Some(policy));
        assert_eq!(policy.to_string(), text);
        assert_eq!(Into::<&'static str>::into(policy), text);
    }
    assert!("".parse::<ActivationPolicy>().is_err());
    assert!("Eager".parse::<ActivationPolicy>().is_err());
    assert!("manual".parse::<ActivationPolicy>().is_err());
}

#[test]
fn manifest_parse_full_fields_comments_and_entry_resolution() {
    let workspace = TestWorkspace::new("manifest_parse");
    let manifest_path = workspace.dir.join("plugin.toml");
    let manifest_text = r#"
# comment
[plugin]
id = "demo.plugin"
version = "1.2.3"
api_version = "1.0"
kind = "mixed"
entry = "libdemo.so"
activation = "lazy"
dependencies = [
  "dep_one", # inline comment
  'dep_two',
]
extensions = ["demo", "dm"]
"#;
    fs::write(&manifest_path, manifest_text).expect("write manifest");
    let manifest = PluginManifest::from_file(&manifest_path).expect("parse manifest");
    assert_eq!(manifest.source_path, Some(manifest_path.clone()));
    assert_eq!(manifest.id, "demo.plugin");
    assert_eq!(manifest.version, "1.2.3");
    assert_eq!(manifest.api_version, "1.0");
    assert_eq!(manifest.kind, PluginKind::Mixed);
    assert_eq!(manifest.activation, ActivationPolicy::Lazy);
    assert_eq!(manifest.dependencies, vec!["dep_one", "dep_two"]);
    assert_eq!(manifest.extensions, vec!["demo", "dm"]);
    assert_eq!(manifest.entry, Some(workspace.dir.join("libdemo.so")));
    assert_eq!(
        manifest.entry(),
        Some(workspace.dir.join("libdemo.so").as_path())
    );

    let defaults = PluginManifest::parse_str(
        "[plugin]\nid = \"minimal\"\nversion = \"1.0.0\"\napi_version = \"1\"\nkind = \"syntax\"\nentry = \"a.so\"\n",
        None,
    )
    .expect("defaults");
    assert_eq!(defaults.activation, ActivationPolicy::Explicit);
    assert!(defaults.dependencies.is_empty());
    assert!(defaults.extensions.is_empty());
    assert_eq!(defaults.source_path, None);
    assert_eq!(defaults.entry, Some(PathBuf::from(".").join("a.so")));
    assert_eq!(
        defaults.entry(),
        Some(PathBuf::from(".").join("a.so").as_path())
    );

    let source = Path::new("/tmp/configs/plugin.toml");
    let parsed = PluginManifest::parse_str(
        "[plugin]\nid = \"relative\"\nversion = \"1.0.0\"\napi_version = \"1.0.0\"\nkind = \"language\"\nentry = \"../lib/x.so\"\n",
        Some(source),
    )
    .expect("relative entry");
    assert_eq!(parsed.source_path, Some(source.to_path_buf()));
    assert_eq!(
        parsed.entry,
        Some(PathBuf::from("/tmp/configs/../lib/x.so"))
    );

    let absolute = Path::new("/opt/lib/absolute.so");
    let absolute_text = format!(
        "[plugin]\nid = \"abs\"\nversion = \"1.0.0\"\napi_version = \"1.0\"\nkind = \"syntax\"\nentry = \"{}\"\n",
        absolute.display()
    );
    let parsed = PluginManifest::parse_str(&absolute_text, None).expect("absolute entry");
    assert_eq!(parsed.entry, Some(absolute.to_path_buf()));
    assert_eq!(parsed.entry(), Some(absolute));
}

#[test]
fn manifest_comments_quotes_and_escapes_are_parsed() {
    let text = "[plugin]\nid = \"demo.plugin\" # trailing\nversion = '1.0.0'\napi_version = \"1.0\"\nkind = \"general\"\nentry = \"lib\\\"demo\\n#x.so\"\nextensions = [\"a#b\", 'c#d', \"tab\\tvalue\", \"slash\\\\value\"]\n";
    let manifest = PluginManifest::parse_str(text, None).expect("escaped manifest");
    assert_eq!(manifest.id, "demo.plugin");
    assert_eq!(manifest.version, "1.0.0");
    assert_eq!(
        manifest.entry,
        Some(PathBuf::from(".").join("lib\"demo\n#x.so"))
    );
    assert_eq!(
        manifest.extensions,
        vec!["a#b", "c#d", "tab\tvalue", "slash\\value"]
    );

    let literal = base_manifest("extensions = ['literal\\n']\n");
    let parsed = PluginManifest::parse_str(&literal, None).expect("literal string");
    assert_eq!(parsed.extensions, vec!["literal\\n"]);
    let carriage = PluginManifest::parse_str(&base_manifest("extensions = [\"a\\rb\"]\n"), None)
        .expect("carriage return escape");
    assert_eq!(carriage.extensions, vec!["a\rb"]);
}

#[test]
fn manifest_api_compatibility_accepts_supported_versions() {
    for api_version in [
        "1",
        "1.0",
        "1.1",
        "1.0.0",
        "1.0.0-alpha.1",
        "1.0.0+build.5",
        "1.0.0-rc.1+meta",
    ] {
        let text = base_manifest("").replace(
            "api_version = \"1.0\"",
            &format!("api_version = \"{api_version}\""),
        );
        let manifest = PluginManifest::parse_str(&text, None)
            .unwrap_or_else(|error| panic!("{api_version} rejected: {error}"));
        assert_eq!(manifest.api_version, api_version);
        manifest.validate_api_compatibility().expect("valid api");
    }
    for (api_version, expected_subject) in [
        ("2.0", "api_version major"),
        ("0.9.0", "api_version major"),
        ("1.2", "api_version minor"),
        ("1.2.0", "api_version minor"),
    ] {
        let text = base_manifest("").replace(
            "api_version = \"1.0\"",
            &format!("api_version = \"{api_version}\""),
        );
        let error = PluginManifest::parse_str(&text, None).expect_err("incompatible api");
        match error {
            RuntimeError::AbiMismatch { subject, found, .. } => {
                assert_eq!(subject, "plugin api_version");
                assert!(found.contains(expected_subject), "{found}");
            }
            other => panic!("unexpected error for {api_version}: {other:?}"),
        }
    }
    for api_version in ["1.0.0.0", "bad", ""] {
        let text = base_manifest("").replace(
            "api_version = \"1.0\"",
            &format!("api_version = \"{api_version}\""),
        );
        assert!(matches!(
            PluginManifest::parse_str(&text, None),
            Err(RuntimeError::Manifest { .. })
        ));
    }

    let mut manifest = PluginManifest::parse_str(&base_manifest(""), None).expect("base");
    manifest.api_version = "2.0".to_owned();
    assert!(matches!(
        manifest.validate_api_compatibility(),
        Err(RuntimeError::AbiMismatch { .. })
    ));
    manifest.api_version = "1.2".to_owned();
    assert!(matches!(
        manifest.validate_api_compatibility(),
        Err(RuntimeError::AbiMismatch { .. })
    ));
    manifest.api_version = "not-a-version".to_owned();
    assert!(matches!(
        manifest.validate_api_compatibility(),
        Err(RuntimeError::AbiMismatch { .. })
    ));
}

#[test]
fn manifest_file_errors_and_parse_str_errors_are_structured() {
    let workspace = TestWorkspace::new("manifest_errors");
    let missing = workspace.dir.join("missing.toml");
    match PluginManifest::from_file(&missing) {
        Err(RuntimeError::Manifest { path, message }) => {
            assert_eq!(path, missing);
            assert!(message.starts_with("read failed"));
        }
        other => panic!("unexpected result: {other:?}"),
    }
    let bad_file = workspace.write_text("bad.toml", "[plugin]\nid = \"x\"\n");
    match PluginManifest::from_file(&bad_file) {
        Err(RuntimeError::Manifest { path, message }) => {
            assert_eq!(path, bad_file);
            assert!(message.contains("missing field"), "{message}");
        }
        other => panic!("unexpected result: {other:?}"),
    }
    let directory = workspace.dir.join("directory.toml");
    fs::create_dir_all(&directory).expect("mkdir");
    assert!(matches!(
        PluginManifest::from_file(&directory),
        Err(RuntimeError::Manifest { .. })
    ));

    let source = Path::new("/source/plugin.toml");
    assert_manifest_error("", Some(source));
    assert_manifest_error("[plugin]\nid = \"x\"\n", Some(source));

    let cases: Vec<(&str, String)> = vec![
        ("missing table", "id = \"x\"\n".to_owned()),
        ("unsupported table", "[plugin]\n[other]\n".to_owned()),
        ("duplicate table", "[plugin]\n[plugin]\n".to_owned()),
        ("malformed header", "[plugin\n".to_owned()),
        ("outside key", "id = \"x\"\n[plugin]\n".to_owned()),
        ("missing equals", base_manifest("garbage\n")),
        ("invalid key uppercase", base_manifest("Bad = \"x\"\n")),
        ("invalid key hyphen", base_manifest("bad-key = \"x\"\n")),
        ("empty key", base_manifest(" = \"x\"\n")),
        (
            "duplicate key",
            base_manifest("activation = \"eager\"\nactivation = \"lazy\"\n"),
        ),
        ("unknown key", base_manifest("unknown = \"x\"\n")),
        (
            "array for text",
            base_manifest("").replace("id = \"demo.plugin\"", "id = [\"demo\"]"),
        ),
        ("text for array", base_manifest("dependencies = \"dep\"\n")),
        (
            "invalid id empty",
            base_manifest("").replace("id = \"demo.plugin\"", "id = \"\""),
        ),
        (
            "invalid id space",
            base_manifest("").replace("id = \"demo.plugin\"", "id = \"bad id\""),
        ),
        (
            "invalid id slash",
            base_manifest("").replace("id = \"demo.plugin\"", "id = \"bad/id\""),
        ),
        (
            "invalid id unicode",
            base_manifest("").replace("id = \"demo.plugin\"", "id = \"caf\u{e9}\""),
        ),
        (
            "invalid version short",
            base_manifest("").replace("version = \"1.2.3\"", "version = \"1.2\""),
        ),
        (
            "invalid version parts",
            base_manifest("").replace("version = \"1.2.3\"", "version = \"1.2.3.4\""),
        ),
        (
            "invalid version suffix",
            base_manifest("").replace("version = \"1.2.3\"", "version = \"1.2.3-\""),
        ),
        (
            "invalid kind",
            base_manifest("").replace("kind = \"general\"", "kind = \"bogus\""),
        ),
        (
            "invalid api",
            base_manifest("").replace("api_version = \"1.0\"", "api_version = \"x\""),
        ),
        (
            "empty entry",
            base_manifest("").replace("entry = \"libdemo.so\"", "entry = \"\""),
        ),
        (
            "invalid activation",
            base_manifest("activation = \"manual\"\n"),
        ),
        ("empty dependency", base_manifest("dependencies = [\"\"]\n")),
        (
            "invalid dependency",
            base_manifest("dependencies = [\"bad dep\"]\n"),
        ),
        (
            "duplicate dependency",
            base_manifest("dependencies = [\"a\", \"a\"]\n"),
        ),
        ("empty extension", base_manifest("extensions = [\"\"]\n")),
        (
            "dotted extension",
            base_manifest("extensions = [\".rs\"]\n"),
        ),
        (
            "unterminated array",
            base_manifest("dependencies = [\"a\"\n"),
        ),
        (
            "missing array comma",
            base_manifest("dependencies = [\"a\" \"b\"]\n"),
        ),
        ("missing array quote", base_manifest("dependencies = [a]\n")),
        (
            "array trailing garbage",
            base_manifest("dependencies = [\"a\" extra]\n"),
        ),
        (
            "string trailing garbage",
            base_manifest("extensions = \"x\" trailing\n"),
        ),
        (
            "unsupported escape",
            base_manifest("extensions = [\"a\\qb\"]\n"),
        ),
        (
            "unterminated basic",
            base_manifest("extensions = [\"abc]\n"),
        ),
        (
            "unterminated literal",
            base_manifest("extensions = ['abc]\n"),
        ),
        (
            "malformed array",
            base_manifest("dependencies = [\"a\"] extra\n"),
        ),
        ("non string value", base_manifest("extensions = true\n")),
    ];
    for (name, text) in &cases {
        let message = assert_manifest_error(text, None);
        assert!(!message.is_empty(), "empty message for {name}");
    }

    for required in ["id", "version", "api_version", "kind", "entry"] {
        let text = match required {
            "id" => {
                "[plugin]\nversion = \"1.0.0\"\napi_version = \"1.0\"\nkind = \"general\"\nentry = \"a.so\"\n"
            }
            "version" => {
                "[plugin]\nid = \"x\"\napi_version = \"1.0\"\nkind = \"general\"\nentry = \"a.so\"\n"
            }
            "api_version" => {
                "[plugin]\nid = \"x\"\nversion = \"1.0.0\"\nkind = \"general\"\nentry = \"a.so\"\n"
            }
            "kind" => {
                "[plugin]\nid = \"x\"\nversion = \"1.0.0\"\napi_version = \"1.0\"\nentry = \"a.so\"\n"
            }
            _ => {
                "[plugin]\nid = \"x\"\nversion = \"1.0.0\"\napi_version = \"1.0\"\nkind = \"general\"\n"
            }
        };
        let message = assert_manifest_error(text, None);
        assert!(message.contains("missing field"), "{message}");
    }
    let minimal = PluginManifest::parse_str(
        "[plugin]\nid = \"aB0_.-\"\nversion = \"1.0.0\"\napi_version = \"1.0\"\nkind = \"general\"\nentry = \"a.so\"\n",
        None,
    )
    .expect("allowed id characters");
    assert_eq!(minimal.id, "aB0_.-");
}
