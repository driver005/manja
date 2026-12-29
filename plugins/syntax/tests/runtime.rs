use super::*;
use std::ffi::c_void;
use std::ptr;

use abi::{ManjaStatus, ManjaString};

#[allow(dead_code)]
struct TestDescriptor {
    id: String,
    highlights: String,
    injections: String,
    locals: String,
    tags: String,
    descriptor: ManjaLanguageDescriptorV1,
}

impl TestDescriptor {
    fn new(id: &str) -> Self {
        let id = id.to_owned();
        let highlights = tree_sitter_rust::HIGHLIGHTS_QUERY.to_owned();
        let injections = String::new();
        let locals = String::new();
        let tags = String::new();
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString::from_text(&id);
        descriptor.display_name = ManjaString::from_text(&id);
        descriptor.highlights_query = ManjaString::from_text(&highlights);
        descriptor.injections_query = ManjaString::from_text(&injections);
        descriptor.locals_query = ManjaString::from_text(&locals);
        descriptor.tags_query = ManjaString::from_text(&tags);
        descriptor.grammar_abi_version = PluginAbi::GRAMMAR_ABI_VERSION;
        descriptor.get_grammar = Some(Self::grammar);
        Self {
            id,
            highlights,
            injections,
            locals,
            tags,
            descriptor,
        }
    }

    fn with_queries(
        mut self,
        highlights: &str,
        injections: &str,
        locals: &str,
        tags: &str,
    ) -> Self {
        self.highlights = highlights.to_owned();
        self.injections = injections.to_owned();
        self.locals = locals.to_owned();
        self.tags = tags.to_owned();
        self.descriptor.highlights_query = ManjaString::from_text(&self.highlights);
        self.descriptor.injections_query = ManjaString::from_text(&self.injections);
        self.descriptor.locals_query = ManjaString::from_text(&self.locals);
        self.descriptor.tags_query = ManjaString::from_text(&self.tags);
        self
    }

    fn with_grammar_abi(mut self, abi: u32) -> Self {
        self.descriptor.grammar_abi_version = abi;
        self
    }

    fn with_descriptor_abi(mut self, major: u32) -> Self {
        self.descriptor.abi_major = major;
        self
    }

    fn with_struct_size(mut self, size: u32) -> Self {
        self.descriptor.struct_size = size;
        self
    }

    fn without_grammar(mut self) -> Self {
        self.descriptor.get_grammar = None;
        self
    }

    fn with_null_grammar(mut self) -> Self {
        self.descriptor.get_grammar = Some(Self::null_grammar);
        self
    }

    fn with_invalid_id(mut self) -> Self {
        self.descriptor.id = ManjaString::from_bytes(&[0xff]);
        self
    }

    unsafe extern "C" fn grammar() -> *const c_void {
        let grammar = tree_sitter_rust::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
    }

    unsafe extern "C" fn null_grammar() -> *const c_void {
        ptr::null()
    }
}

#[test]
fn grammar_handle_validation_and_language_access() {
    let fixture = TestDescriptor::new("rust");
    let handle = GrammarHandle::load(&fixture.descriptor).expect("grammar");
    assert_eq!(handle.language().abi_version(), 15);
    let language = handle.into_language();
    assert_eq!(language.abi_version(), 15);
    assert!(language.name().is_some());

    let empty_id = TestDescriptor::new("");
    assert_eq!(
        GrammarHandle::load(&empty_id.descriptor).err(),
        Some(SyntaxError::InvalidDescriptor(
            "language id must be non-empty UTF-8".into()
        ))
    );
    let invalid_id = TestDescriptor::new("rust").with_invalid_id();
    assert!(matches!(
        GrammarHandle::load(&invalid_id.descriptor),
        Err(SyntaxError::InvalidDescriptor(_))
    ));

    let wrong_grammar_abi = TestDescriptor::new("rust").with_grammar_abi(14);
    assert_eq!(
        GrammarHandle::load(&wrong_grammar_abi.descriptor).err(),
        Some(SyntaxError::InvalidDescriptor(format!(
            "language `rust` descriptor grammar_abi_version 14 does not match {}",
            PluginAbi::GRAMMAR_ABI_VERSION
        )))
    );

    let no_grammar = TestDescriptor::new("rust").without_grammar();
    let error = GrammarHandle::load(&no_grammar.descriptor)
        .err()
        .expect("no grammar");
    assert_eq!(
        error,
        SyntaxError::GrammarUnavailable {
            language: "rust".into(),
            message: "descriptor has no get_grammar function".into(),
        }
    );
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);

    let null_grammar = TestDescriptor::new("rust").with_null_grammar();
    let error = GrammarHandle::load(&null_grammar.descriptor)
        .err()
        .expect("null grammar");
    assert_eq!(
        error,
        SyntaxError::GrammarUnavailable {
            language: "rust".into(),
            message: "get_grammar returned null".into(),
        }
    );
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);
}

#[test]
fn language_runtime_descriptor_pointer_errors() {
    // SAFETY: null pointer is rejected.
    let error = LanguageRuntime::from_descriptor_ptr(ptr::null())
        .err()
        .expect("null descriptor");
    assert_eq!(
        error,
        SyntaxError::InvalidDescriptor("language descriptor pointer is null".into())
    );

    let tiny = TestDescriptor::new("rust").with_struct_size(4);
    // SAFETY: pointer is valid; struct_size is intentionally wrong.
    let error = LanguageRuntime::from_descriptor_ptr(&tiny.descriptor)
        .err()
        .expect("tiny pointer descriptor");
    assert!(matches!(error, SyntaxError::InvalidDescriptor(_)));
    assert!(error.to_string().contains("struct_size 4"));
    let direct_error = LanguageRuntime::from_descriptor(&tiny.descriptor)
        .err()
        .expect("tiny");
    assert_eq!(error, direct_error);

    let wrong_abi = TestDescriptor::new("rust").with_descriptor_abi(2);
    assert_eq!(
        LanguageRuntime::from_descriptor(&wrong_abi.descriptor)
            .err()
            .expect("abi"),
        SyntaxError::DescriptorAbiMismatch {
            expected: PluginAbi::MAJOR,
            actual: 2,
        }
    );

    let invalid_id = TestDescriptor::new("rust").with_invalid_id();
    assert!(matches!(
        LanguageRuntime::from_descriptor(&invalid_id.descriptor),
        Err(SyntaxError::InvalidDescriptor(_))
    ));

    for kind in ["highlights", "injections", "locals", "tags"] {
        let error = LanguageRuntime::query_text(ManjaString::from_bytes(&[0xff]), kind)
            .expect_err("invalid utf8");
        assert_eq!(
            error,
            SyntaxError::InvalidDescriptor(format!("{kind} query is not valid UTF-8"))
        );
        assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);
    }
}

#[test]
fn language_runtime_compiles_queries_and_ignores_invalid_tags() {
    let valid = TestDescriptor::new("rust");
    let runtime = LanguageRuntime::from_descriptor(&valid.descriptor).expect("runtime");
    assert_eq!(runtime.id, "rust");
    assert!(runtime.highlight_query.is_some());
    assert!(runtime.injection_query.is_none());
    assert!(runtime.tags_query.is_none());

    let grammar_fixture = TestDescriptor::new("rust");
    let grammar = GrammarHandle::load(&grammar_fixture.descriptor).expect("grammar");
    assert!(
        LanguageRuntime::compile_query("rust", "highlights", "", &grammar)
            .expect("empty query")
            .is_none()
    );
    assert!(
        LanguageRuntime::compile_query("rust", "highlights", "(identifier) @variable", &grammar)
            .expect("valid query")
            .is_some()
    );
    let error = LanguageRuntime::compile_query("rust", "highlights", "(not_a_node) @x", &grammar)
        .expect_err("invalid query");
    assert!(matches!(
        &error,
        SyntaxError::Query {
            language,
            kind: "highlights",
            ..
        } if language == "rust"
    ));
    assert!(error.to_string().contains("row"));
    assert!(error.to_string().contains("column"));

    let with_injections = TestDescriptor::new("rust").with_queries(
        "(identifier) @variable",
        "(identifier) @injection.content",
        "",
        "(identifier) @name",
    );
    let runtime = LanguageRuntime::from_descriptor(&with_injections.descriptor)
        .expect("runtime with queries");
    assert!(runtime.injection_query.is_some());
    assert!(runtime.tags_query.is_some());

    let invalid_tags = TestDescriptor::new("rust").with_queries(
        "(identifier) @variable",
        "",
        "",
        "(not_a_node) @name",
    );
    let runtime =
        LanguageRuntime::from_descriptor(&invalid_tags.descriptor).expect("invalid tags ignored");
    assert!(runtime.tags_query.is_none());

    let invalid_highlights =
        TestDescriptor::new("rust").with_queries("(not_a_node) @x", "", "", "");
    let error = LanguageRuntime::from_descriptor(&invalid_highlights.descriptor)
        .err()
        .expect("bad highlights");
    assert!(matches!(
        error,
        SyntaxError::Query {
            kind: "highlights",
            ..
        }
    ));

    let invalid_injections = TestDescriptor::new("rust").with_queries(
        "(identifier) @variable",
        "(not_a_node) @injection.content",
        "",
        "",
    );
    let error = LanguageRuntime::from_descriptor(&invalid_injections.descriptor)
        .err()
        .expect("bad injections");
    assert!(matches!(
        error,
        SyntaxError::Query {
            kind: "injections",
            ..
        }
    ));

    let invalid_locals = TestDescriptor::new("rust").with_queries(
        "(identifier) @variable",
        "",
        "(not_a_node) @local.definition",
        "",
    );
    let error = LanguageRuntime::from_descriptor(&invalid_locals.descriptor)
        .err()
        .expect("bad locals");
    assert!(matches!(
        error,
        SyntaxError::Query {
            kind: "tree-sitter-highlight",
            ..
        }
    ));
}

#[test]
fn empty_resolver_returns_none() {
    let resolver = EmptyResolver;
    assert!(resolver.resolve("rust").is_none());
    assert!(resolver.resolve("").is_none());
    let dynamic: Arc<dyn RuntimeResolver> = Arc::new(EmptyResolver);
    assert!(dynamic.resolve("anything").is_none());
}
