//! Executions whose screen is no fact, so none of its rows is evidence.

use crate::{
    alignment::Node,
    js::{items, literal},
};
use serde_json::Value;

mod codes;
pub use codes::{UNVERIFIED, Unverified};

/// Why the screen is unverified. A document with a tainted layout read may put any node on a
/// branch Chrome never takes, and one that never settled keeps values that depend on where the
/// drain bound fell, so this covers every row.
pub fn of_screen(model: &Value, nodes: &[Node<'_>]) -> Option<&'static Unverified> {
    items(&model["diagnostics"])
        .iter()
        .find_map(|diagnostic| {
            UNVERIFIED
                .iter()
                .find(|known| diagnostic["code"] == known.code)
        })
        .or_else(|| {
            nodes
                .iter()
                .any(|node| {
                    node.value["kind"] == "element"
                        && literal(&node.value["props"]["data-dui-layout-read"])
                            .is_some_and(|value| value == "unknown")
                })
                .then_some(&codes::LAYOUT_READ)
        })
}
