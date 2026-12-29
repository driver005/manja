#[allow(dead_code)]
#[path = "support/commands.rs"]
mod commands;
#[allow(dead_code)]
#[path = "support/dir.rs"]
mod dir;

use std::fs;

use commands::Commands;
use dir::TestDir;

#[test]
fn cli_check_passes_for_workspace_outputs() {
    let root = TestDir::workspace_root();
    let output = Commands::run_wrapper(&["check"], &root);
    assert!(
        output.status.success(),
        "wrapper check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_help_prints_usage_and_succeeds() {
    let root = TestDir::workspace_root();
    for flag in ["--help", "-h", "help"] {
        let output = Commands::run_wrapper(&[flag], &root);
        assert!(
            output.status.success(),
            "wrapper {flag} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Usage: wrapper <generate|check>"));
        assert!(stdout.contains("--root <path>"));
    }
}

#[test]
fn cli_rejects_missing_unknown_and_extra_arguments() {
    let root = TestDir::workspace_root();
    let output = Commands::run_wrapper(&[], &root);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("missing command"),
        "unexpected stderr: {stderr}"
    );

    let output = Commands::run_wrapper(&["bogus"], &root);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unknown argument `bogus`"),
        "unexpected stderr: {stderr}"
    );

    let output = Commands::run_wrapper(&["generate", "check"], &root);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("multiple commands"),
        "unexpected stderr: {stderr}"
    );

    let output = Commands::run_wrapper(&["generate", "extra"], &root);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unknown argument `extra`"),
        "unexpected stderr: {stderr}"
    );

    let output = Commands::run_wrapper(&["--root"], &root);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("`--root` requires a directory argument"),
        "unexpected stderr: {stderr}"
    );

    let output = Commands::run_wrapper(&["--root", "/tmp"], &root);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("missing command"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn cli_generate_and_check_round_trip_with_root_option() {
    let dir = TestDir::new("cli-roundtrip");
    dir.copy_schema();
    let root = dir.path().to_str().expect("utf8 test path");
    let workspace = TestDir::workspace_root();

    let output = Commands::run_wrapper(&["--root", root, "generate"], &workspace);
    assert!(
        output.status.success(),
        "wrapper generate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let header_path = dir.path().join("include/manja/plugin.h");
    assert!(header_path.is_file());
    assert!(dir.path().join("crates/abi/src/lib.rs").is_file());
    assert!(dir.path().join("crates/abi/tests/contract.rs").is_file());

    let output = Commands::run_wrapper(&["check", "--root", root], &workspace);
    assert!(
        output.status.success(),
        "wrapper check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut stale = fs::read_to_string(&header_path).expect("read header");
    stale.push('\n');
    fs::write(&header_path, stale).expect("mutate header");
    let output = Commands::run_wrapper(&["check", "--root", root], &workspace);
    assert!(!output.status.success(), "check must fail on stale output");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("out of date"),
        "unexpected stderr: {stderr}"
    );
    assert!(stderr.contains("include/manja/plugin.h"));

    let output = Commands::run_wrapper(&["generate", "--root", root], &workspace);
    assert!(
        output.status.success(),
        "wrapper regenerate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = Commands::run_wrapper(&["check", "--root", root], &workspace);
    assert!(
        output.status.success(),
        "wrapper check after regenerate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_discovers_workspace_root_from_nested_directory() {
    let dir = TestDir::new("cli-nested");
    dir.copy_schema();
    let nested = dir.path().join("nested/deeper");
    fs::create_dir_all(&nested).expect("create nested directory");
    let output = Commands::run_wrapper(&["generate"], &nested);
    assert!(
        output.status.success(),
        "wrapper generate from nested directory failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.path().join("include/manja/plugin.h").is_file());
    assert!(dir.path().join("crates/abi/tests/contract.rs").is_file());
}

#[test]
fn cli_reports_missing_root_schema() {
    let dir = TestDir::new("cli-missing-schema");
    let root = dir.path().to_str().expect("utf8 test path");
    let workspace = TestDir::workspace_root();
    let output = Commands::run_wrapper(&["--root", root, "generate"], &workspace);
    assert!(!output.status.success(), "missing schema must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("plugin.v1.toml"),
        "unexpected stderr: {stderr}"
    );
    assert!(stderr.contains("I/O error"), "unexpected stderr: {stderr}");
}
