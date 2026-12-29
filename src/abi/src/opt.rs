#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct OptF32 {
    pub present: bool,
    pub value: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct OptU32 {
    pub present: bool,
    pub value: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct OptU64 {
    pub present: bool,
    pub value: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct OptI64 {
    pub present: bool,
    pub value: i64,
}
