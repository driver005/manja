#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use runtime::{
    DocumentServiceGlue, DocumentServiceHandler, HostApi, HostPlugin, ManjaDocumentServiceV1,
    ManjaStatus, PluginKind, PluginManifest, PluginRuntime,
};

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

pub(crate) struct TestDocumentService {
    documents: RwLock<HashMap<u64, HashMap<u64, Vec<u8>>>>,
    pub(crate) length_calls: AtomicUsize,
    pub(crate) read_calls: AtomicUsize,
    length_error: Mutex<Option<i32>>,
    read_error: Mutex<Option<i32>>,
    overreport_read: AtomicBool,
}

impl TestDocumentService {
    pub(crate) fn new() -> Self {
        Self {
            documents: RwLock::new(HashMap::new()),
            length_calls: AtomicUsize::new(0),
            read_calls: AtomicUsize::new(0),
            length_error: Mutex::new(None),
            read_error: Mutex::new(None),
            overreport_read: AtomicBool::new(false),
        }
    }

    pub(crate) fn insert(&self, document: u64, version: u64, bytes: impl Into<Vec<u8>>) {
        let mut guard = self
            .documents
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .entry(document)
            .or_default()
            .insert(version, bytes.into());
    }

    pub(crate) fn remove_document(&self, document: u64) {
        let mut guard = self
            .documents
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.remove(&document);
    }

    pub(crate) fn set_length_error(&self, status: Option<i32>) {
        *self
            .length_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = status;
    }

    pub(crate) fn set_read_error(&self, status: Option<i32>) {
        *self
            .read_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = status;
    }

    pub(crate) fn set_overreport_read(&self, enabled: bool) {
        self.overreport_read.store(enabled, Ordering::SeqCst);
    }
}

impl DocumentServiceHandler for TestDocumentService {
    fn length(&self, document: u64, version: u64, out_length: *mut u64) -> i32 {
        self.length_calls.fetch_add(1, Ordering::SeqCst);
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if let Some(status) = *self
            .length_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return status;
        }
        let guard = self
            .documents
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(versions) = guard.get(&document) else {
            return ManjaStatus::NOT_FOUND;
        };
        let Some(bytes) = versions.get(&version) else {
            return ManjaStatus::NOT_FOUND;
        };
        let Ok(length) = u64::try_from(bytes.len()) else {
            return ManjaStatus::INTERNAL;
        };
        // SAFETY: out_length was checked non-null above.
        unsafe { out_length.write(length) };
        ManjaStatus::OK
    }

    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: *mut u8,
        capacity: usize,
        out_written: *mut usize,
    ) -> i32 {
        self.read_calls.fetch_add(1, Ordering::SeqCst);
        if out_written.is_null() || (capacity > 0 && buffer.is_null()) {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if let Some(status) = *self
            .read_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return status;
        }
        let guard = self
            .documents
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(versions) = guard.get(&document) else {
            return ManjaStatus::NOT_FOUND;
        };
        let Some(bytes) = versions.get(&version) else {
            return ManjaStatus::NOT_FOUND;
        };
        let Ok(start) = usize::try_from(offset) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        if start > bytes.len() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let available = &bytes[start..];
        let count = available.len().min(capacity);
        if count > 0 {
            // SAFETY: buffer and capacity describe the caller's writable
            // buffer for the duration of the call.
            let destination = unsafe { std::slice::from_raw_parts_mut(buffer, count) };
            destination.copy_from_slice(&available[..count]);
        }
        let written = if self.overreport_read.load(Ordering::SeqCst) {
            capacity.saturating_add(1)
        } else {
            count
        };
        // SAFETY: out_written was checked non-null above.
        unsafe { out_written.write(written) };
        ManjaStatus::OK
    }
}

pub(crate) struct TestHostPlugin {
    pub(crate) service: Arc<TestDocumentService>,
    pub(crate) activate_calls: AtomicUsize,
    pub(crate) deactivate_calls: AtomicUsize,
    pub(crate) activation_status: AtomicI32,
    pub(crate) deactivation_status: AtomicI32,
    pub(crate) register_service: AtomicBool,
    pub(crate) last_registration_status: AtomicI32,
}

impl TestHostPlugin {
    pub(crate) fn new(service: Arc<TestDocumentService>) -> Self {
        Self {
            service,
            activate_calls: AtomicUsize::new(0),
            deactivate_calls: AtomicUsize::new(0),
            activation_status: AtomicI32::new(ManjaStatus::OK),
            deactivation_status: AtomicI32::new(ManjaStatus::OK),
            register_service: AtomicBool::new(true),
            last_registration_status: AtomicI32::new(ManjaStatus::OK),
        }
    }

    pub(crate) fn manifest(id: &str) -> PluginManifest {
        PluginManifest::new(id, "1.0.0", "1.0", PluginKind::Document)
    }
}

impl HostPlugin for TestHostPlugin {
    fn activate(&self, host: &HostApi<'_>) -> i32 {
        self.activate_calls.fetch_add(1, Ordering::SeqCst);
        let configured = self.activation_status.load(Ordering::SeqCst);
        if configured != ManjaStatus::OK {
            return configured;
        }
        if !self.register_service.load(Ordering::SeqCst) {
            return ManjaStatus::OK;
        }
        // SAFETY: the runtime keeps this host plugin alive through the plugin
        // record, so the service Arc's allocation stays stable while active.
        let service: ManjaDocumentServiceV1 = unsafe {
            DocumentServiceGlue::<TestDocumentService>::with_handler(
                Arc::as_ptr(&self.service).cast_mut(),
            )
        };
        let status = host.register_document_service(&service);
        self.last_registration_status
            .store(status, Ordering::SeqCst);
        status
    }

    fn deactivate(&self) -> i32 {
        self.deactivate_calls.fetch_add(1, Ordering::SeqCst);
        self.deactivation_status.load(Ordering::SeqCst)
    }
}

pub(crate) fn register_document_plugin(
    runtime: &mut PluginRuntime,
    id: &str,
    service: Arc<TestDocumentService>,
) -> Arc<TestHostPlugin> {
    let plugin = Arc::new(TestHostPlugin::new(service));
    runtime
        .register_host_plugin(TestHostPlugin::manifest(id), plugin.clone())
        .expect("register document host plugin");
    plugin
}
