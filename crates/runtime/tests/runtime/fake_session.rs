use super::*;

pub(super) struct FakeSession {
    pub(super) document: u64,
    pub(super) version: u64,
    pub(super) length: u64,
    pub(super) host: *const ManjaHostApiV1,
}
