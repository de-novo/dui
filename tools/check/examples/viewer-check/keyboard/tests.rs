use super::{Value, audit, json};

fn button(x: i32, label: &str) -> Value {
    json!({"id":x,"tag":"button","label":label,"focusVisible":false,
        "rect":{"x":x,"y":0,"width":20,"height":10}})
}

#[test]
fn matches_first_near_node_and_only_named_moved_targets() -> Result<(), String> {
    let input = json!({
        "keyboard":{"complete":true,"stops":[button(1,"Save"),button(10,"")],
            "targets":[button(40,"Save"),button(12,"")]},
        "dismissal":{"closedByEscape":false,"focusReturned":false}
    });
    let mut findings = vec![];
    let mut gaps = vec![];
    audit(
        &input,
        &[button(0, ""), button(1, ""), button(10, ""), button(12, "")],
        &mut findings,
        &mut gaps,
    )?;
    assert!(gaps.is_empty());
    assert_eq!(findings.len(), 4);
    assert_eq!(findings[0]["nodeId"], 0);
    assert_eq!(findings[0]["rect"]["x"], 0);
    assert_eq!(findings[0]["rule"], "focus-visible");
    assert_eq!(findings[1]["measured"], "button");
    assert_eq!(findings[2]["rule"], "keyboard-reachable");
    assert_eq!(findings[3]["rule"], "escape-dismiss");
    Ok(())
}

#[test]
fn incomplete_walk_keeps_unmatched_focus_before_gap() -> Result<(), String> {
    let input = json!({"keyboard":{"complete":false,"stops":[button(9,"Save")],
        "targets":[button(0,"")]}, "dismissal":{"closedByEscape":true,"focusReturned":false}});
    let mut findings = vec![];
    let mut gaps = vec![];
    audit(&input, &[button(0, "")], &mut findings, &mut gaps)?;
    assert_eq!(
        gaps,
        [
            "focus-visible: <button> \"Save\" is not in the render tree",
            "The Tab walk did not return to its start; reachability is not checked",
        ]
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["rule"], "focus-return");
    Ok(())
}

#[test]
fn missing_or_invalid_evidence_cannot_pass() -> Result<(), String> {
    let mut gaps = vec![];
    let tree = [button(0, "")];
    audit(&json!({}), &tree, &mut vec![], &mut gaps)?;
    assert_eq!(
        gaps,
        ["No interaction evidence: capture with a dui build that records the Tab walk"]
    );
    for input in [
        json!({"keyboard":false}),
        json!({"keyboard":{"complete":true,"stops":[],"targets":[{}]}}),
        json!({"dismissal":{"closedByEscape":true,"focusReturned":null}}),
    ] {
        assert!(audit(&input, &tree, &mut vec![], &mut vec![]).is_err());
    }
    Ok(())
}
