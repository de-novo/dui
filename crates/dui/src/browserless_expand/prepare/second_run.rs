//! Owns the check that a static document which its own scripts changed comes out the same in two
//! runs with the same input. Its shipped source does not say what they make of it, so nothing else
//! would show that a run was only one of several possible ones.

use super::super::{
    evidence_values::{json_u64, record_evidence},
    probe::execute_probe_detailed,
    probe_context::ProbeContext,
    verification::EXECUTED_RUNS_DIFFER,
};
use dui_core::source_model::{Diagnostic, SourceModel};
use serde_json::{Value, json};

pub(super) fn is_needed(output: &Value) -> bool {
    output.get("replayPages").is_some()
        || output.get("replay").is_some()
        || json_u64(output.pointer("/documentScripts/connectedGeneratedCount")) > 0
}

/// Runs the document once more without measurements, as the first time.
pub(super) fn unmeasured(
    context: &ProbeContext,
    source: &SourceModel,
    component: &str,
    provenance: &str,
) -> Result<Value, String> {
    execute_probe_detailed(context, source, component, None, provenance, None)
        .map(|(output, _)| output)
        .map_err(|failure| failure.reason)
}

/// Notes in the evidence of `output` whether the second run gave the same page. The diagnostic of
/// a difference is for the models that show the page.
pub(super) fn compare(output: &mut Value, second: Result<Value, String>) -> Option<Diagnostic> {
    let difference = match second {
        Ok(second) => difference(output, &second),
        Err(reason) => Some(format!("the second run ended with {reason}")),
    };
    record_evidence(
        output,
        "secondRun",
        json!({"same": difference.is_none(), "difference": difference}),
    );
    difference.map(|difference| Diagnostic {
        code: EXECUTED_RUNS_DIFFER.to_owned(),
        message: format!(
            "Two runs of this page with the same input do not end in the same page: {difference}. The first one is drawn, and the screen is unverified ({EXECUTED_RUNS_DIFFER})."
        ),
        location: None,
    })
}

fn difference(first: &Value, second: &Value) -> Option<String> {
    let (here, there) = (&first["settledUrl"], &second["settledUrl"]);
    if here != there {
        return Some(format!("one ends at {here} and the other at {there}"));
    }
    if first.get("replay") != second.get("replay") {
        return Some("the ordered action outcomes differ".to_owned());
    }
    if first.get("observedVariants") != second.get("observedVariants") {
        return Some("the observed input samples differ".to_owned());
    }
    if first.get("replayPages") != second.get("replayPages") {
        return Some("the replay observations differ".to_owned());
    }
    if first.get("replay").is_some() || first.get("replayPages").is_some() {
        // A boolean request effect cannot distinguish two calls that
        // reached different endpoints or used different recorded answers.
        if first.get("network") != second.get("network") {
            return Some("the replay request histories differ".to_owned());
        }
        if first.pointer("/timeStates/selection") != second.pointer("/timeStates/selection") {
            return Some("the selected replay times differ".to_owned());
        }
    }
    difference_in(&first["tree"], &second["tree"])
}

/// The first place in document order where the two trees differ.
fn difference_in(first: &Value, second: &Value) -> Option<String> {
    if first == second {
        return None;
    }
    let path = first["xpath"].as_str().unwrap_or("the document");
    if first["kind"] != second["kind"] || first["tag"] != second["tag"] {
        return Some(format!("{path} is another element"));
    }
    let children = |node: &Value| node["children"].as_array().map_or(0, Vec::len);
    let (here, there) = (children(first), children(second));
    if here != there {
        return Some(format!(
            "{path} holds {here} nodes in one and {there} in the other"
        ));
    }
    if first["attributes"] != second["attributes"] {
        let names = first["attributes"].as_object().into_iter().flatten();
        let changed = names
            .map(|(name, _)| name.as_str())
            .find(|name| first["attributes"][*name] != second["attributes"][*name]);
        return Some(format!(
            "{path} has another {}",
            changed.unwrap_or("set of attributes")
        ));
    }
    let nodes = |node: &Value| node["children"].as_array().cloned().unwrap_or_default();
    for (first, second) in nodes(first).iter().zip(&nodes(second)) {
        if first["kind"] == "text" && first != second {
            return Some(format!("{path} has another text"));
        }
        if let Some(found) = difference_in(first, second) {
            return Some(found);
        }
    }
    Some(format!("{path} is in another state"))
}

#[cfg(test)]
mod tests {
    use super::compare;
    use serde_json::{Value, json};

    fn page(text: &str, class: &str, count: usize) -> Value {
        let word = json!({"kind": "text", "value": text});
        let child = json!({"kind": "element", "tag": "p", "xpath": "/main[1]/p[1]",
            "attributes": {"class": class}, "children": vec![word; count]});
        json!({"settledUrl": "https://dui.local/", "metrics": {}, "tree": {"kind": "element",
            "tag": "main", "xpath": "/main[1]", "attributes": {}, "children": [child]}})
    }

    #[test]
    fn a_page_that_comes_out_twice_is_verified() {
        let mut output = page("a", "b", 1);
        assert!(compare(&mut output, Ok(page("a", "b", 1))).is_none());
        assert_eq!(output["secondRun"]["same"], true);
        assert_eq!(output["metrics"]["secondRun"]["same"], true);
    }

    #[test]
    fn identical_trees_do_not_override_different_action_observations() {
        let mut first = page("same", "same", 1);
        first["replay"] = json!({"steps":[{"outcome":"unchanged"}]});
        let mut second = first.clone();
        second["replay"]["steps"][0]["outcome"] = json!("disabled");
        let mismatch = compare(&mut first, Ok(second)).expect("different actions");
        assert!(mismatch.message.contains("ordered action outcomes"));
        assert_eq!(first["secondRun"]["same"], false);
    }

    #[test]
    fn matching_request_flags_need_the_same_recorded_answers_and_time() {
        let mut first = page("same", "same", 1);
        first["network"] = json!({"answered":[{"url":"/start"},{"url":"/next","status":200}]});
        first["timeStates"] = json!({"selection":{"timeMs":500}});
        let mut other = first.clone();
        other["network"]["answered"][1]["url"] = json!("/unrelated");
        assert!(
            compare(&mut first, Ok(other)).is_none(),
            "ordinary runs keep their contract"
        );
        first["replay"] = json!({"steps":[{"effects":{"requests":true}}]});
        for field in ["url", "status", "order", "time"] {
            let mut other = first.clone();
            match field {
                "url" => other["network"]["answered"][1]["url"] = json!("/private-location"),
                "status" => other["network"]["answered"][1]["status"] = json!(404),
                "order" => other["network"]["answered"]
                    .as_array_mut()
                    .expect("calls")
                    .reverse(),
                "time" => other["timeStates"]["selection"]["timeMs"] = json!(1500),
                _ => unreachable!(),
            }
            let gap = compare(&mut first, Ok(other)).expect("different observations");
            assert!(!gap.message.contains("/private-location"));
            assert_eq!(first["secondRun"]["same"], false);
        }
    }

    #[test]
    fn a_page_that_comes_out_otherwise_says_what_differs() {
        let mut elsewhere = page("a", "b", 1);
        elsewhere["settledUrl"] = json!("https://dui.local/other");
        for (second, said) in [
            (Ok(page("other", "b", 1)), "/main[1]/p[1] has another text"),
            (Ok(page("a", "other", 1)), "/main[1]/p[1] has another class"),
            (
                Ok(page("a", "b", 2)),
                "/main[1]/p[1] holds 1 nodes in one and 2 in the other",
            ),
            (Ok(elsewhere), "one ends at"),
            (
                Err("execution-crashed".to_owned()),
                "ended with execution-crashed",
            ),
        ] {
            let mut output = page("a", "b", 1);
            let told = compare(&mut output, second).expect(said);
            assert!(told.message.contains(said), "{}", told.message);
            assert_eq!(output["secondRun"]["same"], false);
        }
    }
}
