#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use abi::{
    AbiConvert, DocumentServiceGlue, DocumentServiceHandler, LanguageCall, LanguageReply,
    LanguageService, ManjaByteRange, ManjaDocumentServiceV1, ManjaEditDeltaV1,
    ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaLanguageCatalogV1, ManjaLanguageDescriptorV1,
    ManjaSession, ManjaStatus, ManjaString, SyntaxCall, SyntaxReply, SyntaxService,
};
use runtime::{
    HostApi, HostPlugin, PluginKind, PluginManifest, PluginRuntime, PluginService, RuntimeError,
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
    pub(crate) fail_after_register: AtomicBool,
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
            fail_after_register: AtomicBool::new(false),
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
        if status == ManjaStatus::OK && self.fail_after_register.load(Ordering::SeqCst) {
            return ManjaStatus::PLUGIN;
        }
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

pub(crate) fn language_descriptor(
    service: &PluginService<LanguageService>,
) -> *const ManjaLanguageDescriptorV1 {
    match service
        .compute(LanguageCall::Descriptor {})
        .expect("language descriptor")
    {
        LanguageReply::Descriptor(pointer) => {
            assert!(!pointer.is_null());
            pointer
        }
    }
}

pub(crate) fn language_info(service: &PluginService<LanguageService>) -> abi::LanguageDescriptor {
    let pointer = language_descriptor(service);
    // SAFETY: active language services return borrowed descriptor pointers
    // owned by the plugin for the lifetime of the loaded library.
    unsafe { ManjaLanguageDescriptorV1::to_rust(pointer) }.expect("valid language descriptor")
}

pub(crate) fn synthetic_language_descriptor(id: &'static str) -> ManjaLanguageDescriptorV1 {
    let mut descriptor = ManjaLanguageDescriptorV1::empty();
    descriptor.id = ManjaString::from_text(id);
    descriptor
}

pub(crate) fn syntax_create_session_with_catalog(
    service: &PluginService<SyntaxService>,
    catalog: ManjaLanguageCatalogV1,
    document: u64,
    version: u64,
) -> Result<ManjaSession, RuntimeError> {
    match service.compute(SyntaxCall::CreateSession {
        catalog,
        document,
        version,
    })? {
        SyntaxReply::Session(session) => Ok(session),
        SyntaxReply::Done => Err(RuntimeError::Internal {
            message: "unexpected done reply for create_session".to_owned(),
        }),
    }
}

pub(crate) fn syntax_create_session(
    service: &PluginService<SyntaxService>,
    primary: *const ManjaLanguageDescriptorV1,
    document: u64,
    version: u64,
) -> Result<ManjaSession, RuntimeError> {
    let languages = [primary];
    let catalog = ManjaLanguageCatalogV1 {
        primary,
        languages: languages.as_ptr(),
        language_count: languages.len(),
    };
    syntax_create_session_with_catalog(service, catalog, document, version)
}

pub(crate) fn syntax_apply_edit(
    service: &PluginService<SyntaxService>,
    session: ManjaSession,
    document: u64,
    version: u64,
    start_byte: u64,
    old_end_byte: u64,
    new_end_byte: u64,
) -> Result<(), RuntimeError> {
    match service.compute(SyntaxCall::ApplyEdit {
        session,
        document,
        delta: ManjaEditDeltaV1 {
            version,
            start_byte,
            old_end_byte,
            new_end_byte,
        },
    })? {
        SyntaxReply::Done => Ok(()),
        SyntaxReply::Session(_) => Err(RuntimeError::Internal {
            message: "unexpected session reply for apply_edit".to_owned(),
        }),
    }
}

pub(crate) fn syntax_destroy_session(
    service: &PluginService<SyntaxService>,
    session: ManjaSession,
) -> Result<(), RuntimeError> {
    match service.compute(SyntaxCall::DestroySession { session })? {
        SyntaxReply::Done => Ok(()),
        SyntaxReply::Session(_) => Err(RuntimeError::Internal {
            message: "unexpected session reply for destroy_session".to_owned(),
        }),
    }
}

#[derive(Debug)]
pub(crate) struct TestHighlightSink {
    pub(crate) spans: Vec<(u64, u64, u32, u32)>,
    pub(crate) names: Vec<String>,
}

impl TestHighlightSink {
    pub(crate) fn new() -> Self {
        Self {
            spans: Vec::new(),
            names: Vec::new(),
        }
    }

    pub(crate) fn vtable(&mut self) -> ManjaHighlightSinkV1 {
        ManjaHighlightSinkV1 {
            struct_size: std::mem::size_of::<ManjaHighlightSinkV1>() as u32,
            user_data: std::ptr::from_mut(self).cast::<std::ffi::c_void>(),
            emit: Some(Self::emit),
        }
    }

    unsafe extern "C" fn emit(
        user_data: *mut std::ffi::c_void,
        spans_pointer: *const ManjaHighlightSpanV1,
        span_count: usize,
        names_pointer: *const ManjaString,
        name_count: usize,
    ) -> i32 {
        if user_data.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if (span_count > 0 && spans_pointer.is_null())
            || (name_count > 0 && names_pointer.is_null())
        {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: the plugin supplies arrays of the declared counts for this call.
        let raw_spans: &[ManjaHighlightSpanV1] = if span_count == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(spans_pointer, span_count) }
        };
        // SAFETY: the plugin supplies arrays of the declared counts for this call.
        let raw_names: &[ManjaString] = if name_count == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(names_pointer, name_count) }
        };
        let mut names = Vec::with_capacity(name_count);
        for raw_name in raw_names {
            // SAFETY: name strings are borrowed for this callback.
            let Ok(name) = (unsafe { AbiConvert::string("name", *raw_name) }) else {
                return ManjaStatus::INVALID_ARGUMENT;
            };
            names.push(name);
        }
        // SAFETY: user_data points to the live sink for this call.
        let sink = unsafe { &mut *user_data.cast::<TestHighlightSink>() };
        let offset = u32::try_from(sink.names.len()).unwrap_or(u32::MAX);
        let mut local = Vec::with_capacity(span_count);
        for raw in raw_spans {
            let Some(highlight_id) = offset.checked_add(raw.highlight_id) else {
                return ManjaStatus::LIMIT;
            };
            local.push((raw.start_byte, raw.end_byte, highlight_id, raw.flags));
        }
        sink.names.extend(names);
        sink.spans.extend(local);
        ManjaStatus::OK
    }
}

pub(crate) fn syntax_highlight(
    service: &PluginService<SyntaxService>,
    session: ManjaSession,
    document: u64,
    version: u64,
    start: u64,
    end: u64,
) -> Result<TestHighlightSink, RuntimeError> {
    let mut sink = TestHighlightSink::new();
    let vtable = sink.vtable();
    match service.compute(SyntaxCall::Highlight {
        session,
        document,
        version,
        range: ManjaByteRange::new(start, end),
        sink: vtable,
    })? {
        SyntaxReply::Done => Ok(sink),
        SyntaxReply::Session(_) => Err(RuntimeError::Internal {
            message: "unexpected session reply for highlight".to_owned(),
        }),
    }
}
