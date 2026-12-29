use super::*;


#[repr(C)]
pub(super) struct ManjaBracketPairV1 {
    pub(super) open:  ManjaString,
    pub(super) close:  ManjaString,
}
