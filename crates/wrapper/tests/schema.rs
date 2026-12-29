#[allow(dead_code)]
#[path = "support/fixture.rs"]
mod fixture;

use fixture::Fixture;
use wrapper::{
    AbiType, CallbackDef, Constant, GeneratorError, Outputs, ParamDef, RustFieldDef,
    RustValidateDef, Scalar, Schema, ServiceArgDef, TypeAliasDef,
};

#[test]
fn abi_type_parser_spells_rust_and_c_types() {
    let void = AbiType::parse(" void ").expect("void parses");
    assert_eq!(void, AbiType::Void);
    assert_eq!(void.rust_type(), "()");
    assert_eq!(void.c_type(), "void");
    assert_eq!(void.c_decl("result"), "void result");

    let cases = [
        ("u8", Scalar::U8, "u8", "uint8_t"),
        ("i32", Scalar::I32, "i32", "int32_t"),
        ("u32", Scalar::U32, "u32", "uint32_t"),
        ("u64", Scalar::U64, "u64", "uint64_t"),
        ("usize", Scalar::Usize, "usize", "size_t"),
        ("c_char", Scalar::CChar, "c_char", "char"),
        ("c_void", Scalar::CVoid, "c_void", "void"),
    ];
    for (text, scalar, rust, c) in cases {
        let ty = AbiType::parse(text).expect("scalar parses");
        assert_eq!(ty, AbiType::Scalar(scalar));
        assert_eq!(ty.rust_type(), rust);
        assert_eq!(ty.c_type(), c);
        assert_eq!(ty.c_decl("value"), format!("{c} value"));
    }

    let named = AbiType::parse("ManjaString").expect("named type parses");
    assert_eq!(named, AbiType::Named("ManjaString".to_owned()));
    assert_eq!(named.rust_type(), "ManjaString");
    assert_eq!(named.c_type(), "ManjaString");
    assert_eq!(named.c_decl("text"), "ManjaString text");

    let pointer = AbiType::parse("*const *mut u8").expect("nested pointer parses");
    assert_eq!(pointer.rust_type(), "*const *mut u8");
    assert_eq!(pointer.c_type(), "uint8_t * const *");
    assert_eq!(pointer.c_decl("buffer"), "uint8_t * const *buffer");

    let mutable = AbiType::parse("*mut c_void").expect("mutable pointer parses");
    assert_eq!(mutable.rust_type(), "*mut c_void");
    assert_eq!(mutable.c_type(), "void *");
    assert_eq!(mutable.c_decl("host"), "void *host");

    let qualified = AbiType::parse("*const *const *mut u32").expect("triple pointer parses");
    assert_eq!(qualified.c_type(), "uint32_t * const * const *");
    assert!(qualified.c_decl("out").ends_with("out"));

    let error = AbiType::parse("not a type").expect_err("invalid type fails");
    assert!(matches!(error, GeneratorError::Schema(_)));
    assert!(error.to_string().contains("invalid ABI type"));

    assert!(Schema::is_identifier("Manja_1"));
    assert!(Schema::is_identifier("_private"));
    assert!(!Schema::is_identifier(""));
    assert!(!Schema::is_identifier("1bad"));
    assert!(!Schema::is_identifier("bad-name"));
}

#[test]
fn derived_validation_rejects_invalid_dto_fields() {
    let alias = TypeAliasDef::new("bad-name", "u64", "");
    let error = alias.validate().expect_err("invalid alias name fails");
    assert!(matches!(error, GeneratorError::Schema(_)));
    assert!(error.to_string().contains("invalid alias name"));

    let empty_alias = TypeAliasDef::new("ManjaSession", "", "");
    let error = empty_alias.validate().expect_err("empty alias type fails");
    assert!(error.to_string().contains("empty alias type"));

    let mut callback = CallbackDef::new(
        "ManjaLogFn",
        "",
        "void",
        vec![ParamDef::new("bad-name", "u32")],
    );
    let error = callback
        .validate()
        .expect_err("invalid nested parameter fails");
    assert!(error.to_string().contains("invalid parameter name"));
    callback.params = vec![ParamDef::new("value", "u32")];
    callback.params[0].abi_type = String::new();
    assert!(callback.validate().is_err());

    let mut constant = Constant::new("PluginAbi", "MAJOR", "mystery", "");
    let error = constant.validate().expect_err("invalid kind fails");
    assert!(error.to_string().contains("unknown constant kind"));
    constant.kind = "header_text".to_owned();
    constant.c_name = Some("BAD-MACRO".to_owned());
    let error = constant
        .validate()
        .expect_err("invalid optional c_name fails");
    assert!(error.to_string().contains("invalid C macro name"));

    let mut field = RustFieldDef::new("id", "plugin_id", "copy", "");
    field.count = Some("bad-name".to_owned());
    let error = field.validate().expect_err("invalid optional count fails");
    assert!(error.to_string().contains("invalid count field"));

    let mut rule = RustValidateDef::new("id", "non_empty");
    rule.message = Some(String::new());
    let error = rule.validate().expect_err("empty message fails");
    assert!(error.to_string().contains("has empty message"));

    let arg = ServiceArgDef::new("param", "field", "mystery");
    let error = arg.validate().expect_err("unknown arg kind fails");
    assert!(error.to_string().contains("has unknown kind"));
}

#[test]
fn schema_accessors_find_declarations_and_constants() {
    let schema = Fixture::workspace().parsed();
    assert_eq!(schema.schema_version, 1);
    assert_eq!(schema.header_guard, "MANJA_PLUGIN_H");
    assert_eq!(Schema::relative_schema_path(), "abi/plugin.v1.toml");

    assert_eq!(schema.outputs.header, "include/manja/plugin.h");
    assert_eq!(schema.outputs.rust_lib, "crates/abi/src/lib.rs");
    assert_eq!(schema.outputs.rust_glue, "crates/abi/src/glue.rs");
    assert_eq!(schema.outputs.rust_tests, "crates/abi/tests/contract.rs");

    assert!(schema.find_struct("ManjaString").is_some());
    assert!(schema.find_struct("MissingStruct").is_none());
    assert!(schema.find_rust_struct("PluginDescriptor").is_some());
    assert!(schema.find_rust_struct("MissingRustStruct").is_none());
    assert!(schema.find_callback("ManjaHostLogFn").is_some());
    assert!(schema.find_callback("MissingCallback").is_none());

    let plugin = schema
        .find_rust_struct("PluginDescriptor")
        .expect("plugin descriptor conversion");
    assert_eq!(plugin.source, "ManjaPluginDescriptorV1");
    assert_eq!(plugin.raw_field.as_deref(), Some("descriptor"));
    assert_eq!(plugin.context_field.as_deref(), Some("id"));
    assert!(plugin.header);
    assert_eq!(plugin.target, "plugin descriptor");
    let bracket = schema
        .find_rust_struct("BracketPairInfo")
        .expect("bracket pair conversion");
    assert!(!bracket.header);
    assert_eq!(bracket.derives, ["Clone", "Debug", "PartialEq", "Eq"]);
    let language = schema
        .find_rust_struct("LanguageDescriptor")
        .expect("language conversion");
    assert_eq!(
        language
            .fields
            .iter()
            .find(|field| field.name == "brackets")
            .and_then(|field| field.item.as_deref()),
        Some("BracketPairInfo")
    );
    let host = schema.find_interface("host").expect("host interface");
    assert!(schema.find_interface("missing").is_none());
    assert!(schema.find_interface_callback(host, "log").is_some());
    assert!(
        schema
            .find_interface_callback(host, "register_language_service")
            .is_some()
    );
    assert!(
        schema
            .find_interface_callback(host, "register_language")
            .is_none()
    );
    assert!(
        schema
            .find_interface_callback(host, "find_language")
            .is_none()
    );
    assert!(schema.find_interface_callback(host, "missing").is_none());
    assert!(
        schema
            .find_callback("ManjaHostRegisterLanguageServiceFn")
            .is_some()
    );
    assert!(
        schema
            .find_callback("ManjaHostRegisterLanguageFn")
            .is_none()
    );
    assert!(schema.find_callback("ManjaHostFindLanguageFn").is_none());
    assert!(schema.find_struct("ManjaLanguageCatalogV1").is_some());
    assert!(schema.find_constant("PluginAbi", "MAJOR").is_some());
    assert!(schema.find_constant("PluginAbi", "MISSING").is_none());

    assert_eq!(
        schema
            .constant_int("PluginAbi", "MAJOR")
            .expect("integer constant"),
        1
    );
    let missing = schema
        .constant_int("PluginAbi", "MISSING")
        .expect_err("missing constant fails");
    assert!(matches!(missing, GeneratorError::Schema(_)));
    assert!(missing.to_string().contains("missing constant"));
    let not_integer = schema
        .constant_int("PluginAbi", "ENTRY_SYMBOL")
        .expect_err("bytes constant is not integer");
    assert!(not_integer.to_string().contains("is not an integer"));

    let outputs = Outputs {
        header: "include/manja/plugin.h".to_owned(),
        rust_lib: "crates/abi/src/lib.rs".to_owned(),
        rust_glue: "crates/abi/src/glue.rs".to_owned(),
        rust_tests: "crates/abi/tests/contract.rs".to_owned(),
    };
    assert_eq!(outputs.rust_types(), "crates/abi/src/types.rs");
    assert_eq!(outputs.rust_consts(), "crates/abi/src/consts.rs");
    assert_eq!(outputs.rust_convert(), "crates/abi/src/convert.rs");
}

#[test]
fn schema_rejects_malformed_documents_and_top_level_values() {
    let syntax_error = Schema::parse("schema_version = [").expect_err("malformed TOML fails");
    assert!(matches!(syntax_error, GeneratorError::Schema(_)));
    assert!(syntax_error.to_string().contains("parse failed"));

    let mut fixture = Fixture::workspace();
    fixture.mutate("schema_version = 1", "schema_version = 1\nunknown = true");
    fixture.expect_error("parse failed");

    let mut fixture = Fixture::workspace();
    fixture.mutate("schema_version = 1", "schema_version = 2");
    fixture.expect_error("unsupported schema_version");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "header_guard = \"MANJA_PLUGIN_H\"",
        "header_guard = \"BAD-GUARD\"",
    );
    fixture.expect_error("invalid header guard");

    let mut fixture = Fixture::workspace();
    fixture.mutate("header = \"include/manja/plugin.h\"", "header = \"\"");
    fixture.expect_error("invalid relative output path for header");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "rust_lib = \"crates/abi/src/lib.rs\"",
        "rust_lib = \"/tmp/lib.rs\"",
    );
    fixture.expect_error("invalid relative output path for rust_lib");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "rust_glue = \"crates/abi/src/glue.rs\"",
        "rust_glue = \"../glue.rs\"",
    );
    fixture.expect_error("invalid relative output path for rust_glue");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "rust_glue = \"crates/abi/src/glue.rs\"",
        "rust_glue = \"crates/abi/src/lib.rs\"",
    );
    fixture.expect_error("duplicate output path for rust_glue");

    let mut fixture = Fixture::workspace();
    fixture.mutate("rust_tests = \"crates/abi/tests/contract.rs\"\n", "");
    fixture.expect_error("parse failed");
}

#[test]
fn schema_validates_constant_kinds_and_c_names() {
    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"MAJOR\"", "name = \"BAD-NAME\"");
    fixture.expect_error("invalid constant name");

    let mut fixture = Fixture::workspace();
    fixture.mutate("group = \"PluginAbi\"", "group = \"Other\"");
    fixture.expect_error("unsupported constant group");

    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"MINOR\"", "name = \"MAJOR\"");
    fixture.expect_error("duplicate constant");

    let mut fixture = Fixture::workspace();
    fixture.mutate("rust_type = \"u32\"\nvalue = 1", "value = 1");
    fixture.expect_error("missing rust_type");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "c_name = \"MANJA_PLUGIN_ABI_MAJOR\"\nkind = \"int\"\nrust_type = \"u32\"\nvalue = 1",
        "c_name = \"MANJA_PLUGIN_ABI_MAJOR\"\nkind = \"int\"\nrust_type = \"u32\"\nvalue = \"one\"",
    );
    fixture.expect_error("requires an integer value");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "c_name = \"MANJA_PLUGIN_ABI_MAJOR\"\nkind = \"int\"\nrust_type = \"u32\"\nvalue = 1",
        "c_name = \"MANJA_PLUGIN_ABI_MAJOR\"\nkind = \"int\"\nrust_type = \"u32\"\nvalue = -1",
    );
    fixture.expect_error("out of u32 range");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "c_name = \"MANJA_PLUGIN_ABI_MAJOR\"\nkind = \"int\"\nrust_type = \"u32\"\nvalue = 1",
        "c_name = \"MANJA_PLUGIN_ABI_MAJOR\"\nkind = \"int\"\nrust_type = \"u32\"\nvalue = 4294967296",
    );
    fixture.expect_error("out of u32 range");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "rust_type = \"u32\"\nvalue = 15",
        "rust_type = \"i32\"\nvalue = 3000000000",
    );
    fixture.expect_error("out of i32 range");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "rust_type = \"u32\"\nvalue = 15",
        "rust_type = \"f32\"\nvalue = 15",
    );
    fixture.expect_error("unsupported integer constant rust_type");

    let mut fixture = Fixture::workspace();
    fixture.mutate("c_name = \"MANJA_PLUGIN_ABI_MAJOR\"\n", "");
    fixture.expect_error("missing c_name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "c_name = \"MANJA_PLUGIN_ABI_MAJOR\"",
        "c_name = \"BAD-MACRO\"",
    );
    fixture.expect_error("invalid C macro name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "c_name = \"MANJA_PLUGIN_ABI_MINOR\"",
        "c_name = \"MANJA_PLUGIN_ABI_MAJOR\"",
    );
    fixture.expect_error("duplicate C constant name");

    let mut fixture = Fixture::workspace();
    fixture.mutate("value = \"manja_plugin_descriptor_v1\"", "value = 12");
    fixture.expect_error("requires a string value");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "value = \"manja_plugin_descriptor_v1\"",
        "value = \"bad\\u0000value\"",
    );
    fixture.expect_error("must not contain NUL");

    let mut fixture = Fixture::workspace();
    fixture.mutate("c_name = \"MANJA_PLUGIN_ENTRY_SYMBOL\"\n", "");
    fixture.expect_error("missing c_name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "name = \"HEADER\"\nkind = \"header_text\"",
        "name = \"HEADER\"\nkind = \"header_text\"\nvalue = \"extra\"",
    );
    fixture.expect_error("must not define value or c_name");

    let mut fixture = Fixture::workspace();
    fixture.mutate("kind = \"bytes\"", "kind = \"mystery\"");
    fixture.expect_error("unknown constant kind");

    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"ENTRY_SYMBOL\"", "name = \"RENAMED\"");
    fixture.expect_error("missing required constant");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "name = \"HEADER\"\nkind = \"header_text\"",
        "name = \"HEADER\"\nc_name = \"MANJA_HEADER_DUMMY\"\nkind = \"bytes\"\nvalue = \"x\"\nrust_type = \"u32\"",
    );
    fixture.expect_error("must have kind `header_text`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "name = \"MAJOR\"\nc_name = \"MANJA_PLUGIN_ABI_MAJOR\"\nkind = \"int\"\nrust_type = \"u32\"\nvalue = 1",
        "name = \"MAJOR\"\nc_name = \"MANJA_PLUGIN_ABI_MAJOR\"\nkind = \"int\"\nrust_type = \"i32\"\nvalue = -5",
    );
    let schema = fixture.parsed();
    assert_eq!(
        schema
            .constant_int("PluginAbi", "MAJOR")
            .expect("signed constant"),
        -5
    );
}

#[test]
fn schema_validates_status_codes() {
    let source = Fixture::workspace_source();
    let start = source
        .find("[[status_codes]]")
        .expect("status section start");
    let end = source.find("[[aliases]]").expect("alias section start");
    let without_statuses = format!("{}{}", &source[..start], &source[end..]);
    Fixture::from_source(without_statuses).expect_error("status_codes must not be empty");

    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"OK\"", "name = \"BAD-NAME\"");
    fixture.expect_error("invalid status name");

    let mut fixture = Fixture::workspace();
    fixture.mutate("c_name = \"MANJA_OK\"", "c_name = \"BAD-MACRO\"");
    fixture.expect_error("invalid status C macro");

    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"INVALID_ARGUMENT\"", "name = \"OK\"");
    fixture.expect_error("duplicate status name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "c_name = \"MANJA_ERR_INVALID_ARGUMENT\"",
        "c_name = \"MANJA_OK\"",
    );
    fixture.expect_error("duplicate status C macro");
}

#[test]
fn schema_validates_names_aliases_and_callbacks() {
    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "[[structs]]\nname = \"ManjaString\"",
        "[[structs]]\nname = \"Bad-Name\"",
    );
    fixture.expect_error("invalid struct name");

    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"ManjaByteRange\"", "name = \"ManjaString\"");
    fixture.expect_error("duplicate struct");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "[[aliases]]\nname = \"ManjaSession\"",
        "[[aliases]]\nname = \"Bad-Name\"",
    );
    fixture.expect_error("invalid alias name");

    let alias_block = "[[aliases]]\nname = \"ManjaSession\"\ntype = \"u64\"\ndoc = \"Opaque generic session handle owned by a service plugin.\"";
    let mut fixture = Fixture::workspace();
    fixture.mutate(alias_block, &format!("{alias_block}\n\n{alias_block}"));
    fixture.expect_error("duplicate alias");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "[[callbacks]]\nname = \"ManjaGetGrammarFn\"",
        "[[callbacks]]\nname = \"Bad-Name\"",
    );
    fixture.expect_error("invalid callback name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "name = \"ManjaPluginDeactivateFn\"",
        "name = \"ManjaPluginActivateFn\"",
    );
    fixture.expect_error("duplicate callback");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "[[aliases]]\nname = \"ManjaSession\"",
        "[[aliases]]\nname = \"ManjaString\"",
    );
    fixture.expect_error("declared in multiple namespaces");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "[[aliases]]\nname = \"ManjaSession\"\ntype = \"u64\"",
        "[[aliases]]\nname = \"ManjaSession\"\ntype = \"MissingType\"",
    );
    fixture.expect_error("unknown ABI type");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "[[aliases]]\nname = \"ManjaSession\"\ntype = \"u64\"",
        "[[aliases]]\nname = \"ManjaSession\"\ntype = \"void\"",
    );
    fixture.expect_error("void is not valid here");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "[[aliases]]\nname = \"ManjaSession\"\ntype = \"u64\"",
        "[[aliases]]\nname = \"ManjaSession\"\ntype = \"*const ManjaPluginActivateFn\"",
    );
    fixture.expect_error("must be used directly, not behind a pointer");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "name = \"ManjaSession\"\ntype = \"u64\"",
        "name = \"ManjaSession\"\ntype = \"ManjaPluginActivateFn\"",
    );
    fixture.expect_error("is not valid here");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "returns = \"*const c_void\"",
        "returns = \"*const MissingType\"",
    );
    fixture.expect_error("unknown ABI type");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"user_data\", type = \"*mut c_void\" }",
        "{ name = \"bad-name\", type = \"*mut c_void\" }",
    );
    fixture.expect_error("invalid parameter name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"names\", type = \"*const ManjaString\" }",
        "{ name = \"spans\", type = \"*const ManjaString\" }",
    );
    fixture.expect_error("duplicate parameter");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"out_written\", type = \"*mut usize\" }",
        "{ name = \"out_written\", type = \"*mut MissingType\" }",
    );
    fixture.expect_error("unknown ABI type");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"user_data\", type = \"*mut c_void\" }",
        "{ name = \"user_data\", type = \"*mut void\" }",
    );
    fixture.expect_error("raw void pointer must use *const/*mut c_void");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"names\", type = \"*const ManjaString\" }",
        "{ name = \"names\", type = \"*const ManjaString\", context = true }",
    );
    fixture.expect_error("context parameter must be the first and only context parameter");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "name = \"ManjaSyntaxCreateSessionFn\"\ndoc = \"Starts a syntax session from a resolved language catalog and document version.\"\nreturns = \"i32\"\nparams = [\n    { name = \"instance\", type = \"*mut c_void\", context = true },\n    { name = \"host\", type = \"*const ManjaHostApiV1\" },",
        "name = \"ManjaSyntaxCreateSessionFn\"\ndoc = \"Starts a syntax session from a resolved language catalog and document version.\"\nreturns = \"i32\"\nparams = [\n    { name = \"instance\", type = \"*mut c_void\", context = true },\n    { name = \"host\", type = \"*const ManjaHostApiV1\", context = true },",
    );
    fixture.expect_error("context parameter must be the first and only context parameter");
}

#[test]
fn schema_validates_structs_and_helpers() {
    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "rust_derives = [\"Clone\", \"Copy\"]\nfields = [\n    { name = \"open\", type = \"ManjaString\", doc = \"Opening delimiter.\" },\n    { name = \"close\", type = \"ManjaString\", doc = \"Closing delimiter.\" },\n]",
        "rust_derives = [\"Clone\", \"Copy\"]\nfields = []",
    );
    fixture.expect_error("must have at least one field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "rust_derives = [\"Clone\", \"Copy\", \"Debug\", \"Default\", \"Eq\", \"PartialEq\"]",
        "rust_derives = [\"Clone\", \"Copy\", \"Debug\", \"Default\", \"Eq\", \"PartialEq\", \"Hash\"]",
    );
    fixture.expect_error("unsupported derive");

    let mut fixture = Fixture::workspace();
    fixture.mutate("helpers = [\"byte_range_new\"]", "helpers = [\"mystery\"]");
    fixture.expect_error("unknown helper");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"open\", type = \"ManjaString\", doc = \"Opening delimiter.\" }",
        "{ name = \"bad-name\", type = \"ManjaString\", doc = \"Opening delimiter.\" }",
    );
    fixture.expect_error("invalid field name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"close\", type = \"ManjaString\", doc = \"Closing delimiter.\" }",
        "{ name = \"open\", type = \"ManjaString\", doc = \"Closing delimiter.\" }",
    );
    fixture.expect_error("duplicate field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"open\", type = \"ManjaString\", doc = \"Opening delimiter.\" }",
        "{ name = \"open\", type = \"MissingType\", doc = \"Opening delimiter.\" }",
    );
    fixture.expect_error("unknown ABI type");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"open\", type = \"ManjaString\", doc = \"Opening delimiter.\" }",
        "{ name = \"open\", type = \"void\", doc = \"Opening delimiter.\" }",
    );
    fixture.expect_error("void is not valid here");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "    { name = \"abi_major\", type = \"u32\", doc = \"ABI major version.\" },\n",
        "",
    );
    fixture.expect_error("with empty helper is missing `abi_major`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "helpers = [\"byte_range_new\"]",
        "helpers = [\"byte_range_new\", \"manja_string\"]",
    );
    fixture.expect_error("manja_string helper is reserved");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "    { name = \"data\", type = \"*const c_char\", doc = \"Pointer to borrowed bytes.\" },\n",
        "",
    );
    fixture.expect_error("ManjaString helper requires data and len fields");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "    { name = \"start\", type = \"u64\", doc = \"Inclusive start byte.\" },\n",
        "",
    );
    fixture.expect_error("byte_range_new helper requires start and end fields");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "    { name = \"deactivate\", type = \"ManjaPluginDeactivateFn\", doc = \"Releases plugin-owned contributions.\" },\n",
        "",
    );
    fixture.expect_error("plugin_descriptor_new helper is missing `deactivate`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "helpers = [\"empty\", \"plugin_descriptor_new\"]",
        "helpers = [\"plugin_descriptor_new\"]",
    );
    fixture.expect_error("requires empty helper");
}

#[test]
fn schema_validates_required_types_and_interfaces() {
    let renamed = Fixture::workspace_source().replace("ManjaByteRange", "ManjaByteRangeRenamed");
    Fixture::from_source(renamed).expect_error("missing required ABI struct `ManjaByteRange`");

    let renamed = Fixture::workspace_source()
        .replace("ManjaLanguageCatalogV1", "ManjaLanguageCatalogRenamed");
    Fixture::from_source(renamed)
        .expect_error("missing required ABI struct `ManjaLanguageCatalogV1`");

    let renamed = Fixture::workspace_source().replace("ManjaSession", "OtherAlias");
    Fixture::from_source(renamed).expect_error("missing required alias `ManjaSession`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "trait_name = \"HostHandler\"",
        "trait_name = \"OtherHandler\"",
    );
    fixture.expect_error("missing required handler interface `HostHandler`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "[[interfaces]]\nname = \"host\"",
        "[[interfaces]]\nname = \"bad-name\"",
    );
    fixture.expect_error("invalid interface names");

    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"syntax_service\"", "name = \"host\"");
    fixture.expect_error("duplicate interface/trait/glue name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "glue_name = \"SyntaxServiceGlue\"",
        "glue_name = \"HostGlue\"",
    );
    fixture.expect_error("duplicate interface/trait/glue name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "struct_name = \"ManjaHostApiV1\"",
        "struct_name = \"MissingApi\"",
    );
    fixture.expect_error("references unknown struct");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "struct_name = \"ManjaSyntaxServiceV1\"",
        "struct_name = \"ManjaHostApiV1\"",
    );
    fixture.expect_error("has multiple interfaces");

    let mut fixture = Fixture::workspace();
    fixture.mutate("context_field = \"host\"", "context_field = \"missing\"");
    fixture.expect_error("context field `missing` is missing");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"host\", type = \"*mut c_void\", doc = \"Host-owned runtime context.\" }",
        "{ name = \"host\", type = \"*const c_void\", doc = \"Host-owned runtime context.\" }",
    );
    fixture.expect_error("must be *mut c_void");

    let mut fixture = Fixture::workspace();
    fixture.mutate("method = \"log\"", "method = \"bad-name\"");
    fixture.expect_error("invalid method");

    let mut fixture = Fixture::workspace();
    fixture.mutate("method = \"register_language_service\"", "method = \"log\"");
    fixture.expect_error("duplicate method");

    let mut fixture = Fixture::workspace();
    fixture.mutate("field = \"log\"", "field = \"missing_field\"");
    fixture.expect_error("maps missing field");

    let mut fixture = Fixture::workspace();
    fixture.mutate("field = \"register_language_service\"", "field = \"log\"");
    fixture.expect_error("maps field `log` twice");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "callback = \"ManjaHostLogFn\"",
        "callback = \"ManjaHostDocumentLengthFn\"",
    );
    fixture.expect_error("must have callback type `ManjaHostDocumentLengthFn`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "name = \"ManjaHostLogFn\"\ndoc = \"Writes one diagnostic/log line.\"\nreturns = \"void\"\nparams = [\n    { name = \"host\", type = \"*mut c_void\", context = true },",
        "name = \"ManjaHostLogFn\"\ndoc = \"Writes one diagnostic/log line.\"\nreturns = \"void\"\nparams = [\n    { name = \"host\", type = \"*mut c_void\" },",
    );
    fixture.expect_error("must have exactly one leading context parameter");

    let mut fixture = Fixture::workspace();
    fixture.mutate("panic = \"ignore\"", "panic = \"error\"");
    fixture.expect_error("uses panic=error but does not return i32");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ field = \"document_length\", callback = \"ManjaHostDocumentLengthFn\", method = \"document_length\", panic = \"error\"",
        "{ field = \"document_length\", callback = \"ManjaHostDocumentLengthFn\", method = \"document_length\", panic = \"ignore\"",
    );
    fixture.expect_error("uses panic=ignore but returns non-void");

    let mut fixture = Fixture::workspace();
    fixture.mutate("panic = \"error\"", "panic = \"mystery\"");
    fixture.expect_error("unknown panic policy");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "    { field = \"document_read\", callback = \"ManjaHostDocumentReadFn\", method = \"document_read\", panic = \"error\", doc = \"Copies document bytes into the caller's buffer.\" },\n",
        "",
    );
    fixture.expect_error("does not map callback field `document_read`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "    { name = \"document_read\", type = \"ManjaHostDocumentReadFn\", doc = \"Copies bytes from a document version into the caller's buffer.\" },\n",
        "    { name = \"document_read\", type = \"ManjaHostDocumentReadFn\", doc = \"Copies bytes from a document version into the caller's buffer.\" },\n    { name = \"extra\", type = \"u32\", doc = \"Unexpected field.\" },\n",
    );
    fixture.expect_error("has unsupported field `extra`");
}

#[test]
fn schema_validates_rust_structs_fields_and_conversion_references() {
    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"BracketPairInfo\"", "name = \"Bad-RustName\"");
    fixture.expect_error("invalid rust struct name");

    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"PluginDescriptor\"", "name = \"BracketPairInfo\"");
    fixture.expect_error("duplicate rust struct");

    let mut fixture = Fixture::workspace();
    fixture.mutate("name = \"BracketPairInfo\"", "name = \"ManjaString\"");
    fixture.expect_error("conflicts with an existing type name");

    let mut fixture = Fixture::workspace();
    fixture.mutate("target = \"bracket pair\"", "target = \" \"");
    fixture.expect_error("missing a target label");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "source = \"ManjaBracketPairV1\"",
        "source = \"MissingStruct\"",
    );
    fixture.expect_error("references unknown source struct");

    let mut fixture = Fixture::workspace();
    fixture.mutate("raw_field = \"descriptor\"", "raw_field = \"bad-name\"");
    fixture.expect_error("invalid raw_field");

    let mut fixture = Fixture::workspace();
    fixture.mutate("header = false\n", "");
    fixture.expect_error("header source ManjaBracketPairV1 is missing `struct_size`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "derives = [\"Clone\", \"Debug\", \"PartialEq\", \"Eq\"]",
        "derives = [\"Clone\", \"Debug\", \"PartialEq\", \"Eq\", \"Hash\"]",
    );
    fixture.expect_error("unsupported derive");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "derives = [\"Clone\", \"Debug\", \"PartialEq\", \"Eq\"]",
        "derives = [\"Clone\", \"Clone\"]",
    );
    fixture.expect_error("duplicate derive");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "fields = [\n    { name = \"open\", from = \"open\", kind = \"string\", doc = \"Opening delimiter.\" },\n    { name = \"close\", from = \"close\", kind = \"string\", doc = \"Closing delimiter.\" },\n]",
        "fields = []",
    );
    fixture.expect_error("must have at least one field");

    let mut fixture = Fixture::workspace();
    fixture.mutate("kind = \"string\"", "kind = \"mystery\"");
    fixture.expect_error("unknown kind");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"open\", from = \"open\", kind = \"string\"",
        "{ name = \"open\", from = \"missing\", kind = \"string\"",
    );
    fixture.expect_error("references missing source field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"id\", from = \"id\", kind = \"string\"",
        "{ name = \"id\", from = \"grammar_abi_version\", kind = \"string\"",
    );
    fixture.expect_error("kind string requires ManjaString source");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"open\", from = \"open\", kind = \"string\"",
        "{ name = \"close\", from = \"open\", kind = \"string\"",
    );
    fixture.expect_error("duplicate field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"id\", from = \"plugin_id\", kind = \"string\"",
        "{ name = \"descriptor\", from = \"plugin_id\", kind = \"string\"",
    );
    fixture.expect_error("conflicts with raw_field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "kind = \"strings\", count = \"extension_count\", doc = \"File extensions without a leading dot.\"",
        "kind = \"strings\", doc = \"File extensions without a leading dot.\"",
    );
    fixture.expect_error("kind strings requires count");

    let mut fixture = Fixture::workspace();
    fixture.mutate("count = \"extension_count\"", "count = \"missing_count\"");
    fixture.expect_error("references missing count field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "count = \"extension_count\"",
        "count = \"grammar_abi_version\"",
    );
    fixture.expect_error("count `grammar_abi_version` must be usize");

    let mut fixture = Fixture::workspace();
    fixture.mutate("item = \"BracketPairInfo\"", "item = \"MissingItem\"");
    fixture.expect_error("references unknown rust struct");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"brackets\", from = \"brackets\", kind = \"structs\"",
        "{ name = \"brackets\", from = \"extensions\", kind = \"structs\"",
    );
    fixture.expect_error("must be *const ManjaBracketPairV1");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"grammar_abi_version\", from = \"grammar_abi_version\", kind = \"copy\"",
        "{ name = \"grammar_abi_version\", from = \"id\", kind = \"copy\"",
    );
    fixture.expect_error("kind copy requires a scalar, pointer, or callback source");

    let mut fixture = Fixture::workspace();
    fixture.mutate("context_field = \"id\"", "context_field = \"version\"");
    fixture.expect_error("must be the first field");

    let mut fixture = Fixture::workspace();
    fixture.mutate("context_field = \"id\"", "context_field = \"bad-name\"");
    fixture.expect_error("invalid context_field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ field = \"display_name\", rule = \"non_empty\"",
        "{ field = \"missing\", rule = \"non_empty\"",
    );
    fixture.expect_error("validate references missing field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ field = \"display_name\", rule = \"non_empty\"",
        "{ field = \"display_name\", rule = \"mystery\"",
    );
    fixture.expect_error("unknown validation rule");

    let mut fixture = Fixture::workspace();
    fixture.mutate("error_field = \"plugin_id\"", "error_field = \"bad-name\"");
    fixture.expect_error("invalid error_field");

    let mut fixture = Fixture::workspace();
    fixture.mutate("status = \"ABI_MISMATCH\"", "status = \"MISSING_STATUS\"");
    fixture.expect_error("unknown status");

    let mut fixture = Fixture::workspace();
    fixture.mutate("min = 13, max = 15", "max = 15");
    fixture.expect_error("requires min");

    let mut fixture = Fixture::workspace();
    fixture.mutate("min = 13, max = 15", "min = 16, max = 15");
    fixture.expect_error("min greater than max");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ field = \"display_name\", rule = \"non_empty\"",
        "{ field = \"display_name\", rule = \"non_empty\", min = 1",
    );
    fixture.expect_error("may only use min/max with range");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ field = \"create_session\", rule = \"callback\" }",
        "{ field = \"create_session\", rule = \"mystery\" }",
    );
    fixture.expect_error("unknown require rule");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ field = \"get_grammar\", rule = \"grammar\"",
        "{ field = \"missing\", rule = \"grammar\"",
    );
    fixture.expect_error("require references missing owned field");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ field = \"create_session\", rule = \"callback\" }",
        "{ field = \"instance\", rule = \"callback\" }",
    );
    fixture.expect_error("must reference a callback");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "message = \"activate function pointer must not be null\"",
        "message = \"\"",
    );
    fixture.expect_error("has empty message");
}

#[test]
fn schema_accessors_expose_service_call_and_reply_metadata() {
    let schema = Fixture::workspace().parsed();
    let syntax = schema
        .find_interface("syntax_service")
        .expect("syntax service interface");
    assert_eq!(syntax.call_enum.as_deref(), Some("SyntaxCall"));
    assert_eq!(syntax.reply_enum.as_deref(), Some("SyntaxReply"));
    let create = schema
        .find_interface_callback(syntax, "create_session")
        .expect("create_session callback");
    let call = create.call.as_ref().expect("create_session call metadata");
    assert_eq!(call.variant, "CreateSession");
    assert_eq!(call.host_param.as_deref(), Some("host"));
    assert_eq!(call.missing, None);
    assert_eq!(call.args.len(), 3);
    assert_eq!(call.args[0].param, "catalog");
    assert_eq!(call.args[0].field, "catalog");
    assert_eq!(call.args[0].kind, "ref");
    assert_eq!(call.reply.variant, "Session");
    assert_eq!(call.reply.kind, "out");
    assert_eq!(call.reply.param.as_deref(), Some("out_session"));
    let destroy = schema
        .find_interface_callback(syntax, "destroy_session")
        .expect("destroy_session callback");
    assert_eq!(
        destroy
            .call
            .as_ref()
            .and_then(|call| call.missing.as_deref()),
        Some("ok")
    );
    assert!(!syntax.multiple);
    let document = schema
        .find_interface("document_service")
        .expect("document service interface");
    assert_eq!(document.call_enum.as_deref(), Some("DocumentCall"));
    assert_eq!(document.reply_enum.as_deref(), Some("DocumentReply"));
    assert!(!document.multiple);
    let read = schema
        .find_interface_callback(document, "read")
        .expect("read callback");
    let reply = &read.call.as_ref().expect("read call metadata").reply;
    assert_eq!(reply.variant, "Read");
    assert_eq!(reply.kind, "buffer");
    assert_eq!(reply.buffer_param.as_deref(), Some("buffer"));
    assert_eq!(reply.capacity_param.as_deref(), Some("capacity"));
    assert_eq!(reply.written_param.as_deref(), Some("out_written"));

    let language = schema
        .find_interface("language_service")
        .expect("language service interface");
    assert_eq!(language.struct_name, "ManjaLanguageServiceV1");
    assert_eq!(language.call_enum.as_deref(), Some("LanguageCall"));
    assert_eq!(language.reply_enum.as_deref(), Some("LanguageReply"));
    assert!(language.multiple);
    let descriptor = schema
        .find_interface_callback(language, "descriptor")
        .expect("descriptor callback");
    let call = descriptor.call.as_ref().expect("descriptor call metadata");
    assert_eq!(call.variant, "Descriptor");
    assert!(call.args.is_empty());
    assert_eq!(call.reply.variant, "Descriptor");
    assert_eq!(call.reply.kind, "out");
    assert_eq!(call.reply.param.as_deref(), Some("out_language"));
    let language_service = schema
        .find_rust_struct("LanguageService")
        .expect("language service conversion");
    assert_eq!(language_service.source, "ManjaLanguageServiceV1");
    assert_eq!(language_service.target, "language service");
    assert_eq!(language_service.derives, ["Clone", "Copy"]);
    assert_eq!(language_service.require.len(), 1);
}

#[test]
fn schema_validates_service_call_and_reply_metadata() {
    let mut fixture = Fixture::workspace();
    fixture.mutate("call_enum = \"SyntaxCall\"", "call_enum = \"Bad-Name\"");
    fixture.expect_error("invalid service call/reply enum names");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "call_enum = \"SyntaxCall\"\nreply_enum = \"SyntaxReply\"",
        "call_enum = \"SyntaxCall\"",
    );
    fixture.expect_error("must define both call_enum and reply_enum");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "call_enum = \"SyntaxCall\"",
        "call_enum = \"PluginDescriptor\"",
    );
    fixture.expect_error("conflicts with an existing type name");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "call_enum = \"SyntaxCall\"\nreply_enum = \"SyntaxReply\"\n",
        "",
    );
    fixture.expect_error("defines callback call metadata without call_enum/reply_enum");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        ", call = { variant = \"DestroySession\", missing = \"ok\", args = [ { param = \"session\", field = \"session\", kind = \"copy\" } ], reply = { variant = \"Done\", kind = \"done\" } }",
        "",
    );
    fixture.expect_error("callback `destroy_session` is missing call metadata");

    let mut fixture = Fixture::workspace();
    fixture.mutate("variant = \"DestroySession\"", "variant = \"Bad-Name\"");
    fixture.expect_error("invalid call variant");

    let mut fixture = Fixture::workspace();
    fixture.mutate("variant = \"ApplyEdit\"", "variant = \"CreateSession\"");
    fixture.expect_error("duplicate call variant");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ param = \"version\", field = \"version\", kind = \"copy\" }",
        "{ param = \"version\", field = \"document\", kind = \"copy\" }",
    );
    fixture.expect_error("has duplicate field `document`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ param = \"version\", field = \"version\", kind = \"copy\" }",
        "{ param = \"document\", field = \"version\", kind = \"copy\" }",
    );
    fixture.expect_error("maps parameter `document` twice");

    let mut fixture = Fixture::workspace();
    fixture.mutate("kind = \"ref\"", "kind = \"mystery\"");
    fixture.expect_error("has unknown kind");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ param = \"catalog\", field = \"catalog\", kind = \"ref\" }",
        "{ param = \"catalog\", field = \"catalog\", kind = \"copy\" }",
    );
    fixture.expect_error("kind copy requires a copyable type");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ param = \"document\", field = \"document\", kind = \"copy\" }, { param = \"version\"",
        "{ param = \"document\", field = \"document\", kind = \"string\" }, { param = \"version\"",
    );
    fixture.expect_error("kind string requires ManjaString");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ param = \"document\", field = \"document\", kind = \"copy\" }, { param = \"version\"",
        "{ param = \"document\", field = \"document\", kind = \"ref\" }, { param = \"version\"",
    );
    fixture.expect_error("kind ref requires a pointer to a struct");

    let mut fixture = Fixture::workspace();
    fixture.mutate("host_param = \"host\"", "host_param = \"missing\"");
    fixture.expect_error("host_param `missing` is not a callback parameter");

    let mut fixture = Fixture::workspace();
    fixture.mutate("host_param = \"host\"", "host_param = \"catalog\"");
    fixture.expect_error("conflicts with another parameter role");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"host\", type = \"*const ManjaHostApiV1\" }",
        "{ name = \"host\", type = \"*const ManjaString\" }",
    );
    fixture.expect_error("must be *const ManjaHostApiV1");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "reply = { variant = \"Session\", kind = \"out\", param = \"out_session\" }",
        "reply = { variant = \"Session\", kind = \"mystery\", param = \"out_session\" }",
    );
    fixture.expect_error("has unknown reply kind");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "reply = { variant = \"Session\", kind = \"out\", param = \"out_session\" }",
        "reply = { variant = \"Session\", kind = \"out\" }",
    );
    fixture.expect_error("out reply requires param");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "out_session\", type = \"*mut ManjaSession\" }",
        "out_session\", type = \"ManjaSession\" }",
    );
    fixture.expect_error("must be a mutable pointer");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "out_session\", type = \"*mut ManjaSession\" }",
        "out_session\", type = \"*mut ManjaByteRange\" }",
    );
    fixture.expect_error("must point to a scalar or scalar alias");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "{ name = \"out_language\", type = \"*mut *const ManjaLanguageDescriptorV1\" }",
        "{ name = \"out_language\", type = \"*mut *mut c_void\" }",
    );
    let pointer_out = fixture.parsed();
    let language = pointer_out
        .find_interface("language_service")
        .expect("mutated language service");
    assert!(language.multiple);
    let descriptor = pointer_out
        .find_callback("ManjaLanguageDescriptorFn")
        .expect("descriptor callback");
    assert_eq!(descriptor.params[1].abi_type, "*mut *mut c_void");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "name = \"host\"\nstruct_name = \"ManjaHostApiV1\"",
        "name = \"host\"\nmultiple = true\nstruct_name = \"ManjaHostApiV1\"",
    );
    fixture.expect_error("sets multiple without call_enum/reply_enum");

    let mut fixture = Fixture::workspace();
    fixture.mutate("multiple = true", "multiple = \"yes\"");
    fixture.expect_error("parse failed");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "trait_name = \"LanguageServiceHandler\"",
        "trait_name = \"OtherLanguageHandler\"",
    );
    fixture.expect_error("missing required handler interface `LanguageServiceHandler`");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "reply = { variant = \"Read\", kind = \"buffer\", buffer_param = \"buffer\", capacity_param = \"capacity\", written_param = \"out_written\" }",
        "reply = { variant = \"Read\", kind = \"buffer\", capacity_param = \"capacity\", written_param = \"out_written\" }",
    );
    fixture.expect_error("buffer reply requires buffer_param");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "capacity_param = \"capacity\"",
        "capacity_param = \"missing\"",
    );
    fixture.expect_error("must also be a call arg");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "reply = { variant = \"Read\", kind = \"buffer\",",
        "reply = { variant = \"Length\", kind = \"buffer\",",
    );
    fixture.expect_error("duplicate reply variant `Length`");

    let mut fixture = Fixture::workspace();
    fixture.mutate("missing = \"ok\"", "missing = \"mystery\"");
    fixture.expect_error("unknown missing policy");

    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "call = { variant = \"DestroySession\", missing = \"ok\", args = [ { param = \"session\", field = \"session\", kind = \"copy\" } ], reply = { variant = \"Done\", kind = \"done\" } }",
        "call = { variant = \"DestroySession\", missing = \"ok\", args = [ { param = \"session\", field = \"session\", kind = \"copy\" } ], reply = { variant = \"Length\", kind = \"out\", param = \"session\" } }",
    );
    fixture.expect_error("missing=ok requires a done reply");

    let source = Fixture::workspace_source();
    let start = source
        .find("[[rust_structs]]\nname = \"SyntaxService\"")
        .expect("syntax rust struct start");
    let end = source
        .find("[[rust_structs]]\nname = \"DocumentService\"")
        .expect("document rust struct start");
    let without_syntax = format!("{}{}", &source[..start], &source[end..]);
    Fixture::from_source(without_syntax)
        .expect_error("requires an owned rust struct sourced from ManjaSyntaxServiceV1");
}
