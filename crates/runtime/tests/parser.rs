use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::parser::ManifestParser;
use super::version::VersionCheck;
use super::{ManifestValue, PluginIds};

#[test]
fn manifest_parser_strip_comments_handles_quotes_and_escapes() {
    let text = "a = \"x#y\" # tail\nb = 'q#r' # tail\nc = \"esc\\\"#z\"\nd = plain # cut";
    let stripped = ManifestParser::strip_comments(text);
    assert_eq!(
        stripped,
        "a = \"x#y\" \nb = 'q#r' \nc = \"esc\\\"#z\"\nd = plain \n"
    );
    assert_eq!(ManifestParser::strip_comments(""), "");
    assert_eq!(
        ManifestParser::strip_comments("value = 1 # no quotes\n"),
        "value = 1 \n"
    );
    assert_eq!(
        ManifestParser::strip_comments("literal = 'it\\' # inside'\n"),
        "literal = 'it\\' \n"
    );
}

#[test]
fn manifest_parser_find_equals_skips_quoted_sections() {
    assert_eq!(ManifestParser::find_equals("a = b"), Some(2));
    assert_eq!(ManifestParser::find_equals("a=b"), Some(1));
    assert_eq!(ManifestParser::find_equals("no equals"), None);
    assert_eq!(ManifestParser::find_equals("\"a=b\" = c"), Some(6));
    assert_eq!(ManifestParser::find_equals("'a=b' = c"), Some(6));
    assert_eq!(ManifestParser::find_equals("\"a\\\"=b\" = c"), Some(8));
    assert_eq!(ManifestParser::find_equals("\"unterminated = "), None);
}

#[test]
fn manifest_parser_bracket_balance_counts_unquoted_brackets() {
    assert_eq!(ManifestParser::bracket_balance("[]").expect("balanced"), 0);
    assert_eq!(
        ManifestParser::bracket_balance("[[a], [b]]").expect("nested"),
        0
    );
    assert_eq!(ManifestParser::bracket_balance("[a").expect("open"), 1);
    assert_eq!(
        ManifestParser::bracket_balance("]"),
        Err("unmatched ']' in array".to_owned())
    );
    assert_eq!(
        ManifestParser::bracket_balance("a]b"),
        Err("unmatched ']' in array".to_owned())
    );
    assert_eq!(
        ManifestParser::bracket_balance("[\"]\"]").expect("quoted bracket"),
        0
    );
    assert_eq!(
        ManifestParser::bracket_balance("['[']").expect("literal bracket"),
        0
    );
    assert_eq!(
        ManifestParser::bracket_balance("[\"\\\"[\"]").expect("escaped quote"),
        0
    );
}

#[test]
fn manifest_parser_parse_quoted_handles_basic_literal_and_errors() {
    assert_eq!(
        ManifestParser::parse_quoted("\"abc\" rest", 0).expect("basic"),
        ("abc".to_owned(), 5)
    );
    assert_eq!(
        ManifestParser::parse_quoted("'abc' rest", 0).expect("literal"),
        ("abc".to_owned(), 5)
    );
    let escaped = r#""line\nnext\r\t\"\\""#;
    let (value, end) = ManifestParser::parse_quoted(escaped, 0).expect("escapes");
    assert_eq!(value, "line\nnext\r\t\"\\");
    assert_eq!(end, escaped.len());
    let literal = r#"'line\n'"#;
    let (value, end) = ManifestParser::parse_quoted(literal, 0).expect("literal text");
    assert_eq!(value, "line\\n");
    assert_eq!(end, literal.len());
    let unicode = "\"h\u{e9}\"";
    let (value, end) = ManifestParser::parse_quoted(unicode, 0).expect("unicode");
    assert_eq!(value, "h\u{e9}");
    assert_eq!(end, unicode.len());

    assert_eq!(
        ManifestParser::parse_quoted("", 0),
        Err("expected quoted string".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_quoted("abc", 0),
        Err("expected quoted string".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_quoted("x", 5),
        Err("string starts outside value".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_quoted("\"abc", 0),
        Err("unterminated basic string".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_quoted("'abc", 0),
        Err("unterminated literal string".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_quoted("\"\\q\"", 0),
        Err("unsupported escape sequence \\q".to_owned())
    );
}

#[test]
fn manifest_parser_parse_array_and_value() {
    assert_eq!(
        ManifestParser::parse_array("[]").expect("empty"),
        Vec::<String>::new()
    );
    assert_eq!(
        ManifestParser::parse_array("[  ]").expect("empty spaces"),
        Vec::<String>::new()
    );
    assert_eq!(
        ManifestParser::parse_array("[\"a\", 'b', \"c\"]").expect("values"),
        vec!["a", "b", "c"]
    );
    assert_eq!(
        ManifestParser::parse_array("[\n  \"a\",\n  \"b\",\n]").expect("multiline"),
        vec!["a", "b"]
    );
    assert_eq!(
        ManifestParser::parse_array("[\"a,b\", \"[c]\"]").expect("quoted punctuation"),
        vec!["a,b", "[c]"]
    );
    assert_eq!(
        ManifestParser::parse_array("no brackets"),
        Err("malformed array".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_array("\"a\""),
        Err("malformed array".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_array("[\"a\" \"b\"]"),
        Err("expected ',' between array elements".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_array("[a]"),
        Err("expected quoted string".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_array("[\"a\""),
        Err("malformed array".to_owned())
    );

    match ManifestParser::parse_value("  \"text\"  ").expect("text") {
        ManifestValue::Text(value) => assert_eq!(value, "text"),
        other => panic!("unexpected value: {other:?}"),
    }
    match ManifestParser::parse_value("'literal'").expect("literal") {
        ManifestValue::Text(value) => assert_eq!(value, "literal"),
        other => panic!("unexpected value: {other:?}"),
    }
    match ManifestParser::parse_value("[\"a\"]").expect("array") {
        ManifestValue::Array(values) => assert_eq!(values, vec!["a"]),
        other => panic!("unexpected value: {other:?}"),
    }
    assert_eq!(
        ManifestParser::parse_value("\"a\" trailing").err(),
        Some("trailing characters after string value".to_owned())
    );
    assert_eq!(
        ManifestParser::parse_value("true").err(),
        Some("expected string or array of strings".to_owned())
    );
}

#[test]
fn manifest_parser_parse_handles_tables_keys_and_multiline_arrays() {
    let parser = ManifestParser::new(
        "# comment\n[plugin]\nid = \"demo\"\ndependencies = [\n  \"a\",\n  \"b\",\n]\n",
        None,
    );
    let values = parser.parse().expect("parse");
    assert_eq!(values.len(), 2);
    assert!(matches!(
        values.get("id"),
        Some(ManifestValue::Text(value)) if value == "demo"
    ));
    assert!(matches!(
        values.get("dependencies"),
        Some(ManifestValue::Array(values)) if values == &vec!["a".to_owned(), "b".to_owned()]
    ));

    let error_cases = [
        ("missing table", "# comment\n", "missing [plugin] table"),
        (
            "unsupported table",
            "[plugin]\n[other]\n",
            "unsupported table [other]",
        ),
        (
            "duplicate table",
            "[plugin]\n[plugin]\n",
            "duplicate [plugin] table",
        ),
        ("malformed header", "[plugin\n", "malformed table header"),
        (
            "key outside",
            "id = \"x\"\n[plugin]\n",
            "key-value pair outside [plugin] table",
        ),
        (
            "missing equals",
            "[plugin]\ngarbage\n",
            "expected key = value",
        ),
        ("invalid key", "[plugin]\nBad = \"x\"\n", "invalid key"),
        (
            "duplicate key",
            "[plugin]\na = \"x\"\na = \"y\"\n",
            "duplicate key a",
        ),
        (
            "unterminated array",
            "[plugin]\na = [\"x\"\n",
            "unterminated array for key a",
        ),
        (
            "unterminated array eof",
            "[plugin]\na = [",
            "unterminated array for key a",
        ),
    ];
    for (name, text, expected) in error_cases {
        let error = ManifestParser::new(text, None)
            .parse()
            .expect_err(&format!("{name} must fail"));
        assert!(
            error.contains(expected),
            "unexpected error for {name}: {error}"
        );
    }

    let error = ManifestParser::new("[plugin]\na = [\"x\"\n", None)
        .parse()
        .expect_err("unterminated");
    assert!(error.contains("unterminated array"));

    let with_path = ManifestParser::new(
        "[plugin]\nid = \"demo\"\nversion = \"1.0.0\"\napi_version = \"1.0\"\nkind = \"general\"\nentry = \"lib.so\"\n",
        Some(Path::new("/tmp/plugin.toml")),
    );
    let values = with_path.parse().expect("parse values");
    let built = with_path.build(values).expect("build manifest");
    assert_eq!(built.source_path, Some(PathBuf::from("/tmp/plugin.toml")));
    assert_eq!(built.entry, Some(PathBuf::from("/tmp/lib.so")));
}

#[test]
fn manifest_parser_build_rejects_missing_and_wrong_types() {
    let required = [
        ("id", "missing required key id"),
        ("version", "missing required key version"),
        ("api_version", "missing required key api_version"),
        ("kind", "missing required key kind"),
        ("entry", "missing required key entry"),
    ];
    for (missing, expected) in required {
        let mut values = HashMap::new();
        if missing != "id" {
            values.insert("id".to_owned(), ManifestValue::Text("demo".to_owned()));
        }
        if missing != "version" {
            values.insert(
                "version".to_owned(),
                ManifestValue::Text("1.0.0".to_owned()),
            );
        }
        if missing != "api_version" {
            values.insert(
                "api_version".to_owned(),
                ManifestValue::Text("1.0".to_owned()),
            );
        }
        if missing != "kind" {
            values.insert("kind".to_owned(), ManifestValue::Text("general".to_owned()));
        }
        if missing != "entry" {
            values.insert("entry".to_owned(), ManifestValue::Text("lib.so".to_owned()));
        }
        let error = ManifestParser::new("", None)
            .build(values)
            .expect_err("missing key");
        assert_eq!(error, expected);
    }

    let mut values = HashMap::new();
    values.insert(
        "id".to_owned(),
        ManifestValue::Array(vec!["demo".to_owned()]),
    );
    let error = ManifestParser::new("", None)
        .build(values)
        .expect_err("array id");
    assert_eq!(error, "key id must be a string");

    let mut values = HashMap::new();
    values.insert("id".to_owned(), ManifestValue::Text("demo".to_owned()));
    values.insert(
        "version".to_owned(),
        ManifestValue::Text("1.0.0".to_owned()),
    );
    values.insert(
        "api_version".to_owned(),
        ManifestValue::Text("1.0".to_owned()),
    );
    values.insert("kind".to_owned(), ManifestValue::Text("general".to_owned()));
    values.insert("entry".to_owned(), ManifestValue::Text("lib.so".to_owned()));
    values.insert(
        "activation".to_owned(),
        ManifestValue::Array(vec!["eager".to_owned()]),
    );
    let error = ManifestParser::new("", None)
        .build(values)
        .expect_err("array activation");
    assert_eq!(error, "key activation must be a string");

    let mut values = HashMap::new();
    values.insert("id".to_owned(), ManifestValue::Text("demo".to_owned()));
    values.insert(
        "version".to_owned(),
        ManifestValue::Text("1.0.0".to_owned()),
    );
    values.insert(
        "api_version".to_owned(),
        ManifestValue::Text("1.0".to_owned()),
    );
    values.insert("kind".to_owned(), ManifestValue::Text("general".to_owned()));
    values.insert("entry".to_owned(), ManifestValue::Text("lib.so".to_owned()));
    values.insert(
        "dependencies".to_owned(),
        ManifestValue::Text("dep".to_owned()),
    );
    let error = ManifestParser::new("", None)
        .build(values)
        .expect_err("text dependencies");
    assert_eq!(error, "key dependencies must be an array");
}

#[test]
fn version_check_helpers_and_api_compatibility() {
    assert!(VersionCheck::is_digits("0"));
    assert!(VersionCheck::is_digits("12345"));
    assert!(!VersionCheck::is_digits(""));
    assert!(!VersionCheck::is_digits("12a"));
    assert!(!VersionCheck::is_digits("-1"));

    assert_eq!(VersionCheck::parse_core("1", 1, 3), Some((1, 0, 0)));
    assert_eq!(VersionCheck::parse_core("1.2", 1, 3), Some((1, 2, 0)));
    assert_eq!(VersionCheck::parse_core("1.2.3", 1, 3), Some((1, 2, 3)));
    assert_eq!(
        VersionCheck::parse_core("1.2.3-alpha.1+build.5", 1, 3),
        Some((1, 2, 3))
    );
    assert_eq!(VersionCheck::parse_core("1", 2, 3), None);
    assert_eq!(VersionCheck::parse_core("1.2.3.4", 1, 3), None);
    assert_eq!(VersionCheck::parse_core("1.a.3", 1, 3), None);
    assert_eq!(VersionCheck::parse_core("1..3", 1, 3), None);
    assert_eq!(VersionCheck::parse_core("", 1, 3), None);
    assert_eq!(VersionCheck::parse_core("1.2.3-", 1, 3), None);
    assert_eq!(VersionCheck::parse_core("1.2.3-a_b", 1, 3), None);
    assert_eq!(VersionCheck::parse_core("4294967296.0.0", 1, 3), None);
    assert_eq!(VersionCheck::parse_core(" 1.2.3", 1, 3), None);

    assert!(VersionCheck::valid_semver("1.2.3"));
    assert!(VersionCheck::valid_semver("1.2.3-rc.1"));
    assert!(VersionCheck::valid_semver("1.2.3+build"));
    assert!(!VersionCheck::valid_semver("1.2"));
    assert!(!VersionCheck::valid_semver("1.2.3.4"));
    assert!(!VersionCheck::valid_semver("1.2.3-"));

    assert!(VersionCheck::api_compatible("1").is_ok());
    assert!(VersionCheck::api_compatible("1.0").is_ok());
    assert!(VersionCheck::api_compatible("1.0.0").is_ok());
    assert!(VersionCheck::api_compatible("1.0.0-alpha").is_ok());
    assert!(
        VersionCheck::api_compatible("2.0")
            .expect_err("major")
            .contains("major")
    );
    assert!(
        VersionCheck::api_compatible("1.1")
            .expect_err("minor")
            .contains("minor")
    );
    assert!(
        VersionCheck::api_compatible("bad")
            .expect_err("invalid")
            .contains("invalid api_version")
    );
    assert!(VersionCheck::api_compatible("1.0.0.0").is_err());
}

#[test]
fn plugin_ids_validation() {
    for valid in ["a", "A1", "a_b-c.d", "0"] {
        assert!(PluginIds::valid(valid), "{valid}");
    }
    for invalid in ["", "bad id", "bad/id", "caf\u{e9}", "a=b", "a:b"] {
        assert!(!PluginIds::valid(invalid), "{invalid}");
    }
}
