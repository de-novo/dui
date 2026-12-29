//! Scores, proofs and the commands that print the release decision.
use super::{
    report::{Example, drop_last, hashed},
    *,
};
use crate::{proof::combine, readiness::preflight, run};

fn failed(result: &Json) -> Vec<String> {
    let names = result["failed"].items().iter().filter_map(Json::str);
    json::sorted(names.map(String::from))
}

fn status<'a>(result: &'a Json, check: &str) -> &'a str {
    result["checks"][check]["status"].str().unwrap_or_default()
}

#[test]
fn a_large_inventory_keeps_one_vote_per_screen_and_exact_boundaries() -> Result {
    let mut example = Example::new(50, 40)?;
    let result = example.scored()?;
    assert_eq!(result["replay"]["executed"].num(), Some(6000.0));
    assert_eq!(result["replay"]["screens"].num(), Some(2000.0));
    assert_eq!(result["checks"]["reloadP95Ms"]["actual"].num(), Some(500.0));
    assert_eq!(result["ready"].bool(), Some(true));
    for (path, value) in [
        ("cases.0.criticalMissing", 1.0),
        ("cases.1.falseVerified", 1.0),
        ("benchmark.sourceWrites", 1.0),
        ("benchmark.reloadMs.0", 501.0),
        ("benchmark.runs", 999.0),
    ] {
        put(&mut example.proof, path, value);
    }
    let result = example.scored()?;
    assert_eq!(result["ready"].bool(), Some(false));
    assert_eq!(
        failed(&result),
        [
            "criticalMissing",
            "falseVerified",
            "reloadP95Ms",
            "runs",
            "sourceWrites"
        ]
    );
    Ok(())
}

#[test]
fn thirty_repositories_suffice_without_a_screen_quota() -> Result {
    for count in [29, 30, 31] {
        let mut example = Example::new(count, 2)?;
        let result = example.scored()?;
        assert_eq!(result["checks"]["projects"]["target"].num(), Some(30.0));
        assert_eq!(result["ready"].bool(), Some(count >= 30));
        let expected: &[&str] = if count < 30 { &["projects"] } else { &[] };
        assert_eq!(failed(&result), expected);
        assert_eq!(result["replay"]["screens"].num(), Some(count as f64 * 2.0));
        assert!(!result["checks"].has("screens"));
        assert_eq!(example.initial["ready"].bool(), Some(false));
        put(&mut example.proof, "benchmark.largeProjectScreens", 999.0);
        assert_eq!(status(&example.scored()?, "largeProjectScreens"), "fail");
    }
    Ok(())
}

#[test]
fn an_execution_alone_never_proves_rendering_safety_or_performance() -> Result {
    let initial = Example::new(1, 1)?.initial;
    assert_eq!(status(&initial, "discovery"), "pass");
    for check in ["rendering", "geometry", "crashes", "criticalMissing"] {
        assert_eq!(status(&initial, check), "unmeasured", "{check}");
    }
    assert_eq!(initial["ready"].bool(), Some(false));
    Ok(())
}

#[test]
fn one_failing_viewport_fails_the_screen_and_missing_evidence_earns_nothing() -> Result {
    let mut example = Example::new(1, 2)?;
    put(&mut example.proof, "cases.1.ssim", 0.949);
    put(
        &mut example.proof,
        "cases.2.geometryErrorsPx",
        vec![Json::Null],
    );
    put(&mut example.proof, "cases.1.dynamic.scroll", false);
    let result = example.scored()?;
    assert_eq!(result["observations"]["belowSsimTarget"].num(), Some(1.0));
    assert_eq!(result["observations"]["comparedImages"].num(), Some(6.0));
    assert_eq!(status(&result, "scroll"), "fail");
    for (check, field, expected) in [
        ("visual", "passed", 1.0),
        ("visual", "total", 2.0),
        ("geometry", "passed", 5.0),
        ("geometry", "total", 6.0),
        ("geometry", "missing", 0.0),
    ] {
        assert_eq!(
            result["checks"][check][field].num(),
            Some(expected),
            "{check} {field}"
        );
    }
    drop_last(&mut example.proof, "cases");
    assert_eq!(status(&example.scored()?, "rendering"), "unmeasured");
    Ok(())
}

#[test]
fn observer_and_time_diagnostics_keep_a_screen_uncertain() -> Result {
    let mut example = Example::new(1, 1)?;
    example.reseal(r#"{"blockers":["intersection-unknown"],"truncatedStates":true}"#)?;
    let initial = example.replayed()?;
    assert_eq!(initial["replay"]["withDiagnostics"].num(), Some(1.0));
    assert_eq!(status(&initial, "rendering"), "unmeasured");
    example.rebind()?;
    let key = example.report["rows"][0]["evidenceKey"].clone();
    put(&mut example.proof, "cases.0.evidenceKey", key);
    let result = example.scored()?;
    assert_eq!(status(&result, "rendering"), "unmeasured");
    assert_eq!(status(&result, "visual"), "pass");
    assert_eq!(
        result["checks"]["criticalMissing"]["actual"].num(),
        Some(0.0)
    );
    put(&mut example.proof, "cases.0.criticalMissing", 6.0);
    assert_eq!(status(&example.scored()?, "criticalMissing"), "fail");
    Ok(())
}

#[test]
fn a_checked_heading_sequence_supplies_content_evidence_only() -> Result {
    let mut example = Example::new(1, 1)?;
    example.each_row(|row| {
        *row = super::report::sealed(&with(row, r#"{"expectations":["headings"]}"#)?);
        Ok(())
    })?;
    let result = example.replayed()?;
    for case in result["cases"].items() {
        assert!(!has(&case["problems"], "missing-screen-proof"));
    }
    assert_eq!(status(&result, "visual"), "unmeasured");
    assert_eq!(status(&result, "rendering"), "unmeasured");
    Ok(())
}

#[test]
fn preselected_geometry_probes_bind_the_exact_order_count_and_absences() -> Result {
    let mut example = Example::new(1, 1)?;
    let probes = "projects.0.screens.0.probes";
    put(&mut example.plan, probes, vec!["title", "toolbar", "title"]);
    fails(example.replayed(), "unique geometry");
    put(&mut example.plan, probes, vec!["title", "toolbar"]);
    let fresh = example.replayed()?;
    assert_eq!(fresh["checks"]["geometry"]["missing"].num(), Some(6.0));
    same(&fresh["cases"][0]["probes"], r#"["title","toolbar"]"#)?;
    example.rebind()?;
    fails(example.scored(), "Geometry probes");
    example.each_case(|_, case| {
        case.set("probes", vec!["toolbar", "title"]);
        case.set("geometryErrorsPx", vec![0.0, 4.0]);
    });
    fails(example.scored(), "Geometry probes");
    example.each_case(|_, case| case.set("probes", vec!["title", "toolbar"]));
    assert_eq!(
        example.scored()?["checks"]["geometry"]["passed"].num(),
        Some(6.0)
    );
    drop_last(&mut example.proof, "cases.1.geometryErrorsPx");
    fails(example.scored(), "Geometry probes");
    Ok(())
}

#[test]
fn interaction_success_must_cover_the_declared_scope_across_variants() -> Result {
    let mut example = Example::new(30, 2)?;
    example.each_case(|index, case| {
        if index > 0 {
            case.set("dynamic", Json::Undef);
        }
    });
    let result = example.scored()?;
    assert_eq!(result["ready"].bool(), Some(false));
    let scroll = &result["checks"]["scroll"];
    assert_eq!(
        (scroll["passed"].num(), scroll["missing"].num()),
        (Some(1.0), Some(179.0))
    );
    assert_eq!(status(&result, "scroll"), "unmeasured");
    for project in 0..30 {
        for screen in 0..2 {
            let path = format!("projects.{project}.screens.{screen}.dynamic");
            put(&mut example.plan, &path, Vec::<Json>::new());
        }
    }
    example.rebind()?;
    assert_eq!(status(&example.scored()?, "scroll"), "unmeasured");
    put(
        &mut example.plan,
        "projects.0.screens.0.dynamic",
        vec!["scroll"],
    );
    example.each_case(|index, case| {
        if index < 3 {
            case.set("dynamic", obj! { "scroll" => true });
        }
    });
    example.rebind()?;
    assert_eq!(status(&example.scored()?, "scroll"), "pass");
    put(
        &mut example.plan,
        "projects.1.screens.0.dynamic",
        Json::Undef,
    );
    example.rebind()?;
    assert_eq!(status(&example.scored()?, "scroll"), "unmeasured");
    Ok(())
}

#[test]
fn unplanned_geometry_earns_nothing_and_missing_elements_are_failures() -> Result {
    let mut example = Example::new(1, 1)?;
    example.each_case(|_, case| case.set("geometryErrorsPx", vec![Json::Null]));
    assert_eq!(status(&example.scored()?, "geometry"), "fail");
    put(
        &mut example.plan,
        "projects.0.screens.0.probes",
        Json::Undef,
    );
    example.each_case(|_, case| case.set("geometryErrorsPx", vec![0.0; 1000]));
    example.rebind()?;
    let result = example.scored()?;
    let geometry = &result["checks"]["geometry"];
    assert_eq!(status(&result, "geometry"), "unmeasured");
    assert_eq!(
        (geometry["total"].num(), geometry["passed"].num()),
        (Some(3.0), Some(0.0))
    );
    Ok(())
}

#[test]
fn planned_languages_and_malformed_observations_cannot_certify_a_release() -> Result {
    let mut example = Example::new(1, 2)?;
    assert_eq!(status(&example.replayed()?, "locales"), "unmeasured");
    put(&mut example.proof, "cases.3.localeMatched", false);
    assert_eq!(
        example.scored()?["checks"]["locales"]["actual"].num(),
        Some(1.0)
    );
    put(&mut example.proof, "cases.3.ssim", 2.0);
    fails(example.scored(), "SSIM");
    put(&mut example.proof, "cases.3.ssim", Json::Undef);
    put(&mut example.proof, "benchmark.runs", "1000");
    fails(example.scored(), "benchmark runs");
    Ok(())
}

#[test]
fn failed_live_lookups_count_once_per_planned_script_failure_without_changing_scores() -> Result {
    let mut example = Example::new(2, 2)?;
    let blocked = |row: &mut Json| {
        row.set("execution", "blocked");
        row.set("reason", "execution-input-missing");
        row.set("executionCause", "script-execution");
        Ok(())
    };
    example.each_row(blocked)?;
    let before = example.replayed()?;
    let retry = data(
        r#"{"requestedSites":1,"snapshots":6,"replies":6,"confirmedSites":1,"nonFiniteAnswers":16,
            "unresolvedSiteSnapshots":0,"unresolvedDependentSnapshots":4,"traceTruncated":false,"probeSucceeded":true,
            "layoutIssues":["intrinsic-size"],
            "rectangleMisses":{"layoutLimit":12,"missingBox":4,"noReply":0,"private":1}}"#,
    )?;
    example.each_row(|row| {
        row.set("rectangleRetry", &retry);
        Ok(())
    })?;
    let after = example.replayed()?;
    same(
        &after["replay"]["rectangleGroups"],
        r#"{"layoutLimit+missingBox":12}"#,
    )?;
    assert!(after["checks"] == before["checks"]);
    assert!(after["replay"]["impact"] == before["replay"]["impact"]);
    put(
        &mut example.report,
        "rows.0.rectangleRetry.rectangleMisses.noReply",
        128.0,
    );
    put(&mut example.report, "rows.1.build", hashed("stale"));
    put(
        &mut example.report,
        "rows.2.executionCause",
        "script-origin",
    );
    put(
        &mut example.report,
        "rows.3.rectangleRetry.rectangleMisses",
        Json::Null,
    );
    let changed = example.replayed()?;
    same(
        &changed["replay"]["rectangleGroups"],
        r#"{"layoutLimit+missingBox":8}"#,
    )
}

#[test]
fn mutation_combinations_count_only_matching_failures_and_never_confer_eligibility() -> Result {
    let mut example = Example::new(2, 2)?;
    example.each_row(|row| {
        row.set("execution", "blocked");
        row.set("reason", "execution-proof-missing");
        row.set("executionCause", "unproven-document-mutation");
        Ok(())
    })?;
    let before = example.replayed()?;
    example.each_row(|row| {
        row.set("mutationPattern", vec!["script", "clone"]);
        Ok(())
    })?;
    let after = example.replayed()?;
    same(&after["replay"]["mutationGroups"], r#"{"clone+script":12}"#)?;
    assert!(after["checks"] == before["checks"]);
    assert!(after["replay"]["impact"] == before["replay"]["impact"]);
    put(
        &mut example.report,
        "rows.0.mutationPattern",
        vec!["private-tag"],
    );
    put(&mut example.report, "rows.1.build", hashed("stale"));
    put(
        &mut example.report,
        "rows.2.reason",
        "execution-input-missing",
    );
    let changed = example.replayed()?;
    same(
        &changed["replay"]["mutationGroups"],
        r#"{"clone+script":9}"#,
    )
}

/// Keep only these fields of every case, and one interaction or none.
fn part(proof: &Json, fields: &[&str], dynamic: &[&str]) -> Json {
    let cases: Vec<Json> = proof["cases"]
        .items()
        .iter()
        .map(|case| {
            let mut kept = obj! { "evidenceKey" => &case["evidenceKey"] };
            for field in fields {
                kept.set(*field, &case[*field]);
            }
            if !dynamic.is_empty() {
                let mut observed = obj! {};
                for name in dynamic {
                    observed.set(*name, &case["dynamic"][*name]);
                }
                kept.set("dynamic", observed);
            }
            kept
        })
        .collect();
    obj! { "version" => 1.0, "campaign" => &proof["campaign"], "cases" => cases }
}

fn load(example: &Example) -> Json {
    obj! {
        "version" => 1.0,
        "campaign" => &example.proof["campaign"],
        "cases" => Vec::<Json>::new(),
        "benchmark" => &example.proof["benchmark"],
        "workload" => obj! { "binaryHash" => &example.plan["binaryHash"] },
    }
}

#[test]
fn independent_observations_give_the_same_decision_in_any_order() -> Result {
    let example = Example::new(30, 2)?;
    let mut pixels = part(&example.proof, &["ssim", "geometryErrorsPx", "probes"], &[]);
    let reversed: Vec<Json> = pixels["cases"].items().iter().rev().cloned().collect();
    pixels.set("cases", reversed);
    let review = [
        "rendered",
        "localeMatched",
        "criticalMissing",
        "falseVerified",
    ];
    let observations = part(&example.proof, &review, &["scroll"]);
    let interactions = part(&example.proof, &[], &["stateChange", "lazyLoad"]);
    let load = load(&example);
    let mut all = [load.clone(), pixels.clone(), observations, interactions];
    let expected = example.scored()?;
    assert_eq!(expected["ready"].bool(), Some(true));
    for _ in 0..2 {
        let joined = combine(&all)?;
        assert!(joined["workload"] == load["workload"]);
        assert!(example.with_proof(&joined)? == expected);
        all.reverse();
    }
    let partial = example.with_proof(&combine(&[pixels, load])?)?;
    assert_eq!(partial["ready"].bool(), Some(false));
    assert_eq!(partial["observations"]["rendered"].num(), Some(0.0));
    assert_eq!(status(&partial, "geometry"), "unmeasured");
    put(&mut all[2], "cases.0.criticalMissing", 1.0);
    assert_eq!(
        failed(&example.with_proof(&combine(&all)?)?),
        ["criticalMissing"]
    );
    Ok(())
}

#[test]
fn partial_proofs_cannot_overwrite_failures_or_mix_incompatible_runs() -> Result {
    let example = Example::new(1, 1)?;
    let proof = &example.proof;
    let part = |fields: &str| {
        let key = obj! { "evidenceKey" => &proof["cases"][0]["evidenceKey"] };
        let case = with(&key, fields)?;
        Ok::<_, crate::Error>(
            obj! { "version" => 1.0, "campaign" => &proof["campaign"], "cases" => vec![case] },
        )
    };
    let first = part(r#"{"rendered":false,"dynamic":{"scroll":false}}"#)?;
    let mut campaign = first.clone();
    campaign.set("campaign", hashed("other"));
    campaign.set("cases", Vec::<Json>::new());
    let mut twice = first.clone();
    push(&mut twice, "cases", &first["cases"][0]);
    let mut empty = proof.clone();
    empty.set("cases", Vec::<Json>::new());
    for (a, b, expected) in [
        (
            &first,
            part(r#"{"rendered":true}"#)?,
            "Duplicate measurement field",
        ),
        (
            &first,
            part(r#"{"dynamic":{"scroll":true}}"#)?,
            "Duplicate interaction",
        ),
        (&first, campaign, "campaign"),
        (&first, twice, "Duplicate measurement"),
        (
            &part(r#"{"probes":["title"]}"#)?,
            part(r#"{"geometryErrorsPx":[1]}"#)?,
            "Incomplete geometry",
        ),
        (proof, empty, "Multiple benchmark"),
        (
            &first,
            part(r#"{"criticalMissing":-1}"#)?,
            "criticalMissing",
        ),
    ] {
        fails(combine(&[a.clone(), b]), expected);
    }
    let foreign = part(&format!(r#"{{"evidenceKey":"{}"}}"#, hashed("foreign")))?;
    fails(
        example.with_proof(&combine(&[first, foreign])?),
        "Unbound measurement",
    );
    Ok(())
}

/// What a command prints and whether it exits with success.
fn command(args: &[&str]) -> Result<(Json, bool)> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let report = run(&args)?;
    Ok((data(&report.text)?, report.passed))
}

#[test]
fn the_preflight_command_reads_only_the_inventory() -> Result {
    let folder = Folder::new()?;
    let mut plan = Example::new(30, 2)?.plan;
    plan.set("reports", vec!["absent-report.json"]);
    let file = folder.put("inventory.json", &plan)?;
    let file = file.to_string_lossy();
    let (printed, passed) = command(&["readiness", &file, "--preflight"])?;
    assert!(passed && printed == preflight(&plan)?);
    put(&mut plan, "projects.0.screens.0.probes", Json::Undef);
    folder.put("inventory.json", &plan)?;
    let (printed, passed) = command(&["readiness", &file, "--preflight"])?;
    assert!(!passed);
    same(&printed["gaps"], r#"["probes"]"#)?;
    let proof = [
        "readiness",
        &file,
        "--preflight",
        "--proof=absent-proof.json",
    ];
    fails(command(&proof), "Invalid arguments");
    Ok(())
}

#[test]
fn the_readiness_command_binds_proofs_to_the_reports_and_binary() -> Result {
    let folder = Folder::new()?;
    let mut example = Example::new(30, 2)?;
    example.plan.set("reports", vec!["report.json"]);
    example.rebind()?;
    let inventory = folder.put("inventory.json", &example.plan)?;
    folder.put("report.json", &example.report)?;
    let mut load = load(&example);
    folder.put("load.json", &load)?;
    let mut review = example.proof.clone();
    review.set("benchmark", Json::Undef);
    folder.put("review.json", &review)?;
    let scored = |files: &[&str]| {
        let mut args = vec![
            "readiness".to_owned(),
            inventory.to_string_lossy().into_owned(),
        ];
        args.extend(
            files
                .iter()
                .map(|file| format!("--proof={}", folder.path(file).display())),
        );
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        command(&args)
    };
    let (printed, passed) = scored(&["load.json", "review.json"])?;
    assert!(passed && printed == example.scored()?);
    let (printed, passed) = scored(&["load.json"])?;
    assert_eq!((printed["ready"].bool(), passed), (Some(false), false));
    put(&mut load, "workload.binaryHash", hashed("stale"));
    folder.put("load.json", &load)?;
    fails(scored(&["load.json"]), "Workload does not match");
    fails(
        scored(&["load.json", "review.json"]),
        "Workload does not match",
    );
    Ok(())
}

#[test]
fn the_digest_command_prints_what_an_inventory_pins() -> Result {
    let folder = Folder::new()?;
    let path = |path: &Path| path.to_string_lossy().into_owned();
    folder.write("photo.bin", "image")?;
    let inputs = folder.write(
        "inputs.json",
        r#"{"assets":{"photo":{"file":"photo.bin"}}}"#,
    )?;
    folder.write("build/index.html", "page")?;
    let (cache, _) = super::cache::stylesheet(&folder)?;
    let (printed, _) = command(&["digest", "inputs", &path(&inputs)])?;
    let expected = crate::files::input_evidence(Some(&inputs))?;
    assert!(printed["inputsHash"] == expected.0 && printed["inputAssetsHash"] == expected.1);
    let (printed, _) = command(&["digest", "stylesheets", &path(&cache)])?;
    assert!(printed["stylesheetCacheHash"].is(&crate::files::digest(&cache)?));
    let build = folder.path("build");
    let (printed, _) = command(&["digest", "build", &path(&build)])?;
    assert!(printed["build"].is(&crate::files::digest(&build)?));
    fails(command(&["digest", "other", "x"]), "usage");
    Ok(())
}
