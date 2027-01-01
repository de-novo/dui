//! What the live values ask Node about texts, numbers and lists.
use super::*;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    pub(super) safe fn deep_equal(x: Js, y: Js) -> bool;
    pub(super) safe fn array_length(x: Js) -> u32;
    pub(super) safe fn is_string(value: Js) -> bool;
    pub(super) safe fn as_number(value: Js) -> f64;
    pub(super) safe fn extend(target: Js, source: Js);
    safe fn byte_length(value: Js) -> usize;
    fn read_bytes(value: Js, target: *mut u8, len: usize);
}
pub(super) fn string_value(value: Js) -> String {
    let mut buffer = vec![0; byte_length(value)];
    // Node fills exactly the negotiated length before returning.
    unsafe { read_bytes(value, buffer.as_mut_ptr(), buffer.len()) }
    String::from_utf8(buffer).unwrap_or_default()
}
