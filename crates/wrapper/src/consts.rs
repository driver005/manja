//! Generator-wide constants.

use crate::support::RustSupport;

/// Prefix shared by every generated file.
impl RustSupport {
    pub(crate) const GENERATED_PREFIX: &'static str = "// @generated";
}

/// ABI structs required by the runtime contract.
pub(crate) const REQUIRED_STRUCTS: &[&str] = &[
    "ManjaString",
    "ManjaByteRange",
    "ManjaBracketPairV1",
    "ManjaLanguageDescriptorV1",
    "ManjaLanguageCatalogV1",
    "ManjaEditDeltaV1",
    "ManjaHighlightSpanV1",
    "ManjaHighlightSinkV1",
    "ManjaSyntaxServiceV1",
    "ManjaDocumentServiceV1",
    "ManjaLanguageServiceV1",
    "ManjaHostApiV1",
    "ManjaPluginDescriptorV1",
];
