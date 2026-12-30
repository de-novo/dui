//! Owns the verification status and the labels that tell how an expansion was drawn.

use super::{backend_requests::MOCKED_ANSWERS, evidence_props::literal};
use dui_core::source_model::{self as sm};
use serde_json::{Value, json};

pub(super) const SHADOW_ROOT_UNRESOLVED: &str = "shadow-root-unresolved";

/// Per-element marker for the layout-read taint (#922). Declarations stay as observed, so the
/// executed screen is still drawn styled; the screen-level `layout-read-unknown` diagnostic makes
/// it `unverified`, and the oracle audit and geometry comparison exclude every row of it.
const LAYOUT_READ_TAINT_ATTRIBUTE: &str = "data-dui-layout-read";
/// Diagnostic code and `unverified` reason of a layout-read-tainted settled screen.
pub(super) const LAYOUT_READ_UNKNOWN: &str = "layout-read-unknown";
/// Diagnostic code and `unverified` reason of an execution that used random values no seed
/// reaches. Such a value can decide any branch, so another run may draw another screen.
pub(super) const RANDOM_VALUES_UNSEEDED: &str = "random-values-unseeded";
/// Two runs of a static document with the same input that do not give the same page.
pub(super) const EXECUTED_RUNS_DIFFER: &str = "executed-runs-differ";
pub(super) const SCRIPT_ANIMATION_UNVERIFIED: &str = "script-animation-unverified";
/// Diagnostic code and `unverified` reason of the combined output of an execution that never
/// reached the quiet-settle condition. The per-element `time-dependent` markers still explain
/// which observed mutations participate, but timer chains can change text, attributes, structure,
/// and styles; the model has no per-value unresolved form for all of those facts, so the whole
/// screen is not verification evidence.
pub(super) const NEVER_SETTLED_TIME_DEPENDENT: &str = "never-settled-time-dependent";
/// #1479: a drain bound stopped a settled execution while virtual work due inside the time-state
/// horizon was still pending. Such work never ran, so the combined document carries no
/// `time-dependent` mark for the values it would change. Work due only past the horizon is the
/// explicit `beyondHorizon` limit instead.
pub(super) const TIMER_DRAIN_INCOMPLETE: &str = "timer-drain-incomplete";

pub(super) fn never_settled_time_dependent(execution: &Value) -> bool {
    execution.get("settled") == Some(&Value::Bool(false))
        && execution.get("completedWithoutFatalError") == Some(&Value::Bool(true))
        && execution
            .pointer("/timeStates/selection")
            .is_none_or(Value::is_null)
}

pub(super) fn never_settled_time_dependent_diagnostic(execution: &Value) -> sm::Diagnostic {
    let pending = execution
        .pointer("/settle/pendingTimers")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    sm::Diagnostic {
        code: NEVER_SETTLED_TIME_DEPENDENT.to_owned(),
        location: None,
        message: format!(
            "The document never reached the 500 ms DOM-quiet condition before a drain bound ({pending} timer(s) still pending). Timer or animation-frame chains can change text, attributes, structure, and styles after that bound, so the final observed document is drawn but the whole screen is unverified ({NEVER_SETTLED_TIME_DEPENDENT}); no row of it is compared."
        ),
    }
}

/// Non-finite layout answers the settled execution handed to application code: how many,
/// per API, and the first one. `None` when every answer was finite.
#[derive(Debug)]
pub(super) struct LayoutReadTaint {
    count: u64,
    apis: Vec<(String, u64)>,
    first_api: Option<String>,
    first_xpath: Option<String>,
}

pub(super) fn non_finite_layout_answers(execution: &Value) -> Option<LayoutReadTaint> {
    let answers = execution
        .get("measurementReads")
        .and_then(|reads| reads.get("nonFiniteAnswers"))?;
    let count = answers.get("count").and_then(Value::as_u64).unwrap_or(0);
    if count == 0 {
        return None;
    }
    let apis = answers
        .get("apis")
        .and_then(Value::as_object)
        .map(|apis| {
            apis.iter()
                .map(|(api, count)| (api.clone(), count.as_u64().unwrap_or(0)))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let first = answers.get("first");
    Some(LayoutReadTaint {
        count,
        apis,
        first_api: first
            .and_then(|first| first.get("api"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        first_xpath: first
            .and_then(|first| first.get("xpath"))
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// The taint covers the whole settled document. A non-finite answer can be stored and used
/// later by any code on any node, and it can make the code skip a mutation it would have made
/// in Chrome, so neither the read element, nor the nodes mutated after the read, nor the
/// subtree committed in the same task bounds what the answer influenced.
pub(super) fn stamp_layout_read_taint(node: &mut Value) {
    if node.get("kind").and_then(Value::as_str) == Some("element")
        && let Some(props) = node.get_mut("props").and_then(Value::as_object_mut)
    {
        props.insert(
            LAYOUT_READ_TAINT_ATTRIBUTE.into(),
            literal(Value::String("unknown".to_owned())),
        );
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            stamp_layout_read_taint(child);
        }
    }
}

pub(super) fn layout_read_taint_message(taint: &LayoutReadTaint) -> String {
    let apis = taint
        .apis
        .iter()
        .map(|(api, count)| format!("{api} x{count}"))
        .collect::<Vec<_>>()
        .join(", ");
    let first = match (&taint.first_api, &taint.first_xpath) {
        (Some(api), Some(xpath)) => format!(" The first was {api} on {xpath}."),
        (Some(api), None) => format!(" The first was {api}."),
        _ => String::new(),
    };
    format!(
        "Application code received {} unproven layout answer(s) before settle ({apis}).{first} A branch taken on such an answer is not a fact, and it can change or leave unchanged any node, so the settled screen is unverified ({LAYOUT_READ_UNKNOWN}): its observed styles are drawn, and no row of it is compared.",
        taint.count
    )
}

/// The diagnostics that make an executed screen unverified. The page that draws a model and the
/// comparisons with Chrome read the same codes from
/// `adapters/render-web/src/browser/unverified-executions.ts`.
const UNVERIFIED_EXECUTIONS: [&str; 8] = [
    LAYOUT_READ_UNKNOWN,
    NEVER_SETTLED_TIME_DEPENDENT,
    TIMER_DRAIN_INCOMPLETE,
    SCRIPT_ANIMATION_UNVERIFIED,
    RANDOM_VALUES_UNSEEDED,
    SHADOW_ROOT_UNRESOLVED,
    EXECUTED_RUNS_DIFFER,
    "dialog-presentation-unverified",
];

/// Screen verification of an executed expansion: `unverified` when execution evidence cannot
/// bound the values it drew (#922 layout reads, #1001 never-settled combined output, #1479
/// unfinished deadlines, random values without a seed), else
/// `None`. The status is design-v0 `VerificationStatus`; the cell itself is never marked verified
/// here.
pub fn executed_verification(expanded_model: &Value) -> Option<Value> {
    let diagnostic = expanded_model
        .get("diagnostics")
        .and_then(Value::as_array)?
        .iter()
        .find(|diagnostic| {
            (diagnostic.get("code").and_then(Value::as_str))
                .is_some_and(|code| UNVERIFIED_EXECUTIONS.contains(&code))
        })?;
    let reason = diagnostic.get("code").and_then(Value::as_str)?;
    Some(json!({
        "status": "unverified",
        "reason": reason,
        "detail": diagnostic.get("message").cloned().unwrap_or(Value::Null),
    }))
}

pub fn label_fallback(expanded_model: &mut Value, reason: &str) {
    if !expanded_model
        .get("diagnostics")
        .is_some_and(Value::is_array)
    {
        expanded_model["diagnostics"] = json!([]);
    }
    if let Some(diagnostics) = expanded_model
        .get_mut("diagnostics")
        .and_then(Value::as_array_mut)
    {
        diagnostics.push(json!({
            "code":"execution-failed",
            "message":format!("{reason}; static expansion used as the labelled fallback")
        }));
    }
}

/// Adds the mocked values the model does not have yet.
fn add_mock_values(expanded_model: &mut Value, mock_values: &[Value]) {
    if !expanded_model
        .get("mockValues")
        .is_some_and(Value::is_array)
    {
        expanded_model["mockValues"] = json!([]);
    }
    if let Some(target) = expanded_model
        .get_mut("mockValues")
        .and_then(Value::as_array_mut)
    {
        for value in mock_values {
            if !target.iter().any(|existing| existing == value) {
                target.push(value.clone());
            }
        }
    }
}

fn route_diagnostic(evidence: &Value) -> Option<Value> {
    let route = evidence.get("routeProvenance")?;
    let expected = route.get("expectedRoute")?.as_str()?;
    let settled = route.get("settledRoute")?.as_str()?;
    let mode = route
        .get("routingMode")
        .and_then(Value::as_str)
        .unwrap_or("path");
    let input_prov = route
        .get("inputProvenance")
        .and_then(Value::as_str)
        .unwrap_or("default");
    let link = (route.get("linkEdge").and_then(Value::as_str))
        .map(|edge| format!(", address from link {edge}"))
        .unwrap_or_default();
    Some(json!({
        "code":"browserless-route-provenance",
        "message":format!(
            "executed route {expected} settled at {settled} ({mode} routing, input provenance: {input_prov}{link})"
        ),
    }))
}

fn redirect_diagnostic(evidence: &Value) -> Option<Value> {
    let redirect = evidence.get("routeRedirect")?;
    let chain = redirect.get("chain")?.as_array()?;
    let chain: Vec<&str> = chain.iter().filter_map(Value::as_str).collect();
    let kind = redirect
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("declared-redirect");
    let label = if kind == "observed-redirect" {
        "observed redirect"
    } else {
        "declared redirect"
    };
    Some(json!({
        "code":"browserless-route-redirect",
        "message":format!(
            "{label} {} proven: the request settled at the target screen route",
            chain.join(" → ")
        ),
    }))
}

/// Tells which HTML shell was chosen when the app declares more than one.
fn shell_diagnostic(evidence: &Value) -> Option<Value> {
    let shell = evidence.get("shellDiscovery")?;
    let count = shell
        .get("declaredCount")
        .and_then(Value::as_u64)
        .filter(|count| *count > 1)?;
    let selected_html = shell.pointer("/selected/html")?.as_str()?;
    let reason = shell.get("reason")?.as_str()?;
    Some(json!({
        "code":"browserless-shell-selection",
        "message":format!(
            "selected declared client HTML shell {selected_html} from {count} declared shells ({reason})"
        ),
    }))
}

pub fn label_success(expanded_model: &mut Value, evidence: Option<&Value>) {
    if !expanded_model
        .get("diagnostics")
        .is_some_and(Value::is_array)
    {
        expanded_model["diagnostics"] = json!([]);
    }
    let session = evidence.and_then(|evidence| evidence.get("authenticatedSession"));
    let detail = if session.is_some() {
        "execution completed with deterministic runtime inputs and authenticated-session material; mocked values carry mock provenance"
    } else {
        "execution completed with deterministic runtime inputs"
    };
    if let Some(mock_values) = session
        .and_then(|session| session.get("mockValues"))
        .and_then(Value::as_array)
        && !mock_values.is_empty()
    {
        add_mock_values(expanded_model, mock_values);
    }
    if let Some(answers) = evidence.and_then(|evidence| evidence[MOCKED_ANSWERS].as_array()) {
        add_mock_values(expanded_model, answers);
    }
    if let Some(diagnostics) = expanded_model
        .get_mut("diagnostics")
        .and_then(Value::as_array_mut)
    {
        diagnostics.push(json!({
            "code":"browserless-execution-evidence",
            "message":detail,
        }));
        if let Some(evidence) = evidence {
            diagnostics.extend(
                [
                    route_diagnostic(evidence),
                    redirect_diagnostic(evidence),
                    shell_diagnostic(evidence),
                ]
                .into_iter()
                .flatten(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::label_fallback;
    use serde_json::json;

    #[test]
    fn the_page_and_the_comparisons_know_every_unverified_execution() {
        let shared =
            include_str!("../../../../adapters/render-web/src/browser/unverified-executions.ts");
        let codes: Vec<_> = shared
            .lines()
            .filter_map(|line| line.trim().strip_prefix('"')?.strip_suffix("\","))
            .collect();
        assert_eq!(codes, super::UNVERIFIED_EXECUTIONS);
    }

    #[test]
    fn fallback_label_states_the_failure_and_static_provenance() {
        let mut expanded = json!({"schemaVersion":1});
        label_fallback(&mut expanded, "execution-test-failure");
        let diagnostic = expanded["diagnostics"]
            .as_array()
            .and_then(|items| items.last())
            .expect("fallback diagnostic");
        assert_eq!(diagnostic["code"], "execution-failed");
        assert!(
            diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("execution-test-failure")
                    && message.contains("static expansion"))
        );
    }
}
