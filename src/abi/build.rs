use std::{env, fs, path::PathBuf};

const REQUIRED_TYPES: [&str; 26] = [
    "PluginRootV1",
    "PluginHelloV1",
    "PluginInfoV1",
    "PluginAspectV1",
    "PluginAspect",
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

/// Remove comments and whitespace so the layout hash only reflects the
/// types, fields, and signatures that define the ABI.
fn strip_noise(header: &str) -> String {
    let mut out = String::with_capacity(header.len());
    let mut chars = header.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for c in chars.by_ref() {
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
            }
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    out
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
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

    // Fingerprint the ABI: any change to types, fields, or signatures
    // changes the hash, and the gate rejects mismatched plugins at load.
    let hash = fnv1a64(strip_noise(&header).as_bytes());
    let mut header = header;
    header.push_str(&format!(
        "\n/** FNV-1a-64 of this header with comments and whitespace stripped. */\n\
         #define AGENT_ABI_LAYOUT_HASH UINT64_C(0x{hash:016x})\n"
    ));

    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("layout.rs"),
        format!("pub const LAYOUT_HASH: u64 = {hash};\n"),
    )
    .expect("write layout hash");

    println!("cargo:rustc-env=ABI_LAYOUT_HASH={hash:#x}");

    let changed = fs::read_to_string(&target)
        .map(|current| current != header)
        .unwrap_or(true);

    if changed {
        fs::create_dir_all(target.parent().unwrap()).expect("create include directory");
        fs::write(&target, &header).expect("write C ABI header");
    }
}
