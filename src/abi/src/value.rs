use crate::Str;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueTag {
    Null = 0,
    Bool = 1,
    I64 = 2,
    F64 = 3,
    String = 4,
    Array = 5,
    Object = 6,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ValueArray {
    pub items: *const Value,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ValueObject {
    pub entries: *const KeyValue,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeyValue {
    pub key: Str,
    pub value: *const Value,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ValueData {
    pub boolean: bool,
    pub integer: i64,
    pub number: f64,
    pub string: Str,
    pub array: ValueArray,
    pub object: ValueObject,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Value {
    pub tag: ValueTag,
    pub data: ValueData,
}
