#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use runtime::PluginRuntime;

pub(crate) struct TestWorkspace {
    pub(crate) dir: PathBuf,
}

impl TestWorkspace {
    pub(crate) fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stem = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = stem.join("../../target/runtime-tests").join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            name
        ));
        fs::create_dir_all(&dir).expect("create test workspace");
        Self { dir }
    }

    pub(crate) fn fixtures_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
    }

    pub(crate) fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    pub(crate) fn compile_c(&self, source: &str, output: &str, extra: &[&str]) -> PathBuf {
        let source_path = Self::fixtures_dir().join(source);
        let output_path = self.dir.join(output);
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent).expect("create output directory");
        }
        let include_path = Self::workspace_root().join("include");
        let compiler = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
        let mut command = Command::new(compiler);
        command
            .arg("-shared")
            .arg("-fPIC")
            .arg("-O2")
            .arg("-std=c11")
            .arg("-I")
            .arg(include_path);
        command.args(extra);
        command.arg(source_path).arg("-o").arg(&output_path);
        let result = command.output().expect("run C compiler");
        assert!(
            result.status.success(),
            "C compilation failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        output_path
    }

    pub(crate) fn compile_rust_fixture(&self, output: &str) -> PathBuf {
        let source = Self::fixtures_dir().join("plugin.rs");
        let output_path = self.dir.join(output);
        let compiler = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
        let result = Command::new(compiler)
            .args(["--edition", "2024", "--crate-type", "cdylib", "-O", "-o"])
            .arg(&output_path)
            .arg(source)
            .output()
            .expect("run rustc");
        assert!(
            result.status.success(),
            "Rust fixture compilation failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        output_path
    }

    pub(crate) fn compile_record(&self, output: &str, id: &str, number: u8) -> PathBuf {
        self.compile_record_with(output, id, number, &[])
    }

    pub(crate) fn compile_record_with(
        &self,
        output: &str,
        id: &str,
        number: u8,
        extra: &[&str],
    ) -> PathBuf {
        let number_flag = format!("-DRECORD_N={number}");
        let id_flag = format!("-DPLUGIN_ID=\"{id}\"");
        let mut flags = vec![number_flag.as_str(), id_flag.as_str()];
        flags.extend_from_slice(extra);
        self.compile_c("record.c", output, &flags)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_manifest(
        &self,
        name: &str,
        id: &str,
        version: &str,
        kind: &str,
        entry: &str,
        activation: &str,
        dependencies: &[&str],
    ) -> PathBuf {
        let deps = dependencies
            .iter()
            .map(|dependency| format!("\"{dependency}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let text = format!(
            "[plugin]\nid = \"{id}\"\nversion = \"{version}\"\napi_version = \"1.0\"\nkind = \"{kind}\"\nentry = \"{entry}\"\nactivation = \"{activation}\"\ndependencies = [{deps}]\nextensions = [\"fixture\"]\n"
        );
        self.write_text(name, &text)
    }

    pub(crate) fn write_text(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create manifest directory");
        }
        fs::write(&path, text).expect("write manifest");
        path
    }
}

impl Drop for TestWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

pub(crate) fn event_messages(runtime: &PluginRuntime) -> Vec<String> {
    runtime
        .logs()
        .into_iter()
        .filter(|entry| {
            entry.message.starts_with("activate-") || entry.message.starts_with("deactivate-")
        })
        .map(|entry| entry.message)
        .collect()
}
