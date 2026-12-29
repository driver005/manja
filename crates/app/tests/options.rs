use super::*;

#[test]
fn parses_required_plugin_directory_and_optional_file() {
    let options = Options::parse([
        OsString::from("--plugins"),
        OsString::from("/opt/manja/plugins"),
        OsString::from("note.rs"),
    ])
    .expect("valid options");
    assert_eq!(options.plugin_dir, PathBuf::from("/opt/manja/plugins"));
    assert_eq!(options.file, Some(PathBuf::from("note.rs")));

    let options = Options::parse([
        OsString::from("--plugins"),
        OsString::from("/opt/manja/plugins"),
    ])
    .expect("valid options without file");
    assert_eq!(options.plugin_dir, PathBuf::from("/opt/manja/plugins"));
    assert_eq!(options.file, None);
}

#[test]
fn rejects_missing_plugin_directory() {
    assert!(Options::parse(Vec::new()).is_err());
    assert!(Options::parse([OsString::from("note.rs")]).is_err());
    assert!(
        Options::parse([OsString::from("--plugins")])
            .expect_err("missing value")
            .to_string()
            .contains("--plugins requires")
    );
    assert!(Options::parse([OsString::from("--plugins"), OsString::from("--plugins")]).is_err());
    assert!(
        Options::parse([
            OsString::from("--plugins"),
            OsString::from("/plugins"),
            OsString::from("--plugins"),
            OsString::from("/other"),
        ])
        .is_err()
    );
}

#[test]
fn rejects_unknown_options_and_extra_files() {
    assert!(
        Options::parse([OsString::from("--unknown")])
            .expect_err("unknown option")
            .to_string()
            .contains("unknown option")
    );
    assert!(
        Options::parse([
            OsString::from("--plugins"),
            OsString::from("/plugins"),
            OsString::from("one.rs"),
            OsString::from("two.rs"),
        ])
        .is_err()
    );
}

#[test]
fn rejects_empty_plugin_value_and_accepts_dash_paths() {
    let error = Options::parse([OsString::from("--plugins"), OsString::from("")])
        .expect_err("empty plugin value");
    assert_eq!(
        error.to_string(),
        "--plugins requires a directory path (usage: manja --plugins <dir> [FILE])"
    );

    let options = Options::parse([OsString::from("--plugins"), OsString::from("-")])
        .expect("dash plugin dir");
    assert_eq!(options.plugin_dir, PathBuf::from("-"));
    assert_eq!(options.file, None);

    let options = Options::parse([
        OsString::from("--plugins"),
        OsString::from("/plugins"),
        OsString::from("-"),
    ])
    .expect("dash file");
    assert_eq!(options.file, Some(PathBuf::from("-")));
}

#[test]
fn reports_specific_duplicate_and_extra_argument_messages() {
    let duplicate = Options::parse([
        OsString::from("--plugins"),
        OsString::from("/one"),
        OsString::from("--plugins"),
        OsString::from("/two"),
    ])
    .expect_err("duplicate plugins");
    assert!(
        duplicate
            .to_string()
            .contains("--plugins may only be specified once")
    );

    let extra = Options::parse([
        OsString::from("--plugins"),
        OsString::from("/plugins"),
        OsString::from("one.rs"),
        OsString::from("two.rs"),
    ])
    .expect_err("extra file");
    assert!(
        extra
            .to_string()
            .contains("unexpected extra argument two.rs")
    );
}
