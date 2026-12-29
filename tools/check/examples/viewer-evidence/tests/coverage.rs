//! Totals over several rows. A failure or an unknown never disappears into them.
use super::*;
use crate::summary::summarize;

#[test]
fn matching_content_is_a_lead_only_for_other_routes_in_the_same_state() -> Result {
    let a = with(&row("{}")?, r#"{"app":"one","build":"first"}"#)?;
    let b = with(&a, r#"{"route":"/b"}"#)?;
    let repeated = |b: Json| {
        summarize(&[a.clone(), b], &[])["repeatedContent"]
            .items()
            .len()
    };
    assert_eq!(repeated(b.clone()), 1);
    for difference in [
        r#"{"build":"other"}"#,
        r#"{"width":1440}"#,
        r#"{"state":"time:50"}"#,
        r#"{"locale":"en"}"#,
        r#"{"app":"two"}"#,
        r#"{"route":"/ko/start"}"#,
    ] {
        assert_eq!(repeated(with(&b, difference)?), 0, "{difference}");
    }
    Ok(())
}

#[test]
fn only_declared_expectations_count_independently_of_execution_and_layout() -> Result {
    let wrong = row_of(
        &expecting(r#"{"heading":"Other","controls":["form"],"links":["/unseen"]}"#)?,
        "{}",
    )?;
    assert!(wrong["execution"].is("executed"));
    assert!(wrong["expectationMatch"].is("unmet"));
    same(
        &wrong["blockers"],
        r#"["heading-mismatch","missing-control","missing-link"]"#,
    )?;
    let uncertain = row(r#"{"measurementReads":{"count":1,"nonFiniteAnswers":{"count":1}}}"#)?;
    assert!(uncertain["expectationMatch"].is("matched"));
    assert!(has(&uncertain["blockers"], "layout-read-unknown"));
    let rows = [
        wrong,
        uncertain,
        row(r#"{"settled":false}"#)?,
        row_of(&expecting("{}")?, "{}")?,
    ];
    same(
        &summarize(&rows, &[])["expectations"],
        r#"{"matched":1,"unmet":1,"unknown":1,"unspecified":1}"#,
    )
}

#[test]
fn project_totals_keep_exits_source_only_checks_and_missed_screens_separate() -> Result {
    let source = row_of(&expecting(r#"{"source":"src/a"}"#)?, "{}")?;
    let failing = row_of(&expecting(r#"{"heading":"Missing"}"#)?, "{}")?;
    let rows = [
        with(&source, r#"{"app":"a","elapsedMs":9}"#)?,
        with(&failing, r#"{"app":"a","reused":true,"elapsedMs":15}"#)?,
        with(&row("{}")?, r#"{"app":"b","elapsedMs":2}"#)?,
        with(&judge(&item()?, None, "build", None), r#"{"app":"b"}"#)?,
    ];
    let summary = summarize(&rows, &[]);
    assert_eq!(summary["freshElapsedMs"].num(), Some(11.0));
    same(
        &summary["projects"][0],
        r#"{"app":"a","routes":1,"planned":2,"executed":2,"untested":0,"blocked":0,"unsupported":0,
            "reused":1,"missingScreenChecks":1,"matchedScreenChecks":0,"withBlockers":1,"truncatedStates":0}"#,
    )?;
    assert_eq!(summary["projects"][1]["untested"].num(), Some(1.0));
    assert_eq!(
        summary["projects"][1]["matchedScreenChecks"].num(),
        Some(1.0)
    );
    let empty = summarize(&[], &[obj! { "app" => "empty" }]);
    assert_eq!(empty["projects"][0]["planned"].num(), Some(0.0));
    Ok(())
}
