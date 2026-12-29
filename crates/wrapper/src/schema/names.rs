//! Name tables used to validate ABI type references.

use std::collections::HashSet;

/// Names of every declared ABI type that can be referenced by name.
#[derive(Debug, Clone)]
pub(crate) struct NameTables<'a> {
    /// Declared struct names.
    pub(crate) structs: HashSet<&'a str>,
    /// Declared alias names.
    pub(crate) aliases: HashSet<&'a str>,
    /// Declared callback names.
    pub(crate) callbacks: HashSet<&'a str>,
}

impl<'a> NameTables<'a> {
    /// Creates empty name tables.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            structs: HashSet::new(),
            aliases: HashSet::new(),
            callbacks: HashSet::new(),
        }
    }

    /// Consumes the tables; they are a pure index with no external resources.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}
}
