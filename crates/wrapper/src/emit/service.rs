//! Generic plugin service handle emitter.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::error::GeneratorError;
use crate::schema::Schema;
use crate::support::RustSupport;

/// Renders `crates/abi/src/service.rs`.
pub struct ServiceEmitter<'a> {
    schema: &'a Schema,
}

impl<'a> ServiceEmitter<'a> {
    /// Creates a service-handle emitter.
    #[must_use]
    pub fn new(schema: &'a Schema) -> Self {
        Self { schema }
    }

    /// Consumes the emitter; it only borrows the schema and owns no external resources.
    #[allow(dead_code)]
    pub fn destroy(self) {}

    /// Renders the complete deterministic generic service handle module.
    pub fn render(&self) -> Result<Vec<(String, String)>, GeneratorError> {
        let path = self.schema.outputs.rust_service();
        let tokens = self.emit_module();
        let module = RustSupport::finish_with_comments(
            tokens,
            &[
                (
                    "let vtable = unsafe",
                    "SAFETY: the entry source keeps the host API/context alive; the pointer is\nvalid after the type_id match and was validated at registration.",
                ),
                (
                    "match unsafe { vtable.compute",
                    "SAFETY: the active entry keeps the vtable callbacks and host API/context\nalive for the duration of this call.",
                ),
            ],
        )?;
        Ok(vec![(path, module)])
    }

    fn emit_module(&self) -> TokenStream {
        let service = format_ident!("PluginService");
        let entry_source_doc = RustSupport::doc(
            "Type-erased access to a registered service entry owned by the host runtime.",
        );
        let entry_source_trait = RustSupport::doc(
            "Object-safe view of a registered service entry used by generic service handles.",
        );
        let plugin_id_doc = RustSupport::doc("Plugin identifier that registered the service.");
        let is_active_doc = RustSupport::doc("Whether the owning plugin is still active.");
        let host_api_doc = RustSupport::doc("Host API pointer for the owning plugin entry.");
        let vtable_ptr_doc = RustSupport::doc(
            "Returns a pointer to the concrete vtable value when it matches `type_id`.",
        );
        let error_factory_doc =
            RustSupport::doc("Maps generic service handle errors onto host-specific error types.");
        let service_inactive_doc =
            RustSupport::doc("Builds the error returned when the owning plugin is inactive.");
        let service_type_mismatch_doc =
            RustSupport::doc("Builds the error returned when the vtable type does not match.");
        let service_status_doc =
            RustSupport::doc("Builds the error for one failed service compute status code.");
        let handle_doc = RustSupport::doc(
            "Cloneable handle to one typed plugin service vtable owned by a service entry source.",
        );
        let new_doc = RustSupport::doc("Wraps a service entry source in a typed service handle.");
        let destroy_doc =
            RustSupport::doc("Consumes the handle and releases its service reference.");
        let handle_plugin_id_doc =
            RustSupport::doc("Plugin identifier that registered the service.");
        let available_doc = RustSupport::doc("Whether the owning plugin is still active.");
        let compute_doc = RustSupport::doc(
            "Dispatches one typed service call through the validated generic vtable.",
        );
        quote! {
            use std::any::TypeId;
            use std::marker::PhantomData;
            use std::sync::Arc;
            use crate::*;

            #entry_source_doc
            #entry_source_trait
            pub trait ServiceEntrySource: Send + Sync {
                #plugin_id_doc
                fn plugin_id(&self) -> &str;
                #is_active_doc
                fn is_active(&self) -> bool;
                #host_api_doc
                fn host_api(&self) -> *const ManjaHostApiV1;
                #vtable_ptr_doc
                fn vtable_ptr(&self, type_id: TypeId) -> Option<*const ()>;
            }

            #error_factory_doc
            pub trait ServiceErrorFactory: Sized {
                #service_inactive_doc
                fn service_inactive() -> Self;
                #service_type_mismatch_doc
                fn service_type_mismatch() -> Self;
                #service_status_doc
                fn service_status(plugin_id: &str, status: i32) -> Self;
            }

            #handle_doc
            pub struct #service<S: ServiceVtable + 'static, E: ServiceErrorFactory> {
                entry: Arc<dyn ServiceEntrySource>,
                _vtable: PhantomData<fn() -> S>,
                _error: PhantomData<fn() -> E>,
            }

            impl<S: ServiceVtable + 'static, E: ServiceErrorFactory> Clone for #service<S, E> {
                fn clone(&self) -> Self {
                    Self {
                        entry: Arc::clone(&self.entry),
                        _vtable: PhantomData,
                        _error: PhantomData,
                    }
                }
            }

            impl<S: ServiceVtable + 'static, E: ServiceErrorFactory> #service<S, E> {
                #new_doc
                #[must_use]
                pub fn new(entry: Arc<dyn ServiceEntrySource>) -> Self {
                    Self {
                        entry,
                        _vtable: PhantomData,
                        _error: PhantomData,
                    }
                }

                #destroy_doc
                pub fn destroy(self) {
                    let Self { entry, _vtable, _error } = self;
                    drop(entry);
                }

                #handle_plugin_id_doc
                #[must_use]
                pub fn plugin_id(&self) -> &str {
                    self.entry.plugin_id()
                }

                #available_doc
                #[must_use]
                pub fn is_available(&self) -> bool {
                    self.entry.is_active()
                }

                #compute_doc
                pub fn compute(&self, call: S::Call) -> Result<S::Reply, E> {
                    if !self.entry.is_active() {
                        return Err(E::service_inactive());
                    }
                    let Some(vtable) = self.entry.vtable_ptr(TypeId::of::<S>()) else {
                        return Err(E::service_type_mismatch());
                    };
                    let vtable = unsafe { &*vtable.cast::<S>() };
                    match unsafe { vtable.compute(self.entry.host_api(), call) } {
                        Ok(reply) => Ok(reply),
                        Err(status) => Err(E::service_status(self.entry.plugin_id(), status)),
                    }
                }
            }
        }
    }
}
