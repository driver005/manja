use super::*;

pub(super) struct NameTables<'a> {
    pub(super) structs: HashSet<&'a str>,
    pub(super) aliases: HashSet<&'a str>,
    pub(super) callbacks: HashSet<&'a str>,
}
