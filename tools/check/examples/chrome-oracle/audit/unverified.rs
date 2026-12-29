//! Executions whose screen is no fact, so none of its rows is evidence.

use crate::{
    alignment::Node,
    js::{items, literal},
};
use serde_json::Value;

/// How the rows of an unverified screen are told and counted.
pub struct Unverified {
    pub code: &'static str,
    pub reason: &'static str,
    pub count: &'static str,
}

const fn unverified(code: &'static str, reason: &'static str, count: &'static str) -> Unverified {
    Unverified {
        code,
        reason,
        count,
    }
}

/// Application code received a layout answer nothing proves before settle (#922).
const LAYOUT_READ: Unverified = unverified(
    "layout-read-unknown",
    "layout read unknown",
    "unverifiedLayoutReadUnknown",
);

/// The codes of `executed_verification` in crates/dui.
pub static UNVERIFIED: [Unverified; 8] = [
    LAYOUT_READ,
    // The document never became quiet (#1001).
    unverified(
        "never-settled-time-dependent",
        "never-settled time-dependent",
        "unverifiedNeverSettledTimeDependent",
    ),
    // Work due inside the time states never ran (#1479).
    unverified(
        "timer-drain-incomplete",
        "timer drain incomplete",
        "unverifiedTimerDrainIncomplete",
    ),
    unverified(
        "script-animation-unverified",
        "script animation not interpolated",
        "unverifiedScriptAnimation",
    ),
    // The execution used random values no seed reaches.
    unverified(
        "random-values-unseeded",
        "random values without a seed",
        "unverifiedRandomValues",
    ),
    unverified(
        "shadow-root-unresolved",
        "shadow root unresolved",
        "unverifiedShadowRoot",
    ),
    unverified(
        "executed-runs-differ",
        "two runs differ",
        "unverifiedRunsDiffer",
    ),
    unverified(
        "dialog-presentation-unverified",
        "dialog presentation unverified",
        "unverifiedDialogPresentation",
    ),
];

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
                .then_some(&LAYOUT_READ)
        })
}
