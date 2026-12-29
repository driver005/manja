use std::mem::size_of;
use std::ptr;
use std::sync::atomic::Ordering;

use abi::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHostApiV1, ManjaLanguageCatalogV1,
    ManjaStatus, ManjaSyntaxServiceV1, PluginAbi, SyntaxServiceGlue,
};
use syntax::SyntaxPlugin;

mod fixture;
mod glue;
mod guard;
mod host;
mod shared;
mod sink;
mod types;

use fixture::LanguageFixture;
use glue::GlueTestHandler;
use guard::{ActiveGuard, FFI_LOCK};
use host::MockHost;
use sink::SinkState;

#[test]
fn generated_service_glue_dispatches_and_contains_test_handler_panics() {
    let host = ManjaHostApiV1 {
        struct_size: size_of::<ManjaHostApiV1>() as u32,
        abi_major: PluginAbi::MAJOR,
        abi_minor: PluginAbi::MINOR,
        host: ptr::null_mut(),
        log: None,
        register_syntax_service: None,
        document_length: None,
        document_read: None,
        register_document_service: None,
        register_language_service: None,
    };
    let catalog = ManjaLanguageCatalogV1 {
        primary: ptr::null(),
        languages: ptr::null(),
        language_count: 0,
    };
    let mut handler = GlueTestHandler::new();
    // SAFETY: handler lives for the duration of the test and is not moved.
    let service =
        unsafe { SyntaxServiceGlue::<GlueTestHandler>::with_handler(handler.handler_pointer()) };
    assert_eq!(
        service.struct_size as usize,
        size_of::<ManjaSyntaxServiceV1>()
    );
    assert_eq!(service.abi_major, PluginAbi::MAJOR);
    assert_eq!(service.abi_minor, PluginAbi::MINOR);

    let create = service.create_session.expect("create_session callback");
    let mut session = 0;
    // SAFETY: all pointers reference live test values for this call.
    let status = unsafe { create(service.instance, &host, &catalog, 1, 1, &mut session) };
    assert_eq!(status, ManjaStatus::OK);
    assert_eq!(session, 7);

    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
    };
    // SAFETY: service instance is live and delta is borrowed for this call.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(service.instance, session, 1, &delta)
        },
        ManjaStatus::OK
    );
    let sink = ManjaHighlightSinkV1 {
        struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
        user_data: ptr::null_mut(),
        emit: None,
    };
    // SAFETY: service instance is live and sink is borrowed for this call.
    assert_eq!(
        unsafe {
            (service.highlight.expect("highlight callback"))(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 4),
                &sink,
            )
        },
        ManjaStatus::OK
    );
    let destroy = service.destroy_session.expect("destroy_session callback");
    // SAFETY: service instance is live and session belongs to the handler.
    unsafe { destroy(service.instance, session) };
    assert_eq!(handler.create_calls.load(Ordering::SeqCst), 1);
    assert_eq!(handler.apply_calls.load(Ordering::SeqCst), 1);
    assert_eq!(handler.highlight_calls.load(Ordering::SeqCst), 1);
    assert_eq!(handler.destroy_calls.load(Ordering::SeqCst), 1);

    handler.panic_create.store(true, Ordering::SeqCst);
    handler.panic_apply.store(true, Ordering::SeqCst);
    handler.panic_highlight.store(true, Ordering::SeqCst);
    handler.panic_destroy.store(true, Ordering::SeqCst);
    // SAFETY: all pointers reference live test values for this call.
    assert_eq!(
        unsafe { create(service.instance, &host, &catalog, 1, 1, &mut session,) },
        ManjaStatus::INTERNAL
    );
    // SAFETY: service instance is live and delta is borrowed for this call.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(service.instance, session, 1, &delta)
        },
        ManjaStatus::INTERNAL
    );
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    // SAFETY: service instance is live and sink is borrowed for this call.
    assert_eq!(
        unsafe {
            (service.highlight.expect("highlight callback"))(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 4),
                &sink,
            )
        },
        ManjaStatus::INTERNAL
    );
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: service instance is live and destroy panics are caught.
        unsafe { destroy(service.instance, session) };
    }));
    assert!(result.is_ok());

    // Null context is rejected by the generated trampolines before dispatch.
    // SAFETY: null context pointers are invalid arguments.
    assert_eq!(
        unsafe { create(ptr::null_mut(), &host, &catalog, 1, 1, &mut session,) },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null context pointer is an invalid argument.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(ptr::null_mut(), session, 1, &delta)
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null context pointer is an invalid argument.
    assert_eq!(
        unsafe {
            (service.highlight.expect("highlight callback"))(
                ptr::null_mut(),
                session,
                1,
                1,
                ManjaByteRange::new(0, 4),
                &sink,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null context pointer is ignored by the void callback.
    unsafe { destroy(ptr::null_mut(), session) };
}

#[test]
fn activation_registers_service_and_deactivate_clears_sessions() {
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, "fn main() {}\n");
    let guard = ActiveGuard::acquire(&host);
    let service = host.service();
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

    let api = host.api_full();
    // SAFETY: mock API is valid for the call.
    assert_eq!(
        unsafe {
            (SyntaxPlugin::descriptor()
                .activate
                .expect("activate callback"))(&api)
        },
        ManjaStatus::ALREADY_EXISTS
    );

    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    assert_ne!(session, 0);

    let deactivate = SyntaxPlugin::descriptor()
        .deactivate
        .expect("deactivate callback");
    // SAFETY: deactivate takes no pointers.
    assert_eq!(unsafe { deactivate() }, ManjaStatus::OK);
    // SAFETY: repeated deactivate is idempotent.
    assert_eq!(unsafe { deactivate() }, ManjaStatus::OK);

    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
    };
    assert_eq!(
        host.apply_edit(&service, session, 1, &delta),
        ManjaStatus::INVALID_STATE
    );
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::INVALID_STATE
    );
    let mut fresh = 77u64;
    let catalog = host.catalog("rust");
    // SAFETY: pointers are valid for this call.
    let status = unsafe {
        (service.create_session.expect("create_session callback"))(
            service.instance,
            &api,
            &catalog.catalog,
            1,
            1,
            &mut fresh,
        )
    };
    assert_eq!(status, ManjaStatus::INVALID_STATE);
    assert_eq!(fresh, 0);

    // Reactivation after deactivation works and registers a fresh vtable.
    // SAFETY: mock API is valid for the call.
    assert_eq!(
        unsafe {
            (SyntaxPlugin::descriptor()
                .activate
                .expect("activate callback"))(&api)
        },
        ManjaStatus::OK
    );
    let new_service = host.service();
    let (status, new_session) = host.create_session(&new_service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    assert_ne!(new_session, 0);
    host.destroy_session(&new_service, new_session);
    drop(guard);
}

#[test]
fn activation_register_failure_rolls_back_state() {
    let host = MockHost::new(Vec::new());
    let lock = FFI_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let api = host.api_full();
    let activate = SyntaxPlugin::descriptor()
        .activate
        .expect("activate callback");
    // SAFETY: deactivate takes no pointers; clear any prior state.
    assert_eq!(
        unsafe { SyntaxPlugin::descriptor().deactivate.expect("deactivate")() },
        ManjaStatus::OK
    );

    host.shared.lock_state().register_service_status = Some(99);
    // SAFETY: mock API is valid for the call.
    assert_eq!(unsafe { activate(&api) }, ManjaStatus::INTERNAL);
    assert!(host.registered_service().is_none());

    host.shared.lock_state().register_service_status = Some(ManjaStatus::UNSUPPORTED);
    // SAFETY: mock API is valid for the call.
    assert_eq!(unsafe { activate(&api) }, ManjaStatus::UNSUPPORTED);
    assert!(host.registered_service().is_none());

    host.shared.lock_state().register_service_status = None;
    // SAFETY: mock API is valid for the call.
    assert_eq!(unsafe { activate(&api) }, ManjaStatus::OK);
    assert!(host.registered_service().is_some());
    // SAFETY: deactivate takes no pointers.
    assert_eq!(
        unsafe { SyntaxPlugin::descriptor().deactivate.expect("deactivate")() },
        ManjaStatus::OK
    );
    drop(lock);
}

#[test]
fn empty_highlight_query_emits_empty_batch() {
    let host = MockHost::new(vec![LanguageFixture::new(
        "empty",
        "",
        "",
        "",
        "",
        Some(LanguageFixture::rust_grammar),
    )]);
    host.set_document(1, 1, "fn main() {}\n");
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "empty", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 13), &sink);
    assert_eq!(status, ManjaStatus::OK);
    assert_eq!(captured.emit_calls, 1);
    assert!(captured.spans.is_empty());
    assert!(captured.names.is_empty());
    host.destroy_session(&service, session);
}

#[test]
fn create_and_highlight_rust_source() {
    let source = "fn main() {\n    let message = \"hello\";\n}\n";
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);

    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert_eq!(captured.emit_calls, 1);
    assert!(!captured.spans.is_empty());
    assert!(!captured.names.is_empty());
    assert!(
        captured
            .spans
            .iter()
            .all(|span| span.start_byte < span.end_byte)
    );
    assert!(captured.spans.iter().all(|span| span.flags == 0));
    assert!(
        captured
            .spans
            .iter()
            .all(|span| (span.highlight_id as usize) < captured.names.len())
    );
    assert!(captured.has_span_named("keyword"));
    assert!(captured.has_span_named("string"));
    assert!(captured.has_name_containing("function"));
    host.destroy_session(&service, session);
}

#[test]
fn json_abi_14_grammar_highlights() {
    let language: tree_sitter::Language = tree_sitter_json::LANGUAGE.into();
    assert_eq!(language.abi_version(), 14);
    let source = "{\"name\": \"manja\", \"count\": 3, \"ok\": true}\n";
    let host = MockHost::new(vec![LanguageFixture::json()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "json", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(!captured.spans.is_empty());
    assert!(captured.has_span_named("string"));
    assert!(captured.has_span_named("number") || captured.has_name_containing("number"));
    host.destroy_session(&service, session);
}

#[test]
fn incremental_edit_and_fallback_reparse() {
    let source_v1 = "fn main() {\n    let value = 1;\n}\n";
    let insert_offset = source_v1.len() - 2;
    let inserted = "    let text = \"incremental\";\n";
    let source_v2 = format!(
        "{}{}{}",
        &source_v1[..insert_offset],
        inserted,
        &source_v1[insert_offset..]
    );
    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: insert_offset as u64,
        old_end_byte: insert_offset as u64,
        new_end_byte: (insert_offset + inserted.len()) as u64,
    };

    // Incremental path: both old and new versions are readable.
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source_v1);
    host.set_document(1, 2, &source_v2);
    {
        let _guard = ActiveGuard::acquire(&host);
        let service = host.service();
        let (status, session) = host.create_session(&service, "rust", 1, 1);
        assert_eq!(status, ManjaStatus::OK);
        let status = host.apply_edit(&service, session, 1, &delta);
        assert_eq!(status, ManjaStatus::OK);
        // Replaying the same version is stale and leaves the session intact.
        let stale = host.apply_edit(&service, session, 1, &delta);
        assert_eq!(stale, ManjaStatus::INVALID_ARGUMENT);
        let mut stale_captured = SinkState::default();
        let stale_sink = stale_captured.vtable();
        let stale_highlight = host.highlight(
            &service,
            session,
            1,
            1,
            ManjaByteRange::new(0, source_v1.len() as u64),
            &stale_sink,
        );
        assert_eq!(stale_highlight, ManjaStatus::INVALID_ARGUMENT);
        let mut captured = SinkState::default();
        let sink = captured.vtable();
        let status = host.highlight(
            &service,
            session,
            1,
            2,
            ManjaByteRange::new(0, source_v2.len() as u64),
            &sink,
        );
        assert_eq!(status, ManjaStatus::OK);
        assert!(captured.has_span_named("string"));
        host.destroy_session(&service, session);
    }

    // Fallback path: new version is not readable at apply_edit time, so the
    // session becomes dirty and reparses lazily on highlight.
    let fallback_host = MockHost::new(vec![LanguageFixture::rust()]);
    fallback_host.set_document(1, 1, source_v1);
    let _guard = ActiveGuard::acquire(&fallback_host);
    let service = fallback_host.service();
    let (status, session) = fallback_host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let status = fallback_host.apply_edit(&service, session, 1, &delta);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        fallback_host.highlight(
            &service,
            session,
            1,
            2,
            ManjaByteRange::new(0, source_v2.len() as u64),
            &sink,
        ),
        ManjaStatus::NOT_FOUND
    );
    fallback_host.set_document(1, 2, &source_v2);
    let status = fallback_host.highlight(
        &service,
        session,
        1,
        2,
        ManjaByteRange::new(0, source_v2.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(captured.has_span_named("string"));
    fallback_host.destroy_session(&service, session);
}

#[test]
fn visible_range_filtering() {
    let source = "fn first() -> i32 {\n    1\n}\n\nfn second() -> i32 {\n    2\n}\n";
    let split = source.find("fn second").expect("second function");
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);

    let mut full = SinkState::default();
    let full_sink = full.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &full_sink,
    );
    assert_eq!(status, ManjaStatus::OK);

    let mut visible = SinkState::default();
    let visible_sink = visible.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, split as u64),
        &visible_sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(!visible.spans.is_empty());
    assert!(
        visible
            .spans
            .iter()
            .all(|span| span.end_byte <= split as u64)
    );
    assert!(visible.spans.len() < full.spans.len());

    let mut empty = SinkState::default();
    let empty_sink = empty.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, 0),
        &empty_sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(empty.spans.is_empty());
    assert_eq!(empty.emit_calls, 1);

    let mut out_of_bounds = SinkState::default();
    let oob_sink = out_of_bounds.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64 + 1),
        &oob_sink,
    );
    assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
    host.destroy_session(&service, session);
}

#[test]
fn malformed_source_is_handled_without_panic() {
    let source = "fn main( {\n    let x = ;\n    ???\n";
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(!captured.spans.is_empty());
    assert!(captured.has_span_named("keyword"));
    host.destroy_session(&service, session);
}

#[test]
fn injection_resolves_and_caches_language() {
    let source = "# Title\n\n```rust\nfn injected() -> i32 {\n    42\n}\n```\n\n```rust\nfn second() {}\n```\n";
    let host = MockHost::new(vec![LanguageFixture::markdown(), LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "markdown", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    let content_start = source.find("fn injected").expect("injected code");
    let content_end = source[content_start..]
        .find("\n```")
        .map(|offset| content_start + offset)
        .expect("closing fence");
    assert!(captured.spans.iter().any(|span| {
        captured
            .names
            .get(span.highlight_id as usize)
            .is_some_and(|name| name.starts_with("keyword"))
            && span.start_byte >= content_start as u64
            && span.end_byte <= content_end as u64
    }));
    host.destroy_session(&service, session);
}

#[test]
fn injection_skips_unknown_or_invalid_language() {
    let source =
        "```nosuchlang\nfn x() {}\n```\n\n```badinj\nfn z() {}\n```\n\n```rust\nfn y() {}\n```\n";
    let mut invalid = LanguageFixture::new(
        "badinj",
        "",
        "",
        "",
        "",
        Some(LanguageFixture::rust_grammar),
    );
    invalid.descriptor.abi_major = PluginAbi::MAJOR + 1;
    let host = MockHost::new(vec![
        LanguageFixture::markdown(),
        LanguageFixture::rust(),
        invalid,
    ]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "markdown", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(captured.has_span_named("keyword"));
    host.destroy_session(&service, session);
}

#[test]
fn stale_unknown_language_and_invalid_descriptors() {
    let host = MockHost::new(vec![
        LanguageFixture::rust(),
        LanguageFixture::new(
            "badabidesc",
            "",
            "",
            "",
            "",
            Some(LanguageFixture::rust_grammar),
        )
        .with_grammar_abi(14),
        LanguageFixture::new(
            "badabi",
            "",
            "",
            "",
            "",
            Some(LanguageFixture::rust_grammar),
        )
        .with_descriptor_abi_major(2),
        LanguageFixture::new("nogrammar", "", "", "", "", None),
        LanguageFixture::new("nullgrammar", "", "", "", "", None).with_null_grammar(),
        LanguageFixture::new(
            "badquery",
            "(not_a_real_node) @broken",
            "",
            "",
            "",
            Some(LanguageFixture::rust_grammar),
        ),
        LanguageFixture::new(
            "badlocals",
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            "",
            "(not_a_real_node) @local.definition",
            "",
            Some(LanguageFixture::rust_grammar),
        ),
        LanguageFixture::new("tiny", "", "", "", "", Some(LanguageFixture::rust_grammar))
            .with_struct_size(4),
        LanguageFixture::new("badid", "", "", "", "", Some(LanguageFixture::rust_grammar))
            .with_invalid_id_bytes(),
        LanguageFixture::new(
            "badutf8",
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            "",
            "",
            "",
            Some(LanguageFixture::rust_grammar),
        )
        .with_invalid_utf8_highlights(),
        LanguageFixture::new(
            "badtagsok",
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            "",
            "",
            "(not_a_real_node) @name",
            Some(LanguageFixture::rust_grammar),
        ),
    ]);
    host.set_document(1, 1, "fn main() {}\n");
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();

    let (unknown, session) = host.create_session(&service, "not-a-language", 1, 1);
    assert_eq!(unknown, ManjaStatus::NOT_FOUND);
    assert_eq!(session, 0);
    let (missing_doc, session) = host.create_session(&service, "rust", 1, 9);
    assert_eq!(missing_doc, ManjaStatus::NOT_FOUND);
    assert_eq!(session, 0);
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    assert_eq!(
        host.create_session(&service, "badabidesc", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "badabi", 1, 1).0,
        ManjaStatus::ABI_MISMATCH
    );
    assert_eq!(
        host.create_session(&service, "nogrammar", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "nullgrammar", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "badquery", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "badlocals", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "tiny", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "badid", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "badutf8", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    let (badtags_status, badtags_session) = host.create_session(&service, "badtagsok", 1, 1);
    assert_eq!(badtags_status, ManjaStatus::OK);
    host.destroy_session(&service, badtags_session);

    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, session, 1, 0, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.highlight(&service, session, 1, 3, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(
        host.apply_edit(
            &service,
            session,
            1,
            &ManjaEditDeltaV1 {
                version: 1,
                start_byte: 0,
                old_end_byte: 0,
                new_end_byte: 0,
            }
        ),
        ManjaStatus::INVALID_ARGUMENT
    );
    host.destroy_session(&service, session);
}

#[test]
fn invalid_arguments_and_wrong_struct_sizes_do_not_panic() {
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, "fn main() {}\n");
    let guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let create = service.create_session.expect("create_session callback");
    let mut out_session = 123u64;
    let catalog = host.catalog("rust");

    // Null out session.
    // SAFETY: null output pointer is an invalid argument.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &host.api_full(),
                &catalog.catalog,
                1,
                1,
                ptr::null_mut(),
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // Null host pointer.
    // SAFETY: null host pointer is an invalid argument.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                ptr::null(),
                &catalog.catalog,
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(out_session, 0);
    // Wrong host struct size.
    let mut tiny_api = host.api_full();
    tiny_api.struct_size = 4;
    // SAFETY: pointer is valid; struct_size is intentionally wrong.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &tiny_api,
                &catalog.catalog,
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(out_session, 0);
    // Wrong host ABI and missing callbacks.
    let mut wrong_abi = host.api_full();
    wrong_abi.abi_major = PluginAbi::MAJOR + 1;
    // SAFETY: pointer is valid; ABI is intentionally wrong.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &wrong_abi,
                &catalog.catalog,
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::ABI_MISMATCH
    );
    let mut missing_callback = host.api_full();
    missing_callback.document_read = None;
    // SAFETY: pointer is valid; callback is intentionally missing.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &missing_callback,
                &catalog.catalog,
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // Null catalog.
    // SAFETY: null catalog pointer is an invalid argument.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &host.api_full(),
                ptr::null(),
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(out_session, 0);
    // Null primary descriptor is treated as an unknown language.
    let mut null_primary = host.catalog("rust");
    null_primary.catalog.primary = ptr::null();
    // SAFETY: pointer is valid; primary is intentionally null.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &host.api_full(),
                &null_primary.catalog,
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(out_session, 0);
    // A null languages list with a nonzero count is invalid.
    let mut null_languages = host.catalog("rust");
    null_languages.catalog.languages = ptr::null();
    null_languages.catalog.language_count = 1;
    // SAFETY: pointer is valid; list is intentionally null.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &host.api_full(),
                &null_languages.catalog,
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(out_session, 0);
    // Null instance pointer is rejected by the generated trampoline.
    // SAFETY: null instance pointer is an invalid argument.
    assert_eq!(
        unsafe {
            create(
                ptr::null_mut(),
                &host.api_full(),
                &catalog.catalog,
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );

    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);

    // Null delta and unknown sessions.
    // SAFETY: null delta pointer is an invalid argument.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(
                service.instance,
                session,
                1,
                ptr::null(),
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
    };
    // SAFETY: null instance pointer is rejected before dispatch.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(ptr::null_mut(), session, 1, &delta)
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.apply_edit(&service, 9999, 1, &delta),
        ManjaStatus::NOT_FOUND
    );

    // Invalid sink variants and highlight arguments.
    let mut captured = SinkState::default();
    let mut sink = captured.vtable();
    let highlight = service.highlight.expect("highlight callback");
    // SAFETY: null instance pointer is rejected before dispatch.
    assert_eq!(
        unsafe {
            highlight(
                ptr::null_mut(),
                session,
                1,
                1,
                ManjaByteRange::new(0, 12),
                &sink,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null sink pointer is an invalid argument.
    assert_eq!(
        unsafe {
            highlight(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 12),
                ptr::null(),
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    sink.struct_size = 0;
    // SAFETY: pointer is valid; struct_size is intentionally wrong.
    assert_eq!(
        unsafe {
            highlight(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 12),
                &sink,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    let mut no_emit = captured.vtable();
    no_emit.emit = None;
    // SAFETY: pointer is valid; emit callback is intentionally missing.
    assert_eq!(
        unsafe {
            highlight(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 12),
                &no_emit,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, 9999, 1, 1, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(5, 2), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 14), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );
    // Wrong document handle.
    assert_eq!(
        host.highlight(&service, session, 2, 1, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );
    // Missing newer document version cannot be reparsed.
    assert_eq!(
        host.highlight(&service, session, 1, 2, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::NOT_FOUND
    );

    // Destroy unknown/null sessions is a safe no-op.
    host.destroy_session(&service, 9999);
    // SAFETY: null instance is ignored safely by destroy_session.
    unsafe {
        (service.destroy_session.expect("destroy_session callback"))(ptr::null_mut(), session);
    }
    host.destroy_session(&service, session);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::NOT_FOUND
    );
    drop(guard);
}

#[test]
fn host_text_adapter_errors_and_chunked_reads() {
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, "fn main() {}\n");
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();

    host.shared.lock_state().document_read_status = Some(ManjaStatus::PLUGIN);
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::PLUGIN);
    assert_eq!(session, 0);

    host.shared.lock_state().document_read_status = None;
    host.shared.lock_state().document_read_zero = true;
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::INTERNAL);
    assert_eq!(session, 0);

    host.shared.lock_state().document_read_zero = false;
    host.set_document_bytes(2, 1, &[0xff, b'\n']);
    let (status, session) = host.create_session(&service, "rust", 2, 1);
    assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
    assert_eq!(session, 0);

    host.shared.lock_state().document_length_status = Some(99);
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::INTERNAL);
    assert_eq!(session, 0);

    host.shared.lock_state().document_length_status = None;
    host.shared.lock_state().document_read_chunk = Some(1);
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    assert_ne!(session, 0);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 13), &sink),
        ManjaStatus::OK
    );
    assert!(captured.has_span_named("keyword"));
    host.destroy_session(&service, session);
}

#[test]
fn apply_edit_edge_errors_and_host_failures() {
    let source = "fn main() {}\n";
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);

    let invalid_deltas = [
        ManjaEditDeltaV1 {
            version: 2,
            start_byte: 3,
            old_end_byte: 2,
            new_end_byte: 3,
        },
        ManjaEditDeltaV1 {
            version: 2,
            start_byte: 0,
            old_end_byte: 100,
            new_end_byte: 0,
        },
        ManjaEditDeltaV1 {
            version: 2,
            start_byte: 5,
            old_end_byte: 5,
            new_end_byte: 4,
        },
        ManjaEditDeltaV1 {
            version: 2,
            start_byte: 0,
            old_end_byte: 0,
            new_end_byte: u64::MAX,
        },
    ];
    for delta in &invalid_deltas {
        assert_eq!(
            host.apply_edit(&service, session, 1, delta),
            ManjaStatus::INVALID_ARGUMENT
        );
    }
    assert_eq!(
        host.apply_edit(&service, session, 2, &invalid_deltas[0]),
        ManjaStatus::INVALID_ARGUMENT
    );

    host.set_document(1, 2, "different");
    let noop = ManjaEditDeltaV1 {
        version: 2,
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
    };
    assert_eq!(
        host.apply_edit(&service, session, 1, &noop),
        ManjaStatus::INVALID_ARGUMENT
    );

    // Length callback failure marks the session dirty and returns OK.
    host.shared.lock_state().document_length_status = Some(ManjaStatus::UNSUPPORTED);
    assert_eq!(
        host.apply_edit(&service, session, 1, &noop),
        ManjaStatus::OK
    );
    host.shared.lock_state().document_length_status = None;
    host.set_document(1, 2, source);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, session, 1, 2, ManjaByteRange::new(0, 13), &sink),
        ManjaStatus::OK
    );
    assert!(captured.has_span_named("keyword"));

    // Read failure during apply marks dirty, and highlight reports the error.
    let source_v3 = "fn main() {}\n\n";
    let offset = source.len() as u64;
    let delta_v3 = ManjaEditDeltaV1 {
        version: 3,
        start_byte: offset,
        old_end_byte: offset,
        new_end_byte: offset + 1,
    };
    host.set_document(1, 3, source_v3);
    host.shared.lock_state().document_read_status = Some(ManjaStatus::PLUGIN);
    assert_eq!(
        host.apply_edit(&service, session, 1, &delta_v3),
        ManjaStatus::OK
    );
    assert_eq!(
        host.highlight(
            &service,
            session,
            1,
            3,
            ManjaByteRange::new(0, source_v3.len() as u64),
            &sink,
        ),
        ManjaStatus::PLUGIN
    );
    host.shared.lock_state().document_read_status = None;
    let mut recovered = SinkState::default();
    let recovered_sink = recovered.vtable();
    assert_eq!(
        host.highlight(
            &service,
            session,
            1,
            3,
            ManjaByteRange::new(0, source_v3.len() as u64),
            &recovered_sink,
        ),
        ManjaStatus::OK
    );
    assert!(recovered.has_span_named("keyword"));
    host.destroy_session(&service, session);

    // Invalid UTF-8 char boundary in edit returns invalid argument directly.
    let unicode_host = MockHost::new(vec![LanguageFixture::rust()]);
    unicode_host.set_document(1, 1, "é");
    let (status, unicode_session) = unicode_host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    unicode_host.set_document(1, 2, "é");
    assert_eq!(
        unicode_host.apply_edit(
            &service,
            unicode_session,
            1,
            &ManjaEditDeltaV1 {
                version: 2,
                start_byte: 1,
                old_end_byte: 1,
                new_end_byte: 1,
            }
        ),
        ManjaStatus::INVALID_ARGUMENT
    );
    unicode_host.destroy_session(&service, unicode_session);
}

#[test]
fn highlight_emit_statuses_and_version_rules() {
    let source = "fn main() {}\n";
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);

    for (configured, expected) in [
        (Some(ManjaStatus::PLUGIN), ManjaStatus::PLUGIN),
        (Some(ManjaStatus::UNSUPPORTED), ManjaStatus::UNSUPPORTED),
        (Some(77), ManjaStatus::INTERNAL),
        (None, ManjaStatus::OK),
    ] {
        let mut captured = configured.map_or_else(SinkState::default, SinkState::with_status);
        let sink = captured.vtable();
        assert_eq!(
            host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 13), &sink),
            expected
        );
    }
    let mut captured = SinkState::default();
    let sink = captured.vtable();

    let source_v2 = "fn main() { let x = 1; }\n";
    host.set_document(1, 2, source_v2);
    assert_eq!(
        host.highlight(
            &service,
            session,
            1,
            2,
            ManjaByteRange::new(0, source_v2.len() as u64),
            &sink,
        ),
        ManjaStatus::OK
    );
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 13), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );
    host.destroy_session(&service, session);
}

#[test]
fn service_vtable_primary_descriptor_outside_catalog_list_still_works() {
    let source = "```rust\nfn injected() {}\n```\n";
    let host = MockHost::new(vec![LanguageFixture::markdown(), LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let catalog = host.catalog("markdown");
    let primary = catalog.catalog.primary;
    let rust_pointer = {
        let state = host.shared.lock_state();
        state
            .languages
            .values()
            .find(|fixture| fixture.id == "rust")
            .map(|fixture| &fixture.descriptor as *const abi::ManjaLanguageDescriptorV1)
            .expect("rust fixture")
    };
    let entries = [ptr::null(), rust_pointer];
    let custom = ManjaLanguageCatalogV1 {
        primary,
        languages: entries.as_ptr(),
        language_count: entries.len(),
    };
    let (status, session) = host.create_session_with_catalog(&service, &custom, 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    assert_ne!(session, 0);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(
            &service,
            session,
            1,
            1,
            ManjaByteRange::new(0, source.len() as u64),
            &sink,
        ),
        ManjaStatus::OK
    );
    assert!(captured.has_span_named("keyword"));
    host.destroy_session(&service, session);
}
