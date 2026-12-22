//! Summarizes how long the captures of a run took.

use serde_json::{Value, json};

/// Capture phases in `cell.timing`, in the order a capture runs them.
const TIMING_PHASES: [&str; 6] = [
    "navigateMs",
    "settleMs",
    "screenshotMs",
    "snapshotMs",
    "overlaysMs",
    "keyboardMs",
];

/// Run-level timing: wall time, per-phase totals over captured cells, and the slowest cells.
pub(super) fn timing_summary(cells: &Value, wall: std::time::Duration) -> Value {
    let timed: Vec<&Value> = cells
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["timing"].is_object())
        .collect();
    let total = |key: &str| -> u64 { timed.iter().filter_map(|c| c["timing"][key].as_u64()).sum() };
    let mut totals = serde_json::Map::new();
    for phase in TIMING_PHASES.iter().chain(["totalMs"].iter()) {
        totals.insert((*phase).to_owned(), json!(total(phase)));
    }
    let slowest_phase = TIMING_PHASES
        .iter()
        .max_by_key(|phase| total(phase))
        .map(|phase| phase.trim_end_matches("Ms"));
    let mut slowest: Vec<&Value> = timed.clone();
    slowest.sort_by_key(|c| std::cmp::Reverse(c["timing"]["totalMs"].as_u64().unwrap_or(0)));
    json!({
        "wallMs": wall.as_millis() as u64,
        "capturedCells": timed.len(),
        "totals": totals,
        "slowestPhase": slowest_phase,
        "slowestCells": slowest
            .iter()
            .take(5)
            .map(|c| json!({"path": c["path"], "width": c["width"], "state": c["state"], "totalMs": c["timing"]["totalMs"]}))
            .collect::<Vec<_>>(),
    })
}
