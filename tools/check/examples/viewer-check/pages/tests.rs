use super::*;

#[test]
fn an_empty_report_or_incomplete_success_cannot_validate_a_page() -> Result {
    let mut failures = Vec::new();
    let passed = json!({"status":"passed","auditedCells":2,"findings":[],"unverified":[]});
    audit_result("/", 0, &passed, 2, &mut failures)?;
    assert!(audit_result("/", 0, &passed, 3, &mut failures).is_err());
    assert!(audit_result("/", 0, &Value::Null, 2, &mut failures).is_err());
    assert!(audit_result("/", 5, &passed, 2, &mut failures).is_err());
    let mut stale = passed;
    stale["unverified"] = json!(["incomplete walk"]);
    assert!(audit_result("/", 0, &stale, 2, &mut failures).is_err());
    assert!(failures.is_empty());
    Ok(())
}

#[test]
fn report_reasons_and_nodes_stay_associated_with_the_route() -> Result {
    let mut failures = Vec::new();
    let failed = json!({
        "findings":[{"cell":{"path":"/article","width":390},"rule":"tap-target","nodeId":"id1","measured":"16 × 22"}],
        "unverified":["No keyboard evidence",{"reason":"Missing tree"}]
    });
    audit_result("/index.html", 5, &failed, 2, &mut failures)?;
    assert_eq!(
        failures,
        [
            "/index.html /article @390: tap-target id1 (16 × 22)",
            "/index.html: unverified No keyboard evidence",
            r#"/index.html: unverified {"reason":"Missing tree"}"#,
        ]
    );
    Ok(())
}
