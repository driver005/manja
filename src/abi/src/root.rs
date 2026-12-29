//! Plugin gate: one root table per `.so`, negotiated at load time.
//!
//! Loading order: the host calls `manja_plugin_root_v1` with its own ABI
//! version and layout hash; the plugin rejects the handshake unless both
//! match. The returned [`PluginRootV1`] carries metadata, lifecycle
//! functions, and one [`PluginAspectV1`] entry per implemented aspect.

use std::ffi::c_void;
use std::sync::Arc;

use crate::ops::runner::{error_status, ok_status};
use crate::{HostOpsV1, Status, StatusCode, Str, Value};

include!(concat!(env!("OUT_DIR"), "/layout.rs"));

/// Plugin lifecycle: create one instance from host ops + config.
pub type CreateFn = Option<
    unsafe extern "C" fn(
        host: *const HostOpsV1,
        config: *const Value,
        out_instance: *mut *mut c_void,
        status: *mut Status,
    ),
>;

/// Plugin lifecycle: destroy an instance created by a [`CreateFn`].
pub type DestroyFn = Option<unsafe extern "C" fn(instance: *mut c_void)>;

/// Host → plugin greeting: required version plus layout fingerprint.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginHelloV1 {
    pub struct_size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub layout_hash: u64,
}

/// Static plugin metadata, readable before any instance is created.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginInfoV1 {
    pub name: Str,
    pub version: Str,
    pub description: Str,
    pub config_schema: Str,
}

/// Aspect identifiers. Discriminants are part of the ABI; append only.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginAspect {
    Model = 1,
    Embedding = 2,
    Tool = 3,
    Memory = 4,
    Context = 5,
    Channel = 6,
    Policy = 7,
    Strategy = 8,
    Observer = 9,
    Workspace = 10,
    Executor = 11,
    Knowledge = 12,
    Subagent = 13,
    Session = 14,
    Turn = 15,
}

/// One aspect exported by a plugin, pointing at its ops table.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginAspectV1 {
    pub struct_size: u32,
    pub aspect: PluginAspect,
    pub ops_major: u16,
    pub ops_minor: u16,
    pub ops: *const c_void,
}

/// Per-plugin root: metadata, lifecycle, and the aspect table.
///
/// Returned by the gate symbol. Layout is pinned by [`LAYOUT_HASH`]; fields
/// are append-only and any change bumps the hash.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginRootV1 {
    pub struct_size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub layout_hash: u64,
    pub info: PluginInfoV1,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub aspects: *const PluginAspectV1,
    pub aspects_len: usize,
}

type GateFn =
    unsafe extern "C" fn(hello: *const PluginHelloV1, status: *mut Status) -> *const PluginRootV1;

const GATE_SYMBOL: &[u8] = b"manja_plugin_root_v1\0";

/// Why a plugin failed to load.
#[derive(Debug)]
pub enum LoadError {
    /// The shared object could not be opened.
    Open(libloading::Error),
    /// The gate symbol is absent.
    MissingSymbol(&'static str),
    /// The plugin rejected the version/layout handshake.
    Rejected(Status),
    /// Root layout hash differs from the host's.
    LayoutMismatch { host: u64, plugin: u64 },
    /// The root table failed structural validation.
    InvalidRoot(&'static str),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Open(error) => write!(f, "open plugin: {error}"),
            LoadError::MissingSymbol(symbol) => write!(f, "missing symbol {symbol}"),
            LoadError::Rejected(status) => write!(f, "plugin rejected handshake: {status:?}"),
            LoadError::LayoutMismatch { host, plugin } => write!(
                f,
                "layout hash mismatch: host {host:#018x}, plugin {plugin:#018x}"
            ),
            LoadError::InvalidRoot(why) => write!(f, "invalid root table: {why}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Open(error) => Some(error),
            _ => None,
        }
    }
}

/// Owned library handle plus the validated root table it points into.
///
/// Kept behind an `Arc` so [`PluginInstance`] can outlive the handle it was
/// created from without outliving the loaded code.
struct LoadedRoot {
    /// Keeps the mapped library alive; never read directly.
    _library: libloading::Library,
    root: *const PluginRootV1,
}

// The root pointer targets immutable static data inside the loaded library;
// `libloading::Library` is itself `Send + Sync` on supported platforms.
unsafe impl Send for LoadedRoot {}
unsafe impl Sync for LoadedRoot {}

/// A loaded plugin: gate handshake completed, root table validated.
pub struct PluginLibrary {
    inner: Arc<LoadedRoot>,
}

/// A live plugin instance. Destroyed on drop; keeps its library loaded.
pub struct PluginInstance {
    inner: Arc<LoadedRoot>,
    instance: *mut c_void,
}

// The instance originates from a `T: Send` value (enforced by the macro-
// generated `create`), so moving it between threads is sound. It is not
// `Sync`: concurrent calls into the instance are the plugin's concern.
unsafe impl Send for PluginInstance {}

impl PluginLibrary {
    /// Open `path`, resolve the gate symbol, and complete the handshake.
    ///
    /// Rejects plugins with a mismatched ABI major or layout hash before any
    /// aspect table is touched.
    ///
    /// # Safety
    /// The library runs native code of unknown provenance; treat `path` like
    /// any other executable dependency.
    pub unsafe fn load<P: AsRef<std::path::Path>>(path: P) -> Result<Self, LoadError> {
        let library =
            unsafe { libloading::Library::new(path.as_ref()) }.map_err(LoadError::Open)?;
        let gate = unsafe { library.get::<GateFn>(GATE_SYMBOL) }
            .map_err(|_| LoadError::MissingSymbol("manja_plugin_root_v1"))?;

        let hello = PluginHelloV1 {
            struct_size: std::mem::size_of::<PluginHelloV1>() as u32,
            abi_major: 1,
            abi_minor: 0,
            layout_hash: LAYOUT_HASH,
        };
        let mut status = ok_status();
        let root = unsafe { gate(&hello, &mut status) };
        drop(gate);

        if root.is_null() || status.code != StatusCode::Ok {
            return Err(LoadError::Rejected(status));
        }
        let root_ref =
            unsafe { root.as_ref() }.ok_or(LoadError::InvalidRoot("null root pointer"))?;

        if root_ref.struct_size as usize != std::mem::size_of::<PluginRootV1>()
            || root_ref.abi_major != 1
        {
            return Err(LoadError::InvalidRoot("root header mismatch"));
        }
        if root_ref.layout_hash != LAYOUT_HASH {
            return Err(LoadError::LayoutMismatch {
                host: LAYOUT_HASH,
                plugin: root_ref.layout_hash,
            });
        }
        if root_ref.create.is_none() || root_ref.destroy.is_none() {
            return Err(LoadError::InvalidRoot("missing lifecycle functions"));
        }
        if root_ref.aspects.is_null() && root_ref.aspects_len > 0 {
            return Err(LoadError::InvalidRoot("null aspects pointer"));
        }
        if root_ref.aspects_len > 0 {
            let aspects =
                unsafe { std::slice::from_raw_parts(root_ref.aspects, root_ref.aspects_len) };
            for aspect in aspects {
                if aspect.struct_size as usize != std::mem::size_of::<PluginAspectV1>()
                    || aspect.ops.is_null()
                {
                    return Err(LoadError::InvalidRoot("invalid aspect entry"));
                }
            }
        }

        Ok(Self {
            inner: Arc::new(LoadedRoot {
                _library: library,
                root,
            }),
        })
    }

    /// Static metadata: name, version, description, config schema.
    pub fn info(&self) -> PluginInfoV1 {
        // SAFETY: validated non-null at load; kept alive by `inner`.
        unsafe { (*self.inner.root).info }
    }

    /// Aspect tables exported by this plugin, in declaration order.
    pub fn aspects(&self) -> &[PluginAspectV1] {
        // SAFETY: validated at load; slice lives as long as `self`.
        unsafe {
            let root = &*self.inner.root;
            if root.aspects.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(root.aspects, root.aspects_len)
            }
        }
    }

    /// Create a plugin instance (runs the plugin's `init`).
    pub fn create(&self, host: &HostOpsV1, config: &Value) -> Result<PluginInstance, Status> {
        // SAFETY: validated non-null at load; kept alive by `inner`.
        let root = unsafe { &*self.inner.root };
        let instance = unsafe { crate::ops::runner::create(root.create, host, config) }?;
        Ok(PluginInstance {
            inner: Arc::clone(&self.inner),
            instance,
        })
    }
}

impl PluginInstance {
    fn aspect(&self, want: PluginAspect) -> Result<&crate::PluginAspectV1, Status> {
        // SAFETY: root and aspects validated at load; `inner` keeps them alive.
        let aspects = unsafe {
            let root = &*self.inner.root;
            if root.aspects.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(root.aspects, root.aspects_len)
            }
        };
        let found = aspects
            .iter()
            .find(|aspect| aspect.aspect == want)
            .ok_or_else(|| error_status(StatusCode::NotFound))?;
        if found.ops.is_null() {
            return Err(error_status(StatusCode::Unsupported));
        }
        Ok(found)
    }

    pub fn model(&self) -> Result<crate::ModelRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Model)?;
        unsafe { crate::ModelRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn embedding(&self) -> Result<crate::EmbeddingRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Embedding)?;
        unsafe { crate::EmbeddingRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn tool(&self) -> Result<crate::ToolRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Tool)?;
        unsafe { crate::ToolRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn memory(&self) -> Result<crate::MemoryRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Memory)?;
        unsafe { crate::MemoryRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn context(&self) -> Result<crate::ContextRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Context)?;
        unsafe { crate::ContextRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn channel(&self) -> Result<crate::ChannelRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Channel)?;
        unsafe { crate::ChannelRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn policy(&self) -> Result<crate::PolicyRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Policy)?;
        unsafe { crate::PolicyRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn strategy(&self) -> Result<crate::StrategyRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Strategy)?;
        unsafe { crate::StrategyRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn observer(&self) -> Result<crate::ObserverRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Observer)?;
        unsafe { crate::ObserverRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn workspace(&self) -> Result<crate::WorkspaceRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Workspace)?;
        unsafe { crate::WorkspaceRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn executor(&self) -> Result<crate::ExecutorRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Executor)?;
        unsafe { crate::ExecutorRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn knowledge(&self) -> Result<crate::KnowledgeRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Knowledge)?;
        unsafe { crate::KnowledgeRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn subagent(&self) -> Result<crate::SubagentRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Subagent)?;
        unsafe { crate::SubagentRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn session(&self) -> Result<crate::SessionRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Session)?;
        unsafe { crate::SessionRunner::from_raw(aspect.ops.cast(), self.instance) }
    }

    pub fn turn(&self) -> Result<crate::TurnRunner<'_>, Status> {
        let aspect = self.aspect(PluginAspect::Turn)?;
        unsafe { crate::TurnRunner::from_raw(aspect.ops.cast(), self.instance) }
    }
}

impl Drop for PluginInstance {
    fn drop(&mut self) {
        // SAFETY: root validated at load; `inner` guarantees the library is
        // still mapped while `destroy` runs.
        let root = unsafe { &*self.inner.root };
        unsafe { crate::ops::runner::destroy(root.destroy, self.instance) };
    }
}
