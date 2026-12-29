use super::*;
use abi::{
    HostGlue, HostHandler, ManjaDocumentServiceV1, ManjaLanguageDescriptorV1, ManjaSyntaxServiceV1,
};

static TEST_LOCK: Mutex<()> = Mutex::new(());

struct MiniHost {
    service: Mutex<Option<ManjaSyntaxServiceV1>>,
    find_calls: Mutex<usize>,
}

impl Default for MiniHost {
    fn default() -> Self {
        Self {
            service: Mutex::new(None),
            find_calls: Mutex::new(0),
        }
    }
}

impl MiniHost {
    fn registered_service(&self) -> Option<ManjaSyntaxServiceV1> {
        *self
            .service
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    unsafe extern "C" fn emit_ok(
        _user_data: *mut c_void,
        _spans: *const ManjaHighlightSpanV1,
        _span_count: usize,
        _names: *const ManjaString,
        _name_count: usize,
    ) -> i32 {
        ManjaStatus::OK
    }
}

impl HostHandler for MiniHost {
    fn log(&self, _level: i32, _message: ManjaString) {}

    fn register_language(&self, _language: *const ManjaLanguageDescriptorV1) -> i32 {
        ManjaStatus::OK
    }

    fn register_syntax_service(&self, service: *const ManjaSyntaxServiceV1) -> i32 {
        if service.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: checked non-null above and the host copies during activation.
        let copied = unsafe { *service };
        *self
            .service
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(copied);
        ManjaStatus::OK
    }

    fn register_document_service(&self, _service: *const ManjaDocumentServiceV1) -> i32 {
        ManjaStatus::OK
    }

    fn find_language(
        &self,
        _language_id: ManjaString,
        out_language: *mut *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        if out_language.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        *self
            .find_calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) += 1;
        // SAFETY: checked non-null above.
        unsafe {
            out_language.write(std::ptr::null());
        }
        ManjaStatus::NOT_FOUND
    }

    fn document_length(&self, _document: u64, _version: u64, out_length: *mut u64) -> i32 {
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: checked non-null above.
        unsafe {
            out_length.write(0);
        }
        ManjaStatus::NOT_FOUND
    }

    fn document_read(
        &self,
        _document: u64,
        _version: u64,
        _offset: u64,
        _buffer: *mut u8,
        _capacity: usize,
        _out_written: *mut usize,
    ) -> i32 {
        ManjaStatus::NOT_FOUND
    }
}

#[test]
fn non_global_handler_instance_is_rejected_without_ub() {
    let mut foreign = PluginCore {
        state: Mutex::new(CoreState {
            active_host: None,
            sessions: HashMap::new(),
            next_session: 1,
        }),
    };
    assert!(!foreign.is_service_instance());
    assert!(PluginCore::global().is_service_instance());
    assert!(std::ptr::eq(PluginCore::global(), PluginCore::global()));
    let instance = (&mut foreign as *mut PluginCore).cast::<c_void>();
    // SAFETY: `foreign` is live, aligned, and not moved for this test.
    let service = unsafe { SyntaxServiceGlue::<PluginCore>::build(instance) };
    let mut session = 99u64;
    // SAFETY: `service.instance` points to the live `foreign` core above.
    let status = unsafe {
        (service.create_session.expect("create_session callback"))(
            service.instance,
            std::ptr::null(),
            ManjaString::empty(),
            1,
            1,
            &mut session,
        )
    };
    assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
    assert_eq!(session, 0);
    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
    };
    // SAFETY: `service.instance` points to the live `foreign` core above.
    let status = unsafe {
        (service.apply_edit.expect("apply_edit callback"))(service.instance, 1, 1, &delta)
    };
    assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
    let sink = ManjaHighlightSinkV1 {
        struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
        user_data: std::ptr::null_mut(),
        emit: None,
    };
    // SAFETY: `service.instance` points to the live `foreign` core above.
    let status = unsafe {
        (service.highlight.expect("highlight callback"))(
            service.instance,
            1,
            1,
            1,
            ManjaByteRange::new(0, 1),
            &sink,
        )
    };
    assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
    // SAFETY: `service.instance` points to the live `foreign` core above.
    unsafe {
        (service.destroy_session.expect("destroy_session callback"))(service.instance, 1);
    }
    assert!(
        foreign
            .state
            .lock()
            .expect("state lock")
            .sessions
            .is_empty()
    );
}

#[test]
fn plugin_core_lock_state_recovers_from_poisoning() {
    let foreign = PluginCore {
        state: Mutex::new(CoreState {
            active_host: None,
            sessions: HashMap::new(),
            next_session: 7,
        }),
    };
    let result = catch_unwind(AssertUnwindSafe(|| {
        let _guard = foreign.lock_state();
        panic!("poison state mutex");
    }));
    assert!(result.is_err());
    assert!(foreign.state.lock().is_err());
    let guard = foreign.lock_state();
    assert_eq!(guard.next_session, 7);
    assert!(guard.active_host.is_none());
    assert!(guard.sessions.is_empty());
}

#[test]
fn syntax_plugin_guard_and_static_string_helpers() {
    assert_eq!(SyntaxPlugin::guard(|| 42), 42);
    assert_eq!(
        SyntaxPlugin::guard(|| panic!("contained panic")),
        ManjaStatus::INTERNAL
    );
    let value = SyntaxPlugin::static_string("abc");
    assert_eq!(value.to_str(), Some("abc"));
    assert_eq!(value.len, 3);
    assert_eq!(SyntaxPlugin::static_string("").to_str(), Some(""));
    let descriptor = SyntaxPlugin::descriptor();
    assert_eq!(
        descriptor.struct_size as usize,
        size_of::<ManjaPluginDescriptorV1>()
    );
    assert_eq!(descriptor.plugin_id.to_str(), Some(SyntaxPlugin::ID));
    assert_eq!(descriptor.abi_major, PluginAbi::MAJOR);
    assert!(descriptor.activate.is_some());
    assert!(descriptor.deactivate.is_some());
    assert!(std::ptr::eq(descriptor, SyntaxPlugin::descriptor()));
}

#[test]
fn activation_lifecycle_and_service_error_paths() {
    let _lock = TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // SAFETY: deactivate takes no pointers; ensure a clean starting state.
    assert_eq!(unsafe { SyntaxPlugin::deactivate() }, ManjaStatus::OK);

    let mut host = Box::new(MiniHost::default());
    let host_pointer: *mut MiniHost = &mut *host;
    // SAFETY: host lives until after the API is no longer used.
    let api = unsafe { HostGlue::with_handler(host_pointer) };
    assert_eq!(unsafe { SyntaxPlugin::activate(&api) }, ManjaStatus::OK);
    assert_eq!(
        unsafe { SyntaxPlugin::activate(&api) },
        ManjaStatus::ALREADY_EXISTS
    );
    let service = host.registered_service().expect("registered service");
    assert_eq!(
        service.struct_size as usize,
        size_of::<ManjaSyntaxServiceV1>()
    );
    assert_eq!(service.abi_major, PluginAbi::MAJOR);
    assert_eq!(service.abi_minor, PluginAbi::MINOR);
    assert!(!service.instance.is_null());
    assert!(service.create_session.is_some());
    assert!(service.apply_edit.is_some());
    assert!(service.highlight.is_some());
    assert!(service.destroy_session.is_some());
    assert!(PluginCore::global().active_host().is_some());

    let create = service.create_session.expect("create_session callback");
    let apply = service.apply_edit.expect("apply_edit callback");
    let highlight = service.highlight.expect("highlight callback");
    let destroy = service.destroy_session.expect("destroy_session callback");
    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
    };
    let sink = ManjaHighlightSinkV1 {
        struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
        user_data: std::ptr::null_mut(),
        emit: Some(MiniHost::emit_ok),
    };
    let mut session = 9u64;

    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &api,
                ManjaString::from_text("missing"),
                1,
                1,
                std::ptr::null_mut(),
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &api,
                ManjaString::from_text("missing"),
                1,
                1,
                &mut session,
            )
        },
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(session, 0);
    assert_eq!(*host.find_calls.lock().expect("find calls"), 1);

    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe { apply(service.instance, 1, 1, std::ptr::null()) },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe { apply(service.instance, 1, 1, &delta) },
        ManjaStatus::NOT_FOUND
    );
    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe {
            highlight(
                service.instance,
                1,
                1,
                1,
                ManjaByteRange::new(0, 1),
                std::ptr::null(),
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe { highlight(service.instance, 1, 1, 1, ManjaByteRange::new(0, 1), &sink,) },
        ManjaStatus::NOT_FOUND
    );
    // SAFETY: all pointers reference live test values for these calls.
    // SAFETY: all pointers reference live test values for these calls.
    unsafe { destroy(service.instance, 999) };

    // SAFETY: deactivate takes no pointers.
    assert_eq!(unsafe { SyntaxPlugin::deactivate() }, ManjaStatus::OK);
    assert!(PluginCore::global().active_host().is_none());
    // SAFETY: repeated deactivate is idempotent.
    assert_eq!(unsafe { SyntaxPlugin::deactivate() }, ManjaStatus::OK);

    session = 77;
    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &api,
                ManjaString::from_text("missing"),
                1,
                1,
                &mut session,
            )
        },
        ManjaStatus::INVALID_STATE
    );
    assert_eq!(session, 0);
    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe { apply(service.instance, 1, 1, &delta) },
        ManjaStatus::INVALID_STATE
    );
    // SAFETY: all pointers reference live test values for these calls.
    assert_eq!(
        unsafe { highlight(service.instance, 1, 1, 1, ManjaByteRange::new(0, 1), &sink,) },
        ManjaStatus::INVALID_STATE
    );
}
