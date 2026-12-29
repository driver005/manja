//! Plugin runtime: manifest loading, lifecycle, registries, and safe API.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use abi::{ManjaHostApiV1, ManjaStatus};

use crate::error::RuntimeError;
use crate::host::{HostApi, HostContext, HostPlugin, LogEntry, SharedHostState};
use crate::language::LanguageInfo;
use crate::loader::PluginLoader;
use crate::manifest::{ActivationPolicy, PluginManifest};
use crate::syntax::SyntaxService;

pub use crate::types::PluginInfo;
use crate::types::{PluginHost, PluginRecord, PluginSource};

/// Hosts dynamically loaded and in-process plugins with one registry lifecycle.
pub struct PluginRuntime {
    pub(super) shared: Arc<SharedHostState>,
    pub(super) plugins: HashMap<String, PluginRecord>,
    pub(super) plugin_order: Vec<String>,
    pub(super) active_order: Vec<String>,
    pub(super) shut_down: bool,
}

impl Default for PluginRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginRuntime {
    /// Creates an empty runtime with no plugins or services registered.
    #[must_use]
    pub fn new() -> Self {
        let shared = Arc::new(SharedHostState::new());
        Self {
            shared,
            plugins: HashMap::new(),
            plugin_order: Vec::new(),
            active_order: Vec::new(),
            shut_down: false,
        }
    }

    /// Consumes the runtime, deactivates plugins, and releases libraries.
    pub fn destroy(mut self) {
        let _ = self.shutdown();
        self.active_order.clear();
        self.plugin_order.clear();
        let records: Vec<PluginRecord> = self.plugins.drain().map(|(_, record)| record).collect();
        for record in records {
            record.destroy();
        }
    }

    /// Parses a manifest and validates its API version without loading code.
    pub fn discover_manifest(
        &self,
        manifest_path: impl AsRef<Path>,
    ) -> Result<PluginManifest, RuntimeError> {
        PluginManifest::from_file(manifest_path)
    }

    /// Loads every plugin directory containing `plugin.toml` below `directory`.
    ///
    /// Directories are traversed recursively in sorted path order and each
    /// manifest directory is registered in the inactive state. A directory
    /// containing `plugin.toml` is treated as one plugin root and is not
    /// searched further. Entries that are not directories or that lack a
    /// `plugin.toml` manifest are ignored. Returns the number of manifests
    /// loaded.
    pub fn load_plugins_dir(&mut self, directory: impl AsRef<Path>) -> Result<usize, RuntimeError> {
        if self.shut_down {
            return Err(RuntimeError::InvalidState {
                message: "runtime is shut down".to_owned(),
            });
        }
        let directory = directory.as_ref();
        let metadata =
            std::fs::metadata(directory).map_err(|error| RuntimeError::InvalidArgument {
                message: format!(
                    "plugin directory {} is unavailable: {error}",
                    directory.display()
                ),
            })?;
        if !metadata.is_dir() {
            return Err(RuntimeError::InvalidArgument {
                message: format!("plugin path {} is not a directory", directory.display()),
            });
        }
        let mut manifests = Vec::new();
        Self::collect_manifests(directory, &mut manifests)?;
        manifests.sort();
        let mut loaded = 0;
        for manifest_path in manifests {
            self.load_manifest(&manifest_path)?;
            loaded += 1;
        }
        Ok(loaded)
    }

    fn collect_manifests(
        directory: &Path,
        manifests: &mut Vec<std::path::PathBuf>,
    ) -> Result<(), RuntimeError> {
        let entries =
            std::fs::read_dir(directory).map_err(|error| RuntimeError::InvalidArgument {
                message: format!(
                    "failed to read plugin directory {}: {error}",
                    directory.display()
                ),
            })?;
        let mut subdirectories = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| RuntimeError::InvalidArgument {
                message: format!(
                    "failed to read plugin directory entry in {}: {error}",
                    directory.display()
                ),
            })?;
            let path = entry.path();
            if path.is_dir() {
                subdirectories.push(path);
            }
        }
        subdirectories.sort();
        for subdirectory in subdirectories {
            let manifest_path = subdirectory.join("plugin.toml");
            if manifest_path.is_file() {
                manifests.push(manifest_path);
            } else {
                Self::collect_manifests(&subdirectory, manifests)?;
            }
        }
        Ok(())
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
        let loader = PluginLoader::new(&entry)?;
        let id = loader.descriptor().id.clone();
        self.insert_plugin(manifest, loader)?;
        Ok(id)
    }

    pub(super) fn insert_plugin(
        &mut self,
        manifest: PluginManifest,
        loader: PluginLoader,
    ) -> Result<(), RuntimeError> {
        if self.shut_down {
            return Err(RuntimeError::InvalidState {
                message: "runtime is shut down".to_owned(),
            });
        }
        manifest.validate_api_compatibility()?;
        let descriptor_id = loader.descriptor().id.clone();
        let descriptor_version = loader.descriptor().version.clone();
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
        let host = Box::new(PluginHost::new(context, api));
        let id = manifest.id.clone();
        self.plugin_order.push(id.clone());
        self.plugins.insert(
            id,
            PluginRecord::new(manifest, PluginSource::Dynamic(loader), host, false),
        );
        Ok(())
    }

    /// Registers an in-process host plugin through the standard plugin
    /// registry and lifecycle flow.
    pub fn register_host_plugin(
        &mut self,
        manifest: PluginManifest,
        plugin: Arc<dyn HostPlugin>,
    ) -> Result<(), RuntimeError> {
        if self.shut_down {
            return Err(RuntimeError::InvalidState {
                message: "runtime is shut down".to_owned(),
            });
        }
        manifest.validate_fields()?;
        manifest.validate_api_compatibility()?;
        if self.plugins.contains_key(&manifest.id) {
            return Err(RuntimeError::DuplicatePlugin {
                id: manifest.id.clone(),
            });
        }
        let context = HostContext::new(manifest.id.clone(), &self.shared);
        let api = HostContext::api_for(&context);
        let host = Box::new(PluginHost::new(context, api));
        let id = manifest.id.clone();
        self.plugin_order.push(id.clone());
        self.plugins.insert(
            id,
            PluginRecord::new(manifest, PluginSource::Host(plugin), host, false),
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

    pub(super) fn activate_recursive(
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
        let status = {
            let Some(record) = self.plugins.get(plugin_id) else {
                stack.pop();
                return Err(RuntimeError::UnknownPlugin {
                    id: plugin_id.to_owned(),
                });
            };
            match &record.source {
                PluginSource::Dynamic(loader) => {
                    let Some(activate) = loader.descriptor().descriptor.activate else {
                        stack.pop();
                        return Err(RuntimeError::invalid_descriptor(
                            Some(plugin_id),
                            "activate",
                            "activate function pointer must not be null",
                        ));
                    };
                    let host_pointer = &record.host.api as *const ManjaHostApiV1;
                    // SAFETY: plugin descriptor was validated; host API lives in
                    // a boxed allocation for the plugin lifetime.
                    unsafe { activate(host_pointer) }
                }
                PluginSource::Host(plugin) => {
                    let plugin = Arc::clone(plugin);
                    let host = HostApi::new(&record.host.api);
                    let status = plugin.activate(&host);
                    host.destroy();
                    status
                }
            }
        };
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

    pub(super) fn collect_order(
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
        let failure_status = match self.plugins.get(plugin_id).map(|entry| &entry.source) {
            Some(PluginSource::Dynamic(loader)) => loader
                .descriptor()
                .descriptor
                .deactivate
                .and_then(|function| {
                    // SAFETY: plugin descriptor was validated and plugin libs stay loaded.
                    let status = unsafe { function() };
                    if status == ManjaStatus::OK {
                        None
                    } else {
                        Some(status)
                    }
                }),
            Some(PluginSource::Host(plugin)) => {
                let status = plugin.deactivate();
                if status == ManjaStatus::OK {
                    None
                } else {
                    Some(status)
                }
            }
            None => None,
        };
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
    /// language, syntax-service, and document-service registrations.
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
