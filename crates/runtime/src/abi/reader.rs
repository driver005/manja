use super::*;

use crate::consts::{MAX_ARRAY_ITEMS, MAX_STRING_BYTES};

/// Reads borrowed ABI strings and arrays into owned storage.
pub(crate) struct AbiReader;

impl AbiReader {
    pub(crate) unsafe fn string(value: ManjaString, field: &str) -> Result<String, i32> {
        if value.len == 0 {
            return Ok(String::new());
        }
        if value.data.is_null() {
            let _ = field;
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        if value.len > MAX_STRING_BYTES {
            return Err(ManjaStatus::LIMIT);
        }
        // SAFETY: the plugin owns a readable buffer of `len` bytes for the
        // duration of the call, as required by the C ABI.
        let bytes = unsafe { std::slice::from_raw_parts(value.data.cast::<u8>(), value.len) };
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| ManjaStatus::INVALID_ARGUMENT)
    }

    pub(crate) unsafe fn strings(
        pointer: *const ManjaString,
        count: usize,
        field: &str,
    ) -> Result<Vec<String>, i32> {
        if count == 0 {
            return Ok(Vec::new());
        }
        if pointer.is_null() {
            let _ = field;
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        if count > MAX_ARRAY_ITEMS {
            return Err(ManjaStatus::LIMIT);
        }
        // SAFETY: plugin supplies an array of `count` ManjaString values.
        let values = unsafe { std::slice::from_raw_parts(pointer, count) };
        let mut output = Vec::with_capacity(count);
        for value in values {
            output.push(unsafe { Self::string(*value, field)? });
        }
        Ok(output)
    }
}
