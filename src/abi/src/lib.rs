pub mod bytes;
pub mod hostops;
pub mod id;
pub mod ops;
pub mod opt;
pub mod root;
pub mod status;
pub mod string;
pub mod types;
pub mod value;
pub mod version;

/// Hidden contract for the `#[abi::driver]` macro: one provider trait per
/// aspect, each exposing the plugin's static ops table.
pub mod __private {
    pub trait ModelOpsProvider {
        const OPS: crate::ModelOpsV1;
    }
    pub trait EmbeddingOpsProvider {
        const OPS: crate::EmbeddingOpsV1;
    }
    pub trait ToolOpsProvider {
        const OPS: crate::ToolOpsV1;
    }
    pub trait MemoryOpsProvider {
        const OPS: crate::MemoryOpsV1;
    }
    pub trait ContextOpsProvider {
        const OPS: crate::ContextOpsV1;
    }
    pub trait ChannelOpsProvider {
        const OPS: crate::ChannelOpsV1;
    }
    pub trait PolicyOpsProvider {
        const OPS: crate::PolicyOpsV1;
    }
    pub trait StrategyOpsProvider {
        const OPS: crate::StrategyOpsV1;
    }
    pub trait ObserverOpsProvider {
        const OPS: crate::ObserverOpsV1;
    }
    pub trait WorkspaceOpsProvider {
        const OPS: crate::WorkspaceOpsV1;
    }
    pub trait ExecutorOpsProvider {
        const OPS: crate::ExecutorOpsV1;
    }
    pub trait KnowledgeOpsProvider {
        const OPS: crate::KnowledgeOpsV1;
    }
    pub trait SubagentOpsProvider {
        const OPS: crate::SubagentOpsV1;
    }
    pub trait SessionOpsProvider {
        const OPS: crate::SessionOpsV1;
    }
    pub trait TurnOpsProvider {
        const OPS: crate::TurnOpsV1;
    }
}

pub use abi_macro::{driver, plugin};
pub use bytes::Bytes;
pub use hostops::*;
pub use id::*;
pub use ops::*;
pub use opt::*;
pub use root::*;
pub use status::*;
pub use string::Str;
pub use types::*;
pub use value::*;
pub use version::Version;
