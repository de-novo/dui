//! Which replays, inputs and plans may count toward a release decision.
use super::{
    report::{Example, drop_last, hashed, sealed},
    *,
};
use crate::readiness::{compare_inputs, evaluate, preflight};

fn unmeasured(example: &Example) -> Result<Option<f64>> {
    Ok(example.replayed()?["replay"]["unmeasured"].num())
}

fn executed(example: &Example) -> Result<Option<f64>> {
    Ok(example.replayed()?["replay"]["executed"].num())
}

#[test]
fn shared_causes_rank_by_repositories_then_screens_and_keep_raw_totals() -> Result {
    let mut example = Example::new(2, 4)?;
    example.each_row(|row| {
        let first = row["route"].is("/0");
        if first || row["app"].is("app0") {
            row.set("execution", "blocked");
            row.set("reason", "execution-input-missing");
            row.set(
                "executionCause",
                if first {
                    "script-origin"
                } else {
                    "script-file"
                },
            );
        }
        if first {
            row.set("scriptBlockers", vec!["script-origin", "script-order"]);
        }
        Ok(())
    })?;
    let replay = &example.replayed()?["replay"];
    assert_eq!(
        replay["causes"]["execution-input-missing"].num(),
        Some(15.0)
    );
    same(
        &replay["scriptGroups"],
        r#"{"script-order+script-origin":6}"#,
    )?;
    same(
        &replay["impact"],
        r#"[{"reason":"execution:script-origin","apps":["app0","app1"],"screens":2,"cases":6},
            {"reason":"execution:script-file","apps":["app0"],"screens":3,"cases":9}]"#,
    )?;
    put(
        &mut example.report,
        "rows.0.executionCause",
        "private/untrusted",
    );
    put(&mut example.report, "rows.1.build", hashed("stale"));
    let replay = &example.replayed()?["replay"];
    same(
        &replay["scriptGroups"],
        r#"{"script-order+script-origin":4}"#,
    )?;
    let impact = replay["impact"].items();
    assert_eq!(impact[0]["cases"].num(), Some(4.0));
    assert!(!replay["impact"].text().contains("private"));
    for reason in ["mismatched-case", "execution-input-missing"] {
        let group = impact.iter().find(|group| group["reason"].is(reason));
        assert_eq!(
            group.and_then(|group| group["cases"].num()),
            Some(1.0),
            "{reason}"
        );
    }
    Ok(())
}

#[test]
fn unmapped_blocked_untested_and_stale_inputs_remain_in_the_denominator() -> Result {
    let mut example = Example::new(1, 3)?;
    drop_last(&mut example.report, "projects.0.inventory");
    put(&mut example.report, "rows.0.reused", true);
    put(&mut example.report, "rows.1.execution", "blocked");
    put(&mut example.report, "rows.2.execution", "untested");
    put(&mut example.report, "rows.3.localeMatch", "mismatch");
    let result = example.replayed()?;
    for (section, field, expected) in [
        ("replay", "planned", 9.0),
        ("replay", "failed", 4.0),
        ("replay", "unmeasured", 3.0),
        ("replay", "executed", 2.0),
        ("observations", "comparedImages", 0.0),
        ("observations", "mismatchedLocales", 0.0),
        ("observations", "notRendered", 0.0),
    ] {
        assert_eq!(result[section][field].num(), Some(expected), "{field}");
    }
    let discovery = &result["checks"]["discovery"];
    assert_eq!(
        (discovery["passed"].num(), discovery["total"].num()),
        (Some(2.0), Some(3.0))
    );
    same(
        &result["replay"]["byProject"],
        r#"[{"app":"app0","planned":9,"executed":2,"clean":2,"blocked":4,"unmeasured":3}]"#,
    )?;
    assert_eq!(result["replay"]["causes"]["unbound-case"].num(), Some(1.0));
    assert_eq!(
        result["replay"]["causes"]["missing-screen"].num(),
        Some(3.0)
    );
    for field in ["revision", "build", "modelHash"] {
        let mut stale = example.report.clone();
        put(&mut stale, &format!("projects.0.{field}"), "stale");
        let result = evaluate(&example.plan, &[stale], None)?;
        assert_eq!(result["replay"]["unmeasured"].num(), Some(9.0), "{field}");
    }
    example.report.set("binaryHash", Json::Undef);
    assert_eq!(unmeasured(&example)?, Some(9.0));
    Ok(())
}

#[test]
fn extra_states_and_locales_add_checks_without_multiplying_screens() -> Result {
    let mut example = Example::new(1, 1)?;
    put(&mut example.plan, "projects.0.screens.0.times", vec![500.0]);
    let screen = &example.plan["projects"][0]["screens"][0];
    let korean = with(screen, r#"{"route":"/ko","locale":"ko","times":[]}"#)?;
    push(&mut example.plan, "projects.0.screens", korean);
    let result = example.replayed()?;
    assert_eq!(result["replay"]["planned"].num(), Some(9.0));
    assert_eq!(result["replay"]["screens"].num(), Some(1.0));
    assert!(result["checks"]["discovery"]["status"].is("fail"));
    assert_eq!(result["checks"]["discovery"]["total"].num(), Some(1.0));
    Ok(())
}

#[test]
fn duplicated_identities_and_unrelated_campaigns_are_rejected() -> Result {
    let mut example = Example::new(2, 1)?;
    let mut copy = example.plan.clone();
    let repository = example.plan["projects"][0]["repository"]
        .str()
        .unwrap_or_default();
    put(
        &mut copy,
        "projects.1.repository",
        repository.to_uppercase(),
    );
    let report = std::slice::from_ref(&example.report);
    fails(evaluate(&copy, report, None), "Duplicate repository");
    let twice = [example.report.clone(), example.report.clone()];
    fails(evaluate(&example.plan, &twice, None), "Duplicate project");
    let mut duplicate = example.report.clone();
    push(&mut duplicate, "rows", &example.report["rows"][0]);
    fails(
        evaluate(&example.plan, &[duplicate], None),
        "Duplicate replay",
    );
    let mut foreign = example.proof.clone();
    put(&mut foreign, "cases.0.evidenceKey", "foreign");
    fails(example.with_proof(&foreign), "Unbound measurement");
    let first = example.proof["cases"][0].clone();
    push(&mut example.proof, "cases", first);
    fails(example.scored(), "Duplicate measurement");
    drop_last(&mut example.report, "rows");
    fails(example.scored(), "does not match");
    let screen = example.plan["projects"][0]["screens"][0].clone();
    push(&mut example.plan, "projects.0.screens", screen);
    fails(example.replayed(), "Duplicate planned");
    Ok(())
}

#[test]
fn a_default_screen_needs_explicit_resource_evidence() -> Result {
    for (value, problem) in [
        ("true", "mocked-resource"),
        (r#""$absent""#, "resource-evidence-missing"),
        ("null", "resource-evidence-missing"),
        (r#""false""#, "resource-evidence-missing"),
    ] {
        let mut example = Example::new(1, 1)?;
        example.reseal(&format!(r#"{{"mockedResources":{value}}}"#))?;
        let result = example.replayed()?;
        assert_eq!(result["replay"]["withDiagnostics"].num(), Some(1.0));
        assert!(has(&result["cases"][0]["problems"], problem), "{value}");
    }
    Ok(())
}

#[test]
fn legacy_and_incomplete_cascade_evidence_cannot_count_as_clean() -> Result {
    for value in [r#""$absent""#, "null", "-1", "0.5", r#""0""#, "{}", "2"] {
        let mut example = Example::new(1, 1)?;
        example.reseal(&format!(r#"{{"unknownSheetCount":{value}}}"#))?;
        let result = example.replayed()?;
        assert_eq!(result["replay"]["executed"].num(), Some(3.0));
        assert_eq!(result["replay"]["withDiagnostics"].num(), Some(1.0));
        let problem = if value == "2" {
            r#"["unreadable-stylesheet"]"#
        } else {
            r#"["stylesheet-evidence-missing"]"#
        };
        same(&result["cases"][0]["problems"], problem)?;
    }
    Ok(())
}

#[test]
fn time_evidence_is_checked_for_each_planned_fresh_execution() -> Result {
    let horizon = r#""timeEvidence":{"settleMs":500,"capped":false,"beyondHorizon":true,"maxStates":8,"horizonMs":10000}"#;
    let mut example = Example::new(1, 1)?;
    let original = example.report["rows"][0].clone();
    for patch in [
        r#"{"timeEvidence":"$absent"}"#,
        r#"{"truncatedStates":"$absent"}"#,
        &format!("{{{horizon}}}"),
        r#"{"offeredTimes":[500,1000.2]}"#,
        r#"{"offeredTimes":[500,501,501]}"#,
        r#"{"offeredTimes":[500,502,501]}"#,
        r#"{"offeredTimes":[500,10501]}"#,
    ] {
        put(&mut example.report, "rows.0", &original);
        example.reseal(patch)?;
        let result = example.replayed()?;
        assert!(
            has(&result["cases"][0]["problems"], "time-evidence-missing"),
            "{patch}"
        );
        assert_eq!(result["replay"]["withDiagnostics"].num(), Some(1.0));
        same(&result["replay"]["timeGroups"], r#"{"missing":1}"#)?;
    }
    let truncated = format!(r#"{horizon},"truncatedStates":true"#);
    put(&mut example.report, "rows.0", &original);
    example.reseal(&format!("{{{truncated}}}"))?;
    put(&mut example.plan, "projects.0.screens.0.times", vec![555.0]);
    for patch in [
        r#"{"state":"time:555"}"#,
        &format!(r#"{{"route":"/unplanned",{truncated}}}"#),
    ] {
        push(
            &mut example.report,
            "rows",
            sealed(&with(&original, patch)?),
        );
    }
    let result = example.replayed()?;
    same(
        &result["replay"]["timeGroups"],
        r#"{"horizon":1,"missing":1}"#,
    )?;
    same(&result["cases"][0]["problems"], r#"["truncated-states"]"#)?;
    let mut cases = result["cases"].items().iter();
    let timed =
        cases.find(|case| case["state"].is("time:555") && case["width"].num() == Some(390.0));
    assert!(has(
        &timed.ok_or("No timed case")?["problems"],
        "time-evidence-missing"
    ));
    Ok(())
}

#[test]
fn release_cases_require_exact_input_and_asset_identities() -> Result {
    let mut example = Example::new(1, 1)?;
    let actual = |example: &mut Example, field: &str, value: Json| {
        put(&mut example.report, &format!("projects.0.{field}"), value);
    };
    let expected = |example: &mut Example, field: &str, value: Json| {
        put(&mut example.plan, &format!("projects.0.{field}"), value);
    };
    actual(&mut example, "inputEvidenceVersion", Json::Undef);
    assert_eq!(unmeasured(&example)?, Some(3.0));
    actual(&mut example, "inputEvidenceVersion", 1.0.into());
    let prefix = Json::from(hashed("/site/v1/"));
    actual(&mut example, "assetPrefixHash", prefix.clone());
    assert_eq!(unmeasured(&example)?, Some(3.0));
    expected(&mut example, "assetPrefixHash", prefix.clone());
    assert_eq!(executed(&example)?, Some(3.0));
    actual(&mut example, "sitePrefixHash", prefix.clone());
    actual(&mut example, "assetPrefixHash", Json::Undef);
    assert_eq!(unmeasured(&example)?, Some(3.0));
    expected(&mut example, "sitePrefixHash", prefix);
    fails(example.replayed(), "Expected project");
    expected(&mut example, "assetPrefixHash", Json::Undef);
    assert_eq!(executed(&example)?, Some(3.0));
    for (field, value) in [("inputsHash", "sibling"), ("inputAssetsHash", "data")] {
        actual(&mut example, field, hashed(value).into());
        assert_eq!(unmeasured(&example)?, Some(3.0), "{field}");
        expected(&mut example, field, hashed(value).into());
        assert_eq!(executed(&example)?, Some(3.0), "{field}");
    }
    expected(&mut example, "inputAssetsHash", hashed("other").into());
    assert_eq!(unmeasured(&example)?, Some(3.0));
    expected(&mut example, "inputsHash", Json::Undef);
    fails(example.replayed(), "Expected project");
    Ok(())
}

#[test]
fn a_stylesheet_snapshot_requires_exact_plan_and_version_evidence() -> Result {
    let mut example = Example::new(1, 1)?;
    let sheet = hashed("sheet");
    for (in_plan, field, value, count, expected) in [
        (
            false,
            "stylesheetCacheHash",
            Json::from(sheet.as_str()),
            None,
            None,
        ),
        (
            false,
            "inputEvidenceVersion",
            2.0.into(),
            Some("unmeasured"),
            None,
        ),
        (
            true,
            "stylesheetCacheHash",
            hashed("other").into(),
            Some("unmeasured"),
            None,
        ),
        (
            true,
            "stylesheetCacheHash",
            sheet.as_str().into(),
            Some("executed"),
            None,
        ),
        (
            false,
            "inputEvidenceVersion",
            1.0.into(),
            Some("unmeasured"),
            None,
        ),
        (
            false,
            "stylesheetCacheHash",
            Json::Undef,
            Some("unmeasured"),
            None,
        ),
        (
            true,
            "stylesheetCacheHash",
            "bad".into(),
            None,
            Some("Expected project"),
        ),
    ] {
        let target = if in_plan {
            &mut example.plan
        } else {
            &mut example.report
        };
        put(target, &format!("projects.0.{field}"), value);
        if let Some(count) = count {
            assert_eq!(
                example.replayed()?["replay"][count].num(),
                Some(3.0),
                "{field}"
            );
        }
        if let Some(expected) = expected {
            fails(example.replayed(), expected);
        }
    }
    Ok(())
}

#[test]
fn preflight_checks_scope_without_reports_or_a_release_decision() -> Result {
    let plan = Example::new(30, 2)?.plan;
    let result = preflight(&plan)?;
    assert_eq!(result["scopeComplete"].bool(), Some(true));
    same(&result["gaps"], "[]")?;
    assert_eq!(result["screens"].num(), Some(60.0));
    assert_eq!(result["plannedCases"].num(), Some(180.0));
    same(&result["languages"], r#"["en","ko"]"#)?;
    for field in ["ready", "campaign", "evidenceKey"] {
        assert!(!result.has(field));
    }
    Ok(())
}

#[test]
fn preflight_distinguishes_unplanned_interactions_no_applicability_and_timed_variants() -> Result {
    let mut plan = Example::new(30, 1)?.plan;
    for index in 0..30 {
        put(
            &mut plan,
            &format!("projects.{index}.screens.0.dynamic"),
            Vec::<Json>::new(),
        );
    }
    put(&mut plan, "projects.0.screens.0.times", vec![0.0, 200.0]);
    put(&mut plan, "projects.0.screens.0.dynamic", Json::Undef);
    put(&mut plan, "projects.0.screens.0.probes", Json::Undef);
    put(&mut plan, "projects.1.screens.0.locale", "en-US");
    put(&mut plan, "projects.1.screens.0.dynamic", vec!["scroll"]);
    let result = preflight(&plan)?;
    same(
        &result["gaps"],
        r#"["languages","probes","dynamic","lazyLoad","stateChange"]"#,
    )?;
    assert_eq!(result["scopeComplete"].bool(), Some(false));
    same(&result["languages"], r#"["en"]"#)?;
    same(
        &result["applicableCases"],
        r#"{"lazyLoad":0,"scroll":3,"stateChange":0}"#,
    )?;
    assert_eq!(result["plannedCases"].num(), Some(96.0));
    assert_eq!(result["casesWithoutProbes"].num(), Some(9.0));
    assert_eq!(result["casesWithoutDynamicScope"].num(), Some(9.0));
    same(
        &result["missing"],
        r#"[{"app":"app0","id":"screen0","route":"/0","locale":"en","missingProbes":true,"missingDynamic":true}]"#,
    )?;
    put(&mut plan, "projects.0.screens.0.times", vec![0.0, 0.0]);
    fails(preflight(&plan), "Duplicate planned case");
    Ok(())
}

#[test]
fn preflight_uses_the_project_threshold_and_screen_identity_across_locales() -> Result {
    let mut plan = Example::new(29, 1)?.plan;
    let korean = with(
        &plan["projects"][0]["screens"][0],
        r#"{"route":"/ko","locale":"ko"}"#,
    )?;
    push(&mut plan, "projects.0.screens", korean);
    same(&preflight(&plan)?["gaps"], r#"["projects"]"#)?;
    assert_eq!(preflight(&plan)?["screens"].num(), Some(29.0));
    put(&mut plan, "projects.1.repository", "ORG/APP0");
    fails(preflight(&plan), "Duplicate repository");
    Ok(())
}

#[test]
fn input_preflight_binds_the_same_artifacts_as_the_scorer() -> Result {
    let mut example = Example::new(2, 1)?;
    let compare = |report: &Json| compare_inputs(&example.plan, std::slice::from_ref(report));
    same(
        &compare(&example.report)?,
        r#"{"inputsMatch":true,"mismatches":[],"missingCases":[]}"#,
    )?;
    for key in [
        "binaryHash",
        "build",
        "revision",
        "modelHash",
        "inputsHash",
        "inputAssetsHash",
        "inputEvidenceVersion",
        "stylesheetCacheHash",
        "originHash",
        "assetPrefixHash",
        "sitePrefixHash",
    ] {
        let mut changed = example.report.clone();
        let path = if key == "binaryHash" {
            key.into()
        } else {
            format!("projects.0.{key}")
        };
        put(&mut changed, &path, hashed("new"));
        let result = compare(&changed)?;
        assert_eq!(result["inputsMatch"].bool(), Some(false), "{key}");
        same(
            &result["mismatches"][0],
            &format!(r#"{{"app":"app0","fields":["{key}"]}}"#),
        )?;
        let scored = evaluate(&example.plan, &[changed], None)?;
        assert!(scored["cases"][0]["evidenceKey"].is_null());
    }
    put(&mut example.report, "projects.0.inputsHash", Json::Undef);
    let result = compare_inputs(&example.plan, std::slice::from_ref(&example.report))?;
    same(&result["mismatches"][0]["fields"], r#"["inputsHash"]"#)
}

#[test]
fn input_checks_distinguish_missing_unexpected_and_duplicate_projects_and_cases() -> Result {
    let Example { plan, report, .. } = Example::new(2, 1)?;
    let twice = [report.clone(), report.clone()];
    fails(compare_inputs(&plan, &twice), "Duplicate application");
    let mut changed = report.clone();
    put(&mut changed, "projects.0.app", "other");
    same(
        &compare_inputs(&plan, &[changed])?["mismatches"],
        r#"[{"app":"app0","fields":["missingProject"]},{"app":"other","fields":["unexpectedProject"]}]"#,
    )?;
    for key in ["locale", "state", "width", "height", "route"] {
        let mut changed = report.clone();
        put(&mut changed, &format!("rows.0.{key}"), "changed");
        let result = compare_inputs(&plan, &[changed])?;
        assert_eq!(result["inputsMatch"].bool(), Some(false));
        assert_eq!(result["missingCases"].items().len(), 1);
        assert!(
            result["missingCases"][0][key] == report["rows"][0][key],
            "{key}"
        );
        assert!(!result.has("ready"));
    }
    Ok(())
}
