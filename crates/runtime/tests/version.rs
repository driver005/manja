use super::PluginIds;
use super::version::VersionCheck;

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
        VersionCheck::api_compatible("1.2")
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
