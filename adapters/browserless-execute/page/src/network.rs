//! Requests of the page: their facts, what the selected state and the build answer, and the record of
//! both. `fetch` and `XMLHttpRequest` share it.
pub mod declared;
pub mod facts;
mod keys;
mod missing;
#[path = "../../network/resources/path.rs"]
mod path;
pub mod picture;
pub mod record;
pub mod rules;
pub mod served;
mod sheet;
pub mod sheets;
pub mod stored;

/// Reads the values of the host now. One whose first use ends with a used up stack is lost for good.
pub fn prepare() {
    declared::prepare();
    stored::prepare();
    record::prepare();
}

pub fn is_same(one: &wasm_bindgen::JsValue, other: &wasm_bindgen::JsValue) -> bool {
    one == other
}

pub use sheet::stylesheet_owner;
