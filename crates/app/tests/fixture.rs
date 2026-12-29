use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Temporary plugin directory containing a compiled deterministic fixture.
pub(crate) struct PluginFixture {
    root: PathBuf,
}

impl PluginFixture {
    pub(crate) fn new() -> Self {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        Self::from_source(&manifest_dir.join("plugin.c"), "syntax.fixture", "syntax")
    }

    pub(crate) fn invalid_languages() -> Self {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        Self::from_source(
            &manifest_dir.join("tests").join("invalid.c"),
            "language.invalid",
            "general",
        )
    }

    fn from_source(source: &Path, id: &str, kind: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "manja-app-plugin-{}-{}-{}",
            std::process::id(),
            nanos,
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let plugin_dir = root.join("fixture");
        std::fs::create_dir_all(&plugin_dir).expect("create fixture plugin directory");

        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let include_dir = manifest_dir.join("../../include");
        let library = plugin_dir.join("libfixture.so");
        let compiler = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
        let output = Command::new(compiler)
            .args(["-shared", "-fPIC", "-O2", "-std=c11", "-I"])
            .arg(&include_dir)
            .arg(source)
            .arg("-o")
            .arg(&library)
            .output()
            .expect("run C compiler for plugin fixture");
        assert!(
            output.status.success(),
            "plugin fixture compilation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        std::fs::write(
            plugin_dir.join("plugin.toml"),
            format!(
                "[plugin]\nid = \"{id}\"\nversion = \"0.1.0\"\napi_version = \"1.0\"\nkind = \"{kind}\"\nentry = \"libfixture.so\"\nactivation = \"explicit\"\n"
            ),
        )
        .expect("write fixture manifest");
        Self { root }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for PluginFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
