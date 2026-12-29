//! Tells which moment of its virtual time a page is drawn at, and what is not known about it.

use super::verification::{
    TIMER_DRAIN_INCOMPLETE, never_settled_time_dependent, never_settled_time_dependent_diagnostic,
};
use dui_core::source_model as sm;
use serde_json::Value;

/// Diagnostic code of a page that is drawn before the end of its work. It is a label of the
/// state: the page is drawn exactly as it stood at that time.
const SHOWN_BEFORE_THE_END: &str = "shown-before-the-end";

/// Marks an element that a late timer changed.
pub(super) const TIME_DEPENDENT_PROP: &str = "data-dui-time-dependent";

/// Removes the marks of late changes from a page that is shown after its last change. They only
/// keep the last size of an element from answering a script that measured it earlier. Says
/// whether there was any.
pub(super) fn forget_late_changes(execution: &Value, model: &mut sm::SourceModel) -> bool {
    fn forget(node: &mut sm::Node) -> bool {
        let mut found = false;
        if let sm::Node::Element(element) = node {
            found = element.props.remove(TIME_DEPENDENT_PROP).is_some();
        }
        for child in node.children_mut() {
            found |= forget(child);
        }
        found
    }
    if execution["timeStates"]["shown"] != "last-change" {
        return false;
    }
    let mut found = false;
    for component in &mut model.components {
        found |= forget(&mut component.root);
    }
    found
}

/// Keep the selected snapshot separate from the final queue. A later callback
/// can drain a timer without changing what was pending in the shown document.
/// Only project counts, never the request URLs, bodies or script keyframes.
pub(super) fn timing_evidence(execution: &Value) -> Option<Value> {
    let times = execution.get("timeStates")?;
    let selected = &times["selection"];
    let settle = &execution["settle"];
    Some(serde_json::json!({
        "settled": execution["settled"].as_bool()?,
        "settleMs": settle["virtualTime"].as_u64(),
        "shown": times["shown"].as_str(),
        "selectedMs": selected["timeMs"].as_u64(),
        "quietMs": selected["quietMs"].as_u64(),
        "pendingRequests": execution["network"]["pending"].as_array().map(Vec::len),
        "scriptAnimations": execution["scriptAnimationCount"].as_u64(),
        "recordedEffects": execution["scriptEffects"].as_array().map(Vec::len),
        "drain": {
            "pendingTimers": settle["pendingTimers"].as_u64(),
            "unfinishedFromMs": times["unfinishedFromMs"].as_u64(),
            "capped": times["capped"].as_bool(),
            "beyondHorizon": times["beyondHorizon"].as_bool(),
        },
    }))
}

/// Reports a run that never settled, or one whose timers a drain bound cut off.
pub(super) fn unfinished_time_diagnostic(execution: &Value) -> Option<sm::Diagnostic> {
    if never_settled_time_dependent(execution) {
        return Some(never_settled_time_dependent_diagnostic(execution));
    }
    if execution["settled"] != true || !execution["timeStates"]["selection"].is_null() {
        return None;
    }
    let due = execution["timeStates"]["unfinishedFromMs"].as_u64()?;
    let pending = execution["settle"]["pendingTimers"].as_u64().unwrap_or(0);
    Some(sm::Diagnostic {
        code: TIMER_DRAIN_INCOMPLETE.into(),
        location: None,
        message: format!(
            "A drain bound stopped execution with {pending} virtual task(s) pending, the earliest due at {due} ms inside the time-state horizon. The combined document is drawn but may lack their effects, so the whole screen is unverified ({TIMER_DRAIN_INCOMPLETE}). Only completed deadlines are offered or selectable."
        ),
    })
}

/// Labels a page that goes on changing after the shown moment or still waits for an answer, such
/// as one that shows a spinner.
pub(super) fn shown_moment_diagnostic(execution: &Value) -> Option<sm::Diagnostic> {
    let times = &execution["timeStates"];
    let shown = times["shown"].as_str()?;
    let at = times["selection"]["timeMs"].as_u64()?;
    let waiting = execution["network"]["pending"]
        .as_array()
        .map_or(0, Vec::len);
    let changes = shown != "last-change";
    if !changes && waiting == 0 {
        return None;
    }
    let mut message = format!("The page is shown as it stood at {at} ms.");
    if changes {
        message.push_str(" It goes on changing after that.");
    }
    if waiting > 0 {
        message.push_str(&format!(
            " {waiting} request(s) had no answer yet, so it may show that it is loading."
        ));
    }
    Some(sm::Diagnostic {
        code: SHOWN_BEFORE_THE_END.to_owned(),
        location: None,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::shown_moment_diagnostic;
    use serde_json::json;

    fn message(shown: &str, pending: &[&str]) -> Option<String> {
        let execution = json!({
            "timeStates": {"shown": shown, "selection": {"timeMs": 500}},
            "network": {"pending": pending},
        });
        shown_moment_diagnostic(&execution).map(|diagnostic| diagnostic.message)
    }

    #[test]
    fn only_a_page_shown_before_its_end_has_a_label() {
        assert_eq!(message("last-change", &[]), None);
        let changing = message("settled", &[]).expect("a label");
        assert!(changing.contains("500 ms") && changing.contains("goes on changing"));
        assert!(message("rest", &[]).is_some());
        let waiting = message("last-change", &["/api"]).expect("a label");
        assert!(waiting.contains("1 request(s)") && !waiting.contains("goes on changing"));
    }
}
