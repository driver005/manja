//! Validation helpers for C ABI descriptors crossing into the host.

use std::mem;
use std::ptr;

use abi::{
    ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1, ManjaStatus, ManjaString,
    ManjaSyntaxServiceV1, PluginAbi,
};

use crate::error::RuntimeError;
use crate::manifest::PluginIds;

pub(crate) use crate::types::{CopiedPluginDescriptor, ValidatedLanguage};

pub(crate) use reader::AbiReader;
mod reader;
use versions::DescriptorVersions;
mod versions;
pub(crate) use validator::PluginDescriptorValidator;
mod validator;
pub(crate) use language::LanguageDescriptorReader;
mod language;
pub(crate) use syntax::SyntaxServiceReader;
mod syntax;

#[cfg(test)]
#[path = "../tests/abi.rs"]
mod tests;
