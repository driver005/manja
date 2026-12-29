use std::{env, fs, path::PathBuf};

const REQUIRED_TYPES: [&str; 22] = [
    "PluginOpsV1",
    "ModelOpsV1",
    "EmbeddingOpsV1",
    "ToolOpsV1",
    "MemoryOpsV1",
    "ContextOpsV1",
    "ChannelOpsV1",
    "PolicyOpsV1",
    "StrategyOpsV1",
    "ObserverOpsV1",
    "WorkspaceOpsV1",
    "ExecutorOpsV1",
    "KnowledgeOpsV1",
    "SubagentOpsV1",
    "SessionOpsV1",
    "TurnOpsV1",
    "ModelRequest",
    "ModelResponse",
    "CallInfoV1",
    "EffectRequest",
    "EffectLease",
    "StreamSinkV1",
];

fn config() -> cbindgen::Config {
    let mut config = cbindgen::Config::default();
    config.language = cbindgen::Language::C;
    config.cpp_compat = true;
    config.include_guard = Some("AGENT_ABI_H".to_owned());
    config.pragma_once = true;
    config.style = cbindgen::Style::Both;
    config.documentation_style = cbindgen::DocumentationStyle::Doxy;
    config.enumeration.prefix_with_name = true;
    config.export.include = REQUIRED_TYPES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    config.export.item_types = vec![
        cbindgen::ItemType::Enums,
        cbindgen::ItemType::Structs,
        cbindgen::ItemType::Unions,
        cbindgen::ItemType::Typedefs,
        cbindgen::ItemType::OpaqueItems,
        cbindgen::ItemType::Functions,
    ];
    config
}

fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let generated = PathBuf::from(env::var("OUT_DIR").unwrap()).join("abi.h");
    let target = manifest_dir.join("include/abi.h");

    cbindgen::Builder::new()
        .with_crate(&manifest_dir)
        .with_config(config())
        .generate()
        .expect("generate C ABI header")
        .write_to_file(&generated);

    let header = fs::read_to_string(&generated).expect("read generated header");

    for symbol in REQUIRED_TYPES {
        assert!(
            header.contains(symbol),
            "missing {symbol} in generated C ABI header"
        );
    }

    let changed = fs::read_to_string(&target)
        .map(|current| current != header)
        .unwrap_or(true);

    if changed {
        fs::create_dir_all(target.parent().unwrap()).expect("create include directory");
        fs::write(&target, header).expect("write C ABI header");
    }
}
