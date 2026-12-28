//! Primitive control facts cross the worker boundary one call at a time.
use super::{TEXT, form_data, month, range_input, range_state};

#[unsafe(no_mangle)]
pub extern "C" fn dui_month(value: f64) -> i32 {
    let Some(text) = month::serialize(value) else {
        return -1;
    };
    TEXT.with_borrow_mut(|bytes| bytes[..text.len()].copy_from_slice(text.as_bytes()));
    text.len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_form_data(operation: u32, fact: u32, length: usize) -> u32 {
    TEXT.with_borrow(|bytes| form_data::step(operation, fact, bytes.get(..length)))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_range_mode(length: usize) -> u32 {
    TEXT.with_borrow(|bytes| range_state::classify(bytes.get(..length)))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_input_number(mode: u32, value: f64) -> u32 {
    range_state::number_write(mode, value)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_range_action(
    operation: u32,
    mode: u32,
    length: usize,
    namespaced: bool,
    dirty: bool,
    remembered: bool,
) -> u32 {
    TEXT.with_borrow(|bytes| {
        range_state::action(
            operation,
            mode,
            bytes.get(..length),
            namespaced,
            dirty,
            remembered,
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_range_parse(length: usize, step: bool) -> f64 {
    TEXT.with_borrow(|bytes| range_input::parse(bytes.get(..length), step))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_range(
    operation: u32,
    min: f64,
    max: f64,
    step: f64,
    default_value: f64,
    value: f64,
    count: i32,
) -> f64 {
    range_input::select(operation, [min, max, step, default_value], value, count)
}
