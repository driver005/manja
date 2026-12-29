use crate::{Str, Usage};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FloatSlice {
    pub ptr: *const f32,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EmbedRequest {
    pub model: Str,
    pub inputs: *const Str,
    pub inputs_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EmbedResponse {
    pub embeddings: *const FloatSlice,
    pub embeddings_len: usize,
    pub usage: *const Usage,
}
