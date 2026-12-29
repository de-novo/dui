//! Recompute every prefix independently. An unchanged screen can still have
//! distinct focus, actions or history, so bind it to the exact visit.
use super::{Case, Path, Result, Value, digest, json, read, screen, valid_selection};

fn replay_at(trace: &Value, visit: usize) -> Result<Value> {
    if visit == 0 {
        return Ok(Value::Null);
    }
    let mut replay = trace["replay"].clone();
    let steps = replay["steps"].as_array_mut().ok_or("missing path")?;
    // The manifest permits a disabled attempt only at the very end.
    if steps.len() < visit
        || steps[..visit]
            .iter()
            .any(|step| !step["effects"].is_object())
    {
        return Err("a missing or blocked action cannot create a visit".into());
    }
    steps.truncate(visit);
    Ok(replay)
}

pub(super) fn verified(summary: &Value, expected: &Value) -> bool {
    let evidence = &summary["execution"]["evidence"];
    summary["status"] == "ok"
        && summary["execution"]["status"] == "executed"
        && evidence["replay"] == *expected
        && evidence["secondRun"]["same"] == true
}

pub(super) fn matched(summary: &Value, expected: &Value) -> bool {
    let count = expected["steps"].as_array().map_or(0, Vec::len);
    verified(summary, expected)
        && summary["replay"]["id"] == "r0"
        && summary["replay"]["matched"] == true
        && summary["replay"]["steps"] == count
}

fn check_prefix(model: &Value, selection: &Value, expected: &Value) -> Result {
    let executed = &model["executedDocument"];
    if !executed.is_object() || executed["replay"] != *expected || !matched(selection, expected) {
        return Err("restored model or repeat evidence differs from the recorded prefix".into());
    }
    Ok(())
}

pub(super) fn earlier(
    case: &Case,
    dir: &Path,
    graph: &Value,
    observed: &[Value],
    source: &Value,
) -> Result<Vec<Value>> {
    let trace = &graph["replays"][0]["trace"];
    let mut prior = vec![];
    for (visit, reference) in observed.iter().take(case.transitions()).enumerate() {
        let selected = dir.join(format!("selection-{visit}.json"));
        let path = dir.join(format!("visit-{visit}.json"));
        let receipt = read(&selected)?;
        if !valid_selection(&receipt["visitResult"], &graph["revision"], visit, source) {
            return Err(format!("stale selection or source at visit {visit}").into());
        }
        let model = read(&path)?;
        check_prefix(&model, &receipt, &replay_at(trace, visit)?)?;
        let shown = screen::earlier(case, &model, reference, visit)?;
        prior.push(json!({
            "visit":visit, "text":shown, "controls":case.labels(),
            "modelSha256":digest(path)?, "selectionSha256":digest(selected)?,
        }));
    }
    if prior.len() != case.transitions() {
        return Err("missing independent observations for earlier visits".into());
    }
    Ok(prior)
}

#[cfg(test)]
mod tests {
    use super::{Value, check_prefix, json, replay_at};

    #[test]
    fn initial_and_blocked_attempts_do_not_gain_steps() {
        let trace = json!({"replay":{"id":"a","steps":[
            {"targetId":"go","effects":{"markup":false}},
            {"targetId":"reports","outcome":"disabled"}
        ]}});
        assert_eq!(replay_at(&trace, 0).expect("initial"), Value::Null);
        assert!(replay_at(&trace, 2).is_err());
        assert!(replay_at(&trace, 3).is_err());
        let one = replay_at(&trace, 1).expect("one");
        let mut receipt = json!({
            "status":"ok","replay":{"id":"r0","matched":true,"steps":1},
            "execution":{"status":"executed","evidence":{"replay":one,"secondRun":{"same":true}}}
        });
        let mut model = json!({"executedDocument":{"replay":one}});
        assert!(check_prefix(&model, &receipt, &one).is_ok());
        assert!(check_prefix(&model, &receipt, &Value::Null).is_err());
        receipt["replay"]["steps"] = json!(2);
        assert!(check_prefix(&model, &receipt, &one).is_err());
        receipt["replay"]["steps"] = json!(1);
        receipt["execution"]["status"] = json!("failed");
        assert!(check_prefix(&model, &receipt, &one).is_err());
        receipt["execution"]["status"] = json!("executed");
        model["executedDocument"]["replay"]["steps"][0]["targetId"] = json!("other");
        assert!(check_prefix(&model, &receipt, &one).is_err());
        assert!(check_prefix(&Value::Null, &receipt, &one).is_err());
    }
}
