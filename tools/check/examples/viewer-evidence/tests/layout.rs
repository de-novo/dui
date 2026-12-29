//! Time limits and layout reads that leave a screen uncertain.
use super::*;
use crate::summary::summarize;

fn time(patch: &str) -> Result<Json> {
    with(&details()?["timeStates"], patch)
}

fn timed(case: &Case, patch: &str) -> Result<Json> {
    let mut details = details()?;
    details.set("timeStates", time(patch)?);
    Ok(judge(case, Some(&raw(case, details)), "build", None))
}

/// A complete replay with these changes to its layout reads.
fn reads(patch: &str) -> Result<Json> {
    let mut details = details()?;
    details.set(
        "measurementReads",
        with(&details["measurementReads"], patch)?,
    );
    Ok(judge(
        &item()?,
        Some(&raw(&item()?, details)),
        "build",
        None,
    ))
}

fn at(time: u64) -> Result<Case> {
    let mut case = item()?;
    case.job.time_ms = Some(time);
    Ok(case)
}

#[test]
fn time_limits_are_distinct_and_contradictory_schedules_are_refused() -> Result {
    let full: Vec<String> = (500..508)
        .map(|ms| format!(r#"{{"timeMs":{ms}}}"#))
        .collect();
    let full = full.join(",");
    let case = item()?;
    let rows = [
        timed(&case, "{}")?,
        timed(&case, r#"{"beyondHorizon":true}"#)?,
        timed(&case, &format!(r#"{{"offered":[{full}],"capped":true}}"#))?,
        timed(
            &case,
            &format!(r#"{{"offered":[{full}],"capped":true,"beyondHorizon":true}}"#),
        )?,
    ];
    same(
        &summarize(&rows, &[])["timeGroups"],
        r#"{"count":1,"horizon":1,"count+horizon":1}"#,
    )?;
    for patch in [
        r#"{"offered":[]}"#,
        r#"{"offered":{}}"#,
        r#"{"offered":[null]}"#,
        r#"{"capped":"$absent"}"#,
        r#"{"beyondHorizon":0}"#,
        r#"{"bounds":{"maxStates":9,"horizonMs":10000}}"#,
        r#"{"offered":[{"timeMs":501}]}"#,
        r#"{"offered":[{"timeMs":500},{"timeMs":10501}]}"#,
        &format!(r#"{{"offered":[{full},{{"timeMs":508}}]}}"#),
        &format!(r#"{{"offered":[{full},{{"timeMs":507}}]}}"#),
        r#"{"capped":true}"#,
    ] {
        let result = timed(&case, patch)?;
        assert!(has(&result["blockers"], "time-evidence-missing"), "{patch}");
        assert!(result["stateMatch"].is("unverified"));
    }
    let selected = at(10500)?;
    for (patch, expected) in [
        (r#"{"selection":{"timeMs":10500}}"#, "unverified"),
        (
            r#"{"selection":{"timeMs":10500},"offered":[{"timeMs":500},{"timeMs":10500}]}"#,
            "matched",
        ),
    ] {
        assert!(timed(&selected, patch)?["stateMatch"].is(expected));
    }
    Ok(())
}

#[test]
fn explicit_time_is_not_interchangeable_with_combined_evidence() -> Result {
    let selected = at(500)?;
    assert!(row_of(&selected, "{}")?["reason"].is("state-mismatch"));
    let states =
        r#"{"timeStates":{"selection":{"timeMs":500},"offered":[{"timeMs":500}],"capped":true}}"#;
    assert!(row(states)?["reason"].is("state-mismatch"));
    assert_eq!(
        row_of(&selected, states)?["truncatedStates"].bool(),
        Some(true)
    );
    Ok(())
}

#[test]
fn a_first_invalid_sizing_write_uses_the_preceding_settled_target() -> Result {
    let run = |reads: &str| {
        row(&format!(
            r#"{{"measurementReads":{{"count":2,"reads":{reads},
                "nonFiniteDimensions":{{"writes":[{{"afterRead":2,"precedingNonFiniteRead":2,"property":"--height"}}]}},
                "nonFiniteAnswers":{{"count":1}}}},
              "layoutBridge":{{"converged":true,"rounds":[{{"unresolvedMeasurementEvidence":[
                {{"xpath":"target","blockingBoxes":[{{"reason":"display"}},{{"reason":"display"}}]}}]}}]}}}}"#
        ))
    };
    let known = run(r#"[{"api":"offsetWidth","xpath":"wrong"},
            {"api":"offsetHeight","xpath":"other","settledXpath":"target","xpathAbsentFromSettledModel":true}]"#)?;
    same(&known["layout"]["causes"], r#"["display"]"#)?;
    let read = &known["layout"]["precedingRead"];
    assert!(read["api"].is("offsetHeight"));
    assert_eq!(read["moved"].bool(), Some(true));
    assert_eq!(read["missingAtSettle"].bool(), Some(false));
    assert!(has(&known["blockers"], "layout-read-unknown"));
    let unknown = run("[]")?;
    same(&unknown["layout"]["causes"], "[]")?;
    assert!(unknown["layout"]["precedingRead"].is_null());
    let rows = [
        with(&known, r#"{"app":"a"}"#)?,
        with(&known, r#"{"app":"a","width":1440}"#)?,
        with(&known, r#"{"app":"b"}"#)?,
    ];
    let summary = summarize(&rows, &[]);
    let cause = summary["blockers"]
        .items()
        .iter()
        .find(|cause| cause["reason"].is("display"));
    same(
        cause.ok_or("No layout cause")?,
        r#"{"reason":"display","apps":["a","b"],"flows":2,"cases":3}"#,
    )
}

#[test]
fn document_scroll_counters_preserve_repeated_unknowns_beyond_the_sample() -> Result {
    let counters = r#"{"width":36,"height":36,"unknownWidth":36,"unknownHeight":0}"#;
    let result = row(&format!(
        r#"{{"measurementReads":{{"count":72,"truncated":71,"reads":[{{"api":"scrollHeight","status":"known"}}],
            "nonFiniteAnswers":{{"count":36}},"viewportScrollReads":{counters}}}}}"#
    ))?;
    same(&result["layout"]["viewportScrollReads"], counters)?;
    assert!(has(&result["blockers"], "layout-read-unknown"));
    let none = row(r#"{"measurementReads":{"count":0}}"#)?;
    assert!(none["layout"]["viewportScrollReads"].is_null());
    Ok(())
}

#[test]
fn an_earlier_write_cannot_inherit_a_later_read_or_a_stale_settled_box() -> Result {
    let first = r#"{"nonFiniteDimensions":{"writes":[{"property":"--width","afterRead":0}]},
        "nonFiniteAnswers":{"first":{"readIndex":1}},"reads":[{"api":"offsetWidth","xpath":"same"}]}"#;
    let last = r#"{"nonFiniteDimensions":{"writes":[{"property":"--width","afterRead":1,"precedingNonFiniteRead":1}]},
        "nonFiniteAnswers":{"first":{"readIndex":1}},
        "reads":[{"api":"offsetWidth","xpath":"same","xpathAbsentFromSettledModel":true}]}"#;
    let round = |number: u8, reads: &str| {
        format!(
            r#"{{"round":{number},"measurementReads":{reads},"unresolvedMeasurementEvidence":[{{"xpath":"same","reasons":["stale"]}}]}}"#
        )
    };
    let result = row(&format!(
        r#"{{"measurementReads":{last},"layoutBridge":{{"rounds":[{},{}]}}}}"#,
        round(1, first),
        round(2, last)
    ))?;
    let history = &result["layout"]["writeHistory"];
    assert!(history[0]["precedingRead"].is_null());
    assert_eq!(
        history[1]["precedingRead"]["missingAtSettle"].bool(),
        Some(true)
    );
    same(&result["layout"]["causes"], "[]")
}

#[test]
fn unresolved_scrolls_and_unverified_movement_independently_exclude_geometry() -> Result {
    for (signal, reason) in [
        (r#"{"unresolvedScrolls":1}"#, "unresolved-scroll"),
        (r#"{"elementScrollMoved":true}"#, "unverified-scroll-offset"),
    ] {
        let result = reads(signal)?;
        assert!(result["execution"].is("executed"));
        assert!(has(&result["blockers"], reason));
        assert!(has(&result["blockers"], "layout-read-unknown"));
    }
    Ok(())
}

#[test]
fn selected_intersection_gaps_count_once_even_beyond_the_read_sample() -> Result {
    let intersections = r#"{"checks":2048,"targets":24,"unknownChecks":512,"unknownTargets":12,"mixedTargets":10,
        "unknownByReason":{"root":2,"target":509,"margin":1},
        "liveLayout":{"attemptLimit":5,"layoutLimit":30,"skippedSerialization":3}}"#;
    let observed = reads(&format!(
        r#"{{"count":2048,"truncated":1024,"reads":[{{"api":"IntersectionObserver","status":"known"}}],"intersections":{intersections}}}"#
    ))?;
    assert!(observed["execution"].is("executed"));
    assert!(observed["expectationMatch"].is("matched"));
    assert!(observed["pixels"].is("untested"));
    same(&observed["layout"]["intersections"], intersections)?;
    same(
        &observed["blockers"],
        r#"["intersection-attempt-limit","intersection-layout-limit","intersection-unknown"]"#,
    )?;
    let summary = summarize(&[observed], &[]);
    assert_eq!(summary["projects"][0]["withBlockers"].num(), Some(1.0));
    let counted = summary["blockers"]
        .items()
        .iter()
        .map(|cause| cause["cases"].num());
    assert_eq!(counted.collect::<Vec<_>>(), [Some(1.0); 3]);
    Ok(())
}

#[test]
fn earlier_intersection_gaps_do_not_override_selected_evidence() -> Result {
    let bridge = r#""layoutBridge":{"converged":true,"rounds":[{"measurementReads":{"intersections":{"unknownChecks":2}}}]}"#;
    let selected = |unknown: u8| {
        row(&format!(
            r#"{{{bridge},"measurementReads":{{"count":0,"nonFiniteAnswers":{{"count":0}},"pendingResizes":0,
                "intersections":{{"unknownChecks":{unknown}}}}}}}"#
        ))
    };
    same(&selected(1)?["blockers"], r#"["intersection-unknown"]"#)?;
    same(&selected(0)?["blockers"], "[]")?;
    let none = row(&format!("{{{bridge}}}"))?;
    assert!(none["layout"]["intersections"].is_null());
    same(&none["blockers"], "[]")
}

#[test]
fn pending_resizes_keep_first_proof_failures_apart_from_reads_and_invalidation() -> Result {
    let pending = |extra: &str| {
        let base = data(r#"{"api":"ResizeObserver","status":"unknown","xpath":"old"}"#)?;
        with(&base, extra)
    };
    let moved = r#"{"settledXpath":"new","xpathAbsentFromSettledModel":true}"#;
    let reads: Result<Vec<Json>> = [
        moved,
        moved,
        "{}",
        r#"{"settledXpath":null}"#,
        r#"{"deliveryTime":true,"pendingReason":"delivery-invalidated"}"#,
        r#"{"deliveryTime":true}"#,
        r#"{"xpath":"absent"}"#,
        r#"{"status":"known"}"#,
        r#"{"api":"offsetWidth"}"#,
    ]
    .into_iter()
    .map(pending)
    .collect();
    let result = row(&format!(
        r#"{{"measurementReads":{{"pendingResizes":9,"nonFiniteAnswers":{{"count":0}},"reads":{}}},
          "layoutBridge":{{"converged":true,"rounds":[
            {{"unresolvedMeasurementEvidence":[{{"xpath":"old","reasons":["stale"]}}]}},
            {{"unresolvedMeasurementEvidence":[
              {{"xpath":"new","reasons":["container-type"],"blockingBoxes":[{{"reason":"alphabetical"}}]}},
              {{"xpath":"old","reasons":["display is unresolved"]}}]}}]}}}}"#,
        Json::Arr(reads?).text()
    ))?;
    same(
        &result["layout"]["pendingResizeGroups"],
        r#"[{"reason":"container-type","count":2},{"reason":"display is unresolved","count":1},
            {"reason":"missing-target","count":1},{"reason":"delivery-invalidated","count":1},
            {"reason":"delivery-unproven","count":1},{"reason":"geometry-unproven","count":1},
            {"reason":"unrecorded","count":2}]"#,
    )?;
    assert!(result["layout"]["precedingRead"].is_null());
    same(&result["layout"]["causes"], "[]")?;
    assert!(has(&result["blockers"], "layout-read-unknown"));
    let summary = summarize(&[result], &[]);
    let mut causes = summary["blockers"].items().iter();
    let cause = causes.find(|cause| cause["reason"].is("resize:container-type"));
    assert_eq!(cause.and_then(|cause| cause["cases"].num()), Some(1.0));
    Ok(())
}

#[test]
fn live_resize_limits_stay_distinct_from_stale_missing_and_unknown_evidence() -> Result {
    let read = |delivery: bool, reason: &str, extra: &str| {
        format!(
            r#"{{"api":"ResizeObserver","status":"unknown","xpath":"box","deliveryTime":{delivery},"pendingReason":"{reason}"{extra}}}"#
        )
    };
    let limits = [
        "delivery-registration-limit",
        "delivery-element-limit",
        "delivery-html-limit",
        "delivery-byte-limit",
    ];
    let mut reads: Vec<String> = limits.iter().map(|limit| read(true, limit, "")).collect();
    reads.push(read(true, limits[0], r#","settledXpath":null"#));
    reads.push(read(true, "future-reason", ""));
    reads.push(read(false, limits[1], ""));
    let result = row(&format!(
        r#"{{"measurementReads":{{"pendingResizes":{},"reads":[{}]}}}}"#,
        reads.len(),
        reads.join(",")
    ))?;
    let expected: Vec<Json> = limits
        .into_iter()
        .chain(["missing-target", "delivery-unproven", "geometry-unproven"])
        .map(|reason| obj! { "reason" => reason, "count" => 1.0 })
        .collect();
    same(
        &result["layout"]["pendingResizeGroups"],
        &Json::Arr(expected).text(),
    )
}
