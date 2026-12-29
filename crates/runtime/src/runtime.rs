//! Plugin runtime: manifest loading, lifecycle, registries, and safe API.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use libloading::Library;
use wrapper::{
    ManjaHostApiV1, ManjaPluginDescriptorFn, ManjaPluginDescriptorV1, ManjaStatus, PluginAbi,
};

use crate::abi::PluginDescriptorValidator;
use crate::document::{DocumentProvider, InMemoryDocumentProvider};
use crate::error::RuntimeError;
use crate::host::{HostContext, LogEntry, SharedHostState};
use crate::language::LanguageInfo;
use crate::manifest::{ActivationPolicy, PluginKind, PluginManifest};
use crate::syntax::SyntaxService;

/// Metadata about a registered plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginInfo {
    pub id: String,
    pub version: String,
    pub kind: PluginKind,
    pub activation: ActivationPolicy,
    pub active: bool,
    pub dependencies: Vec<String>,
    pub extensions: Vec<String>,
    pub entry: Option<std::path::PathBuf>,
}

/// Loads a dynamic plugin descriptor without ever unloading the library.
struct DescriptorLoader;

impl DescriptorLoader {
    fn load(path: &Path) -> Result<crate::abi::CopiedPluginDescriptor, RuntimeError> {
        // SAFETY: loading arbitrary plugin code is the purpose of this call.
        let library = unsafe { Library::new(path) }.map_err(|error| RuntimeError::LibraryLoad {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
        // Plugin libraries stay loaded for the process lifetime. Leaking the
        // handle guarantees libloading never calls dlclose.
        let library: &'static Library = Box::leak(Box::new(library));
        let entry_result =
            unsafe { library.get::<ManjaPluginDescriptorFn>(PluginAbi::ENTRY_SYMBOL) };
        let descriptor_pointer = match entry_result {
            Ok(symbol) => {
                let entry = *symbol;
                // SAFETY: canonical entry point returns a borrowed descriptor
                // whose backing library stays loaded.
                unsafe { entry() }
            }
            Err(_) => {
                return Err(RuntimeError::MissingSymbol {
                    path: path.to_path_buf(),
                    symbol: "manja_plugin_descriptor_v1".to_owned(),
                });
            }
        };
        // SAFETY: descriptor pointer comes from the loaded plugin and the
        // library is intentionally kept loaded.
        unsafe { PluginDescriptorValidator::read(descriptor_pointer) }
    }
}

struct PluginHost {
    _context: std::sync::Arc<HostContext>,
    api: ManjaHostApiV1,
}

struct PluginRecord {
    manifest: PluginManifest,
    descriptor: ManjaPluginDescriptorV1,
    host: Box<PluginHost>,
    active: bool,
}

/// Hosts built-in and dynamically loaded C ABI plugins.
pub struct PluginRuntime {
    shared: std::sync::Arc<SharedHostState>,
    documents: std::sync::Arc<InMemoryDocumentProvider>,
    plugins: HashMap<String, PluginRecord>,
    plugin_order: Vec<String>,
    active_order: Vec<String>,
    shut_down: bool,
}

impl Default for PluginRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginRuntime {
    /// Creates a runtime with an empty in-memory document provider.
    #[must_use]
    pub fn new() -> Self {
        let documents = std::sync::Arc::new(InMemoryDocumentProvider::new());
        let shared = std::sync::Arc::new(SharedHostState::new(std::sync::Arc::clone(&documents)));
        Self {
            shared,
            documents,
            plugins: HashMap::new(),
            plugin_order: Vec::new(),
            active_order: Vec::new(),
            shut_down: false,
        }
    }

    /// Creates a runtime with a caller-supplied document provider.
    #[must_use]
    pub fn with_document_provider(provider: std::sync::Arc<dyn DocumentProvider>) -> Self {
        let mut runtime = Self::new();
        runtime.set_document_provider(provider);
        runtime
    }

    /// Replaces the document provider used by host callbacks.
    pub fn set_document_provider(&mut self, provider: std::sync::Arc<dyn DocumentProvider>) {
        self.shared.set_document_provider(provider);
    }

    /// Alias for [`Self::set_document_provider`].
    pub fn register_document_provider(&mut self, provider: std::sync::Arc<dyn DocumentProvider>) {
        self.set_document_provider(provider);
    }

    /// Registers one immutable document version in the default in-memory provider.
    pub fn register_document(
        &mut self,
        document: u64,
        version: u64,
        bytes: impl Into<Vec<u8>>,
    ) -> Result<(), RuntimeError> {
        self.shared
            .ensure_in_memory(&self.documents)
            .map_err(|_| RuntimeError::InvalidState {
                message: "a custom document provider is installed".to_owned(),
            })?;
        self.documents.insert(document, version, bytes);
        Ok(())
    }

    /// Parses a manifest and validates its API version without loading code.
    pub fn discover_manifest(
        &self,
        manifest_path: impl AsRef<Path>,
    ) -> Result<PluginManifest, RuntimeError> {
        PluginManifest::from_file(manifest_path)
    }

    /// Registers a statically linked plugin descriptor.
    pub fn register_builtin(
        &mut self,
        descriptor: ManjaPluginDescriptorV1,
    ) -> Result<(), RuntimeError> {
        let (id, version) = PluginDescriptorValidator::validate_value(&descriptor)?;
        let manifest = PluginManifest::for_builtin(
            &id,
            &version,
            PluginKind::General,
            ActivationPolicy::Explicit,
            Vec::new(),
            Vec::new(),
        )?;
        self.insert_plugin(manifest, descriptor, id, version)
    }

    /// Registers a built-in descriptor with an explicit manifest (dependencies,
    /// activation policy, extensions).
    pub fn register_builtin_with_manifest(
        &mut self,
        manifest: PluginManifest,
        descriptor: ManjaPluginDescriptorV1,
    ) -> Result<(), RuntimeError> {
        manifest.validate_api_compatibility()?;
        let (id, version) = PluginDescriptorValidator::validate_value(&descriptor)?;
        self.insert_plugin(manifest, descriptor, id, version)
    }

    /// Loads a `plugin.toml`, loads its cdylib, validates its descriptor, and
    /// registers the plugin in the inactive state.
    pub fn load_manifest(
        &mut self,
        manifest_path: impl AsRef<Path>,
    ) -> Result<String, RuntimeError> {
        if self.shut_down {
            return Err(RuntimeError::InvalidState {
                message: "runtime is shut down".to_owned(),
            });
        }
        let manifest = PluginManifest::from_file(manifest_path)?;
        if self.plugins.contains_key(&manifest.id) {
            return Err(RuntimeError::DuplicatePlugin {
                id: manifest.id.clone(),
            });
        }
        let entry = manifest.entry.clone().ok_or_else(|| {
            RuntimeError::invalid_descriptor(None, "entry", "manifest has no entry")
        })?;
        let copied = DescriptorLoader::load(&entry)?;
        let id = copied.id.clone();
        self.insert_plugin(manifest, copied.descriptor, copied.id, copied.version)?;
        Ok(id)
    }

    fn insert_plugin(
        &mut self,
        manifest: PluginManifest,
        descriptor: ManjaPluginDescriptorV1,
        descriptor_id: String,
        descriptor_version: String,
    ) -> Result<(), RuntimeError> {
        if self.shut_down {
            return Err(RuntimeError::InvalidState {
                message: "runtime is shut down".to_owned(),
            });
        }
        manifest.validate_api_compatibility()?;
        if manifest.id != descriptor_id {
            return Err(RuntimeError::ManifestMismatch {
                plugin: descriptor_id.clone(),
                field: "id".to_owned(),
                manifest: manifest.id,
                descriptor: descriptor_id,
            });
        }
        if manifest.version != descriptor_version {
            return Err(RuntimeError::ManifestMismatch {
                plugin: descriptor_id,
                field: "version".to_owned(),
                manifest: manifest.version,
                descriptor: descriptor_version,
            });
        }
        if self.plugins.contains_key(&manifest.id) {
            return Err(RuntimeError::DuplicatePlugin {
                id: manifest.id.clone(),
            });
        }
        let context = HostContext::new(manifest.id.clone(), &self.shared);
        let api = HostContext::api_for(&context);
        let host = Box::new(PluginHost {
            _context: context,
            api,
        });
        let id = manifest.id.clone();
        self.plugin_order.push(id.clone());
        self.plugins.insert(
            id,
            PluginRecord {
                manifest,
                descriptor,
                host,
                active: false,
            },
        );
        Ok(())
    }

    /// Activates a plugin and all missing dependencies in dependency order.
    pub fn activate(&mut self, plugin_id: &str) -> Result<(), RuntimeError> {
        if self.shut_down {
            return Err(RuntimeError::InvalidState {
                message: "runtime is shut down".to_owned(),
            });
        }
        if !self.plugins.contains_key(plugin_id) {
            return Err(RuntimeError::UnknownPlugin {
                id: plugin_id.to_owned(),
            });
        }
        let mut stack = Vec::new();
        self.activate_recursive(plugin_id, &mut stack)
    }

    fn activate_recursive(
        &mut self,
        plugin_id: &str,
        stack: &mut Vec<String>,
    ) -> Result<(), RuntimeError> {
        if let Some(position) = stack.iter().position(|item| item == plugin_id) {
            let mut chain = stack[position..].to_vec();
            chain.push(plugin_id.to_owned());
            return Err(RuntimeError::DependencyCycle { chain });
        }
        let Some(record) = self.plugins.get(plugin_id) else {
            return Err(RuntimeError::UnknownPlugin {
                id: plugin_id.to_owned(),
            });
        };
        if record.active {
            return Ok(());
        }
        let dependencies = record.manifest.dependencies.clone();
        stack.push(plugin_id.to_owned());
        for dependency in &dependencies {
            if !self.plugins.contains_key(dependency) {
                stack.pop();
                return Err(RuntimeError::MissingDependency {
                    plugin: plugin_id.to_owned(),
                    dependency: dependency.clone(),
                });
            }
            if let Err(error) = self.activate_recursive(dependency, stack) {
                stack.pop();
                return Err(error);
            }
        }
        let (activate, host_pointer) = {
            let Some(record) = self.plugins.get(plugin_id) else {
                stack.pop();
                return Err(RuntimeError::UnknownPlugin {
                    id: plugin_id.to_owned(),
                });
            };
            let Some(activate) = record.descriptor.activate else {
                stack.pop();
                return Err(RuntimeError::invalid_descriptor(
                    Some(plugin_id),
                    "activate",
                    "activate function pointer must not be null",
                ));
            };
            (activate, &record.host.api as *const ManjaHostApiV1)
        };
        // SAFETY: plugin descriptor was validated; host API lives in a boxed
        // allocation for the plugin lifetime.
        let status = unsafe { activate(host_pointer) };
        stack.pop();
        if status != ManjaStatus::OK {
            self.shared.cleanup_plugin(plugin_id);
            return Err(RuntimeError::ActivationFailed {
                plugin: plugin_id.to_owned(),
                status,
            });
        }
        if let Some(record) = self.plugins.get_mut(plugin_id) {
            record.active = true;
        }
        self.active_order.push(plugin_id.to_owned());
        Ok(())
    }

    /// Activates every plugin whose manifest requests eager activation.
    pub fn activate_eager(&mut self) -> Result<(), RuntimeError> {
        let ids: Vec<String> = self
            .plugin_order
            .iter()
            .filter(|id| {
                self.plugins
                    .get(*id)
                    .is_some_and(|record| record.manifest.activation == ActivationPolicy::Eager)
            })
            .cloned()
            .collect();
        for id in ids {
            self.activate(&id)?;
        }
        Ok(())
    }

    /// Activates all registered plugins in registration order, resolving
    /// dependencies as needed.
    pub fn activate_all(&mut self) -> Result<(), RuntimeError> {
        let ids = self.plugin_order.clone();
        for id in ids {
            self.activate(&id)?;
        }
        Ok(())
    }

    /// Computes the dependency-first activation order for one plugin.
    pub fn activation_order(&self, plugin_id: &str) -> Result<Vec<String>, RuntimeError> {
        if !self.plugins.contains_key(plugin_id) {
            return Err(RuntimeError::UnknownPlugin {
                id: plugin_id.to_owned(),
            });
        }
        let mut visiting = Vec::new();
        let mut completed = HashSet::new();
        let mut order = Vec::new();
        self.collect_order(plugin_id, &mut visiting, &mut completed, &mut order)?;
        Ok(order)
    }

    fn collect_order(
        &self,
        plugin_id: &str,
        visiting: &mut Vec<String>,
        completed: &mut HashSet<String>,
        order: &mut Vec<String>,
    ) -> Result<(), RuntimeError> {
        if let Some(position) = visiting.iter().position(|item| item == plugin_id) {
            let mut chain = visiting[position..].to_vec();
            chain.push(plugin_id.to_owned());
            return Err(RuntimeError::DependencyCycle { chain });
        }
        if completed.contains(plugin_id) {
            return Ok(());
        }
        let Some(record) = self.plugins.get(plugin_id) else {
            return Err(RuntimeError::UnknownPlugin {
                id: plugin_id.to_owned(),
            });
        };
        visiting.push(plugin_id.to_owned());
        for dependency in &record.manifest.dependencies {
            if !self.plugins.contains_key(dependency) {
                visiting.pop();
                return Err(RuntimeError::MissingDependency {
                    plugin: plugin_id.to_owned(),
                    dependency: dependency.clone(),
                });
            }
            if let Err(error) = self.collect_order(dependency, visiting, completed, order) {
                visiting.pop();
                return Err(error);
            }
        }
        visiting.pop();
        completed.insert(plugin_id.to_owned());
        order.push(plugin_id.to_owned());
        Ok(())
    }

    /// Deactivates one active plugin after its active dependents are gone.
    pub fn deactivate(&mut self, plugin_id: &str) -> Result<(), RuntimeError> {
        let Some(record) = self.plugins.get(plugin_id) else {
            return Err(RuntimeError::UnknownPlugin {
                id: plugin_id.to_owned(),
            });
        };
        if !record.active {
            return Ok(());
        }
        let active_dependent = self.plugin_order.iter().find(|other| {
            other.as_str() != plugin_id
                && self.plugins.get(*other).is_some_and(|candidate| {
                    candidate.active
                        && candidate
                            .manifest
                            .dependencies
                            .iter()
                            .any(|dependency| dependency == plugin_id)
                })
        });
        if let Some(dependent) = active_dependent {
            return Err(RuntimeError::InvalidState {
                message: format!("plugin {plugin_id} is required by active plugin {dependent}"),
            });
        }
        let deactivate = self
            .plugins
            .get(plugin_id)
            .and_then(|entry| entry.descriptor.deactivate);
        let failure_status = deactivate.and_then(|function| {
            // SAFETY: plugin descriptor was validated and plugin libs stay loaded.
            let status = unsafe { function() };
            if status == ManjaStatus::OK {
                None
            } else {
                Some(status)
            }
        });
        self.shared.cleanup_plugin(plugin_id);
        if let Some(entry) = self.plugins.get_mut(plugin_id) {
            entry.active = false;
        }
        self.active_order.retain(|item| item != plugin_id);
        if let Some(status) = failure_status {
            return Err(RuntimeError::DeactivationFailed {
                plugin: plugin_id.to_owned(),
                status,
            });
        }
        Ok(())
    }

    /// Deactivates active plugins in reverse activation order and clears
    /// language and syntax-service registrations.
    pub fn shutdown(&mut self) -> Result<(), RuntimeError> {
        if self.shut_down {
            return Ok(());
        }
        self.shut_down = true;
        let active_ids: Vec<String> = self.active_order.iter().rev().cloned().collect();
        let mut first_error = None;
        for id in active_ids {
            if let Err(error) = self.deactivate(&id)
                && first_error.is_none()
            {
                first_error = Some(error);
            }
        }
        let remaining: Vec<String> = self.plugin_order.clone();
        for id in remaining {
            if self.plugins.get(&id).is_some_and(|record| record.active)
                && let Err(error) = self.deactivate(&id)
                && first_error.is_none()
            {
                first_error = Some(error);
            }
        }
        self.shared.clear_registrations();
        self.active_order.clear();
        if let Some(error) = first_error {
            Err(error)
        } else {
            Ok(())
        }
    }

    /// Returns plugin metadata in registration order.
    #[must_use]
    pub fn plugins(&self) -> Vec<PluginInfo> {
        self.plugin_order
            .iter()
            .filter_map(|id| self.plugin(id))
            .collect()
    }

    /// Returns metadata for one plugin.
    #[must_use]
    pub fn plugin(&self, plugin_id: &str) -> Option<PluginInfo> {
        let record = self.plugins.get(plugin_id)?;
        Some(PluginInfo {
            id: record.manifest.id.clone(),
            version: record.manifest.version.clone(),
            kind: record.manifest.kind,
            activation: record.manifest.activation,
            active: record.active,
            dependencies: record.manifest.dependencies.clone(),
            extensions: record.manifest.extensions.clone(),
            entry: record.manifest.entry.clone(),
        })
    }

    /// Returns all registered languages in registration order.
    #[must_use]
    pub fn languages(&self) -> Vec<LanguageInfo> {
        self.shared.languages()
    }

    /// Finds a language by its stable identifier.
    #[must_use]
    pub fn find_language(&self, id: &str) -> Option<LanguageInfo> {
        self.shared.language_by_id(id)
    }

    /// Finds a language by its stable identifier.
    #[must_use]
    pub fn find_language_by_id(&self, id: &str) -> Option<LanguageInfo> {
        self.shared.language_by_id(id)
    }

    /// Finds a language by file extension (leading dot optional).
    #[must_use]
    pub fn find_language_by_extension(&self, extension: &str) -> Option<LanguageInfo> {
        self.shared.language_by_extension(extension)
    }

    /// Finds a language by exact file name first, then file extension.
    #[must_use]
    pub fn find_language_by_path(&self, path: impl AsRef<Path>) -> Option<LanguageInfo> {
        self.shared.language_by_path(path.as_ref())
    }

    /// Returns the safe syntax-service handle when one is registered.
    #[must_use]
    pub fn syntax_service(&self) -> Option<SyntaxService> {
        self.shared.syntax_service().map(SyntaxService::new)
    }

    /// Returns the syntax service or an invalid-state error.
    pub fn require_syntax_service(&self) -> Result<SyntaxService, RuntimeError> {
        self.syntax_service()
            .ok_or_else(|| RuntimeError::InvalidState {
                message: "syntax service is not registered".to_owned(),
            })
    }

    /// Returns captured host log lines in order.
    #[must_use]
    pub fn logs(&self) -> Vec<LogEntry> {
        self.shared.logs()
    }

    /// Clears captured host log lines.
    pub fn clear_logs(&self) {
        self.shared.clear_logs();
    }
}

impl Drop for PluginRuntime {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}
