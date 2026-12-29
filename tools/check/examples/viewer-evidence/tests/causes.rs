//! Bounded causes of a blocked replay, which never repeat text from an application.
use super::*;
use crate::{
    causes::{execution_cause, script_blockers},
    summary::summarize,
};

const SCRIPT: &str = "execution-input-missing: static document script evidence is unsupported: ";

fn cause(reason: &str, evidence: &str) -> Result<Option<&'static str>> {
    Ok(execution_cause(&reason.into(), &data(evidence)?))
}

fn count(summary: &Json, reason: &str) -> Option<f64> {
    let mut causes = summary["blockers"].items().iter();
    causes.find(|cause| cause["reason"].is(reason))?["cases"].num()
}

#[test]
fn incomplete_resources_and_missing_methods_stay_distinct_from_a_route_mismatch() -> Result {
    let failed = outcome(r#"{"status":"execution-failed","failure":"cpu-time"}"#)?;
    assert!(failed["reason"].is("cpu-time"));
    let missing = outcome(
        r#"{"status":"execution-failed","details":{"failure":{"error":{"message":"node.scrollTo is not a function"}}}}"#,
    )?;
    assert!(missing["reason"].is("missing-method:scrollTo"));
    Ok(())
}

#[test]
fn execution_causes_stay_bounded_and_independent_of_untrusted_script_paths() -> Result {
    let origin = format!(
        "{SCRIPT}script src is outside the document origin: https://example.invalid/private; {SCRIPT}an import map makes the module graph unproven"
    );
    let ordered = r#"{"primaryScriptBlocker":"script-order","scriptBlockers":["script-file","script-order"]}"#;
    let updated = format!("{SCRIPT}updated diagnostic");
    let unrelated = format!("unrelated {origin}");
    let file = format!("{SCRIPT}script src /private: missing");
    let order =
        format!("{SCRIPT}an asynchronous or deferred classic script has no proven execution order");
    for (reason, evidence, expected) in [
        (updated.as_str(), ordered, Some("script-order")),
        (&unrelated, ordered, None),
        (
            &origin,
            r#"{"primaryScriptBlocker":"script-origin","scriptBlockers":["script-file","script-order"]}"#,
            None,
        ),
        (
            &origin,
            r#"{"primaryScriptBlocker":"unsafe","scriptBlockers":["unsafe"]}"#,
            None,
        ),
        (
            &origin,
            r#"{"primaryScriptBlocker":"script-order","scriptBlockers":["script-order","script-order"]}"#,
            None,
        ),
        (&origin, r#"{"primaryScriptBlocker":"script-order"}"#, None),
        (&origin, "null", Some("script-origin")),
        (&unrelated, "null", None),
        (&file, "null", Some("script-file")),
        (&order, "null", Some("script-order")),
        (
            "execution-input-missing: the offline document script package could not be verified",
            "null",
            Some("script-origin"),
        ),
        (
            "execution-input-missing: a same-origin document script could not be executed",
            "null",
            Some("script-execution"),
        ),
        (
            "execution-input-missing: a document script could not be executed",
            "null",
            Some("script-execution"),
        ),
        (
            "execution-input-missing: static document script evidence is unavailable: cannot parse HTML document completely",
            "null",
            Some("incomplete-html"),
        ),
        (
            "execution-input-missing: the server-rendered shell has no serialized boot-data contract",
            "null",
            Some("missing-boot-data"),
        ),
        (
            "execution-proof-missing: document scripts did not only mutate the shipped markup",
            "null",
            Some("unproven-document-mutation"),
        ),
        (
            "execution-proof-missing: shadow tree omitted from the selected document",
            "null",
            Some("shadow-tree-omitted"),
        ),
        (
            "execution-input-missing: runtime document additions have unresolved resources",
            "null",
            Some("runtime-leaf-resources"),
        ),
    ] {
        assert_eq!(cause(reason, evidence)?, expected, "{reason} {evidence}");
    }
    assert_eq!(execution_cause(&Json::Null, &Json::Undef), None);

    let result = outcome(
        r#"{"status":"execution-failed","failure":"execution-input-missing",
            "executionCause":"script-origin","scriptBlockers":["script-origin","script-file"]}"#,
    )?;
    assert!(result["execution"].is("blocked"));
    assert!(result["reason"].is("execution-input-missing"));
    let mut rows = Vec::new();
    for width in [390, 768, 1440] {
        rows.push(with(
            &result,
            &format!(r#"{{"app":"sample","width":{width}}}"#),
        )?);
    }
    rows.push(with(&rows[0], r#"{"executionCause":"private"}"#)?);
    let summary = summarize(&rows, &[]);
    let mut causes = summary["blockers"].items().iter();
    same(
        causes
            .find(|cause| cause["reason"].is("execution:script-origin"))
            .ok_or("No cause")?,
        r#"{"reason":"execution:script-origin","apps":["sample"],"flows":1,"cases":3}"#,
    )?;
    same(
        &summary["scriptGroups"],
        r#"{"script-file+script-origin":3}"#,
    )?;
    for invalid in [
        r#""$absent""#,
        r#""script-origin""#,
        r#"["script-file"]"#,
        r#"["script-origin","script-origin"]"#,
        r#"["script-origin","private"]"#,
    ] {
        assert_eq!(script_blockers("script-origin", &data(invalid)?), None);
    }
    assert_eq!(script_blockers("script-origin", &Json::Undef), None);
    assert!(!format!("{}{}", result.text(), summary.text()).contains("private"));
    Ok(())
}

#[test]
fn only_structured_loader_evidence_distinguishes_missing_entries_and_imports() -> Result {
    let reason = "execution-module-error: Error: module not found: /private (from entry)";
    let evidence = |code: &str, error: &str| format!(r#"{{"code":"{code}","error":{error}}}"#);
    let code = "execution-module-error";
    let runtime = "execution-runtime-error";
    let entry = r#"{"phase":"module-load","missingModule":"entry","message":"private"}"#;
    assert_eq!(execution_cause(&reason.into(), &Json::Undef), None);
    for bad in [
        "null",
        "{}",
        &evidence(code, "null"),
        &evidence(code, r#"{"phase":"module-load"}"#),
        &evidence(code, r#"{"missingModule":"entry"}"#),
        &evidence(code, r#"{"phase":"module-load","missingModule":"private"}"#),
        &evidence(runtime, entry),
    ] {
        assert_eq!(cause(reason, bad)?, None, "{bad}");
    }
    let wrapped = format!("{runtime}: {reason}");
    assert_eq!(cause(&wrapped, &evidence(code, entry))?, None);
    let dependency = r#"{"phase":"module-load","missingModule":"dependency"}"#;
    assert_eq!(
        cause(
            &format!("{runtime}: rejected import"),
            &evidence(runtime, dependency)
        )?,
        Some("missing-module-dependency")
    );
    assert_eq!(
        cause(&format!("{runtime}: failed"), &evidence(runtime, entry))?,
        None
    );
    let mut rows = Vec::new();
    for (error, expected) in [
        (entry, "missing-module-entry"),
        (dependency, "missing-module-dependency"),
    ] {
        let found = cause(reason, &evidence(code, error))?;
        assert_eq!(found, Some(expected));
        let result = outcome(&format!(
            r#"{{"status":"execution-failed","failure":"{code}","executionCause":"{expected}"}}"#
        ))?;
        assert!(result["execution"].is("blocked"));
        assert!(result["reason"].is(code));
        rows.push(result);
    }
    let summary = summarize(&rows, &[]);
    for role in ["entry", "dependency"] {
        assert_eq!(
            count(&summary, &format!("execution:missing-module-{role}")),
            Some(1.0)
        );
    }
    assert!(!format!("{}{}", Json::Arr(rows).text(), summary.text()).contains("private"));
    Ok(())
}

#[test]
fn rejected_document_mutations_expose_joint_structure_only_for_a_matched_snapshot() -> Result {
    let failure = with(
        &details()?,
        r#"{"tree":{"kind":"element","tag":"html","shippedXpath":"/html[1]","children":[
              {"kind":"element","tag":"script","attributes":{"src":"https://private.invalid/"},"children":[]},
              {"kind":"element","tag":"private-tag","provenance":{"mechanism":"cloneNode"},"children":[
                {"kind":"element","tag":"canvas","children":[{"kind":"text","value":"private value"}]}]}]},
            "documentScripts":{"connectedGeneratedCount":3,"detachedGeneratedCount":2,
              "removedElementCount":1,"reinsertedElementCount":0,"shadowHostCount":0}}"#,
    )?;
    let case = item()?;
    let failed = with(
        &raw(&case, failure),
        r#"{"status":"execution-failed","failure":"execution-proof-missing","executionCause":"unproven-document-mutation"}"#,
    )?;
    let classify = |path: &str, value: Json| {
        let mut raw = failed.clone();
        put(&mut raw, path, value);
        judge(&case, Some(&raw), "build", None)
    };
    let result = classify("status", "execution-failed".into());
    assert!(result["execution"].is("blocked"));
    let pattern = r#"["clone","detached","graphics","other","removed","script"]"#;
    same(&result["mutationPattern"], pattern)?;
    assert!(!result.text().contains("private"));
    for (path, value) in [
        (
            "details.documentScripts.connectedGeneratedCount",
            4.0.into(),
        ),
        ("details.documentScripts.removedElementCount", (-1.0).into()),
        ("details.input.width", 1.0.into()),
        ("details.tree.children", vec![Json::Null].into()),
        ("executionCause", "script-file".into()),
        ("failure", "execution-input-missing".into()),
        ("details", Json::Null),
    ] {
        let row = classify(path, value);
        assert!(row["execution"].is("blocked"));
        same(&summarize(&[row], &[])["mutationGroups"], "{}")?;
    }
    let rows = [
        result.clone(),
        with(&result, r#"{"mutationPattern":["private"]}"#)?,
        with(&result, r#"{"mutationPattern":["script","script"]}"#)?,
    ];
    same(
        &summarize(&rows, &[])["mutationGroups"],
        r#"{"clone+detached+graphics+other+removed+script":1}"#,
    )
}

#[test]
fn script_failures_keep_bounded_counts_from_the_matching_rectangle_retry() -> Result {
    let trace = data(
        r#"{"requestedSites":2,"snapshots":4,"replies":4,"confirmedSites":0,"nonFiniteAnswers":4,
            "probeSucceeded":false,"layoutIssues":["absent-box","display"],
            "unresolvedSiteSnapshots":8,"traceTruncated":false}"#,
    )?;
    let run = |changes: &str, root: &str, cause: &str| {
        let mut details = with(
            &details()?,
            r#"{"documentScripts":{"failures":[{"type":"inline-script-error","message":"private"}]}}"#,
        )?;
        put(&mut details, "tree.shippedXpath", "/html[1]");
        let retry = with(
            &trace,
            r#"{"private":"private","unmodeledProperties":["private"]}"#,
        )?;
        details.set(
            "layoutBridge",
            obj! { "rectangleRetry" => with(&retry, changes)? },
        );
        let case = item()?;
        let mut raw = raw(&case, details);
        raw.set("status", "execution-failed");
        raw.set("failure", "execution-input-missing");
        raw.set("executionCause", cause);
        Ok::<_, crate::Error>(judge(&case, Some(&raw), root, None))
    };
    let script = |changes: &str| run(changes, "build", "script-execution");
    let result = script("{}")?;
    assert!(result["execution"].is("blocked"));
    same(&result["rectangleRetry"], &trace.text())?;
    assert!(!result.text().contains("private"));

    let extra = |misses: &str| {
        format!(r#"{{"unresolvedDependentSnapshots":1,"rectangleMisses":{misses}}}"#)
    };
    let plain = extra(r#"{"layoutLimit":0,"noReply":0,"missingBox":2}"#);
    let rows = [script("{}")?, script(&plain)?];
    same(
        &summarize(&rows, &[])["rectangleGroups"],
        r#"{"missingBox":1}"#,
    )?;
    let private = r#"{"layoutLimit":0,"noReply":0,"missingBox":2,"private":"private"}"#;
    let dependent = script(&extra(private))?;
    assert!(dependent["execution"].is("blocked"));
    same(&dependent["rectangleRetry"], &with(&trace, &plain)?.text())?;
    assert!(!dependent.text().contains("private"));
    let absent = script(&extra("null"))?;
    same(
        &absent["rectangleRetry"],
        &with(&trace, &extra("null"))?.text(),
    )?;

    let mut rejected = Vec::new();
    for changes in [
        r#"{"unresolvedDependentSnapshots":5,"rectangleMisses":{"layoutLimit":0,"noReply":0,"missingBox":2}}"#,
        &extra(r#"{"layoutLimit":0,"noReply":0,"missingBox":-1}"#),
        &extra(r#"{"layoutLimit":0,"noReply":127,"missingBox":2}"#),
        &extra(r#"{"layoutLimit":"private","noReply":0,"missingBox":2}"#),
        r#"{"unresolvedDependentSnapshots":1,"rectangleMisses":{"layoutLimit":0,"noReply":0,"missingBox":2},"requestedSites":256}"#,
        r#"{"unresolvedDependentSnapshots":1}"#,
        r#"{"rectangleMisses":{"layoutLimit":0,"noReply":0,"missingBox":2}}"#,
        r#"{"replies":5}"#,
        r#"{"snapshots":7}"#,
        r#"{"confirmedSites":3}"#,
        r#"{"unresolvedSiteSnapshots":9}"#,
        r#"{"layoutIssues":["private"]}"#,
        r#"{"nonFiniteAnswers":"private"}"#,
    ] {
        rejected.push(script(changes)?);
    }
    rejected.push(run("{}", "other", "script-execution")?);
    rejected.push(run("{}", "build", "script-origin")?);
    for row in rejected {
        assert!(
            row["rectangleRetry"].is_undef(),
            "{}",
            row["rectangleRetry"].text()
        );
    }
    Ok(())
}
