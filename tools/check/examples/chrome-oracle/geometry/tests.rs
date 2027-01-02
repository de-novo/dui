//! Frozen model, Chrome and renderer inputs from the pre-migration command tests.
use super::*;
use measure::{Rect, bounds, classify, comparison, measure};

fn case(name: &str) -> Value {
    let mut cases: Value = serde_json::from_str(include_str!("cases.json")).expect("saved cases");
    cases[name].take()
}

fn compare(data: &Value) -> Value {
    let model = &data["model"];
    let mut report = json!({"colorScheme": scheme(&data["chrome"], None)});
    rows::compare(
        &mut report,
        model,
        &model["components"][0],
        &data["chrome"],
        &data["boxes"],
        Mode::Identity,
    );
    report
}

fn printed(report: &Value) -> String {
    let mut out = Vec::new();
    summary::print(report, &mut out).expect("summary");
    String::from_utf8(out).expect("text")
}

/// Every excluded node with its uncertain sources, nearest first.
fn chains(report: &Value) -> Value {
    let sources = &report["positioningSources"];
    js::items(&report["positioningExclusions"])
        .iter()
        .map(|row| {
            let ids: Vec<_> = std::iter::successors(row["sourceNodeId"].as_str(), |id| {
                sources[*id]["parentSourceNodeId"].as_str()
            })
            .take(10)
            .collect();
            (js::text(&row["nodeId"]), json!(ids))
        })
        .collect()
}

fn row(key: &str, actual: Rect, expected: Rect, parent: Option<&Value>) -> Value {
    let mut r = json!({"nodeId": key, "renderer": bounds(actual), "oracle": bounds(expected)});
    measure(&mut r, actual, expected);
    if let Some(parent) = parent {
        r["parentNodeId"] = parent["nodeId"].clone();
        r["relativeToParent"] = comparison(
            actual,
            expected,
            (&parent["renderer"], &parent["oracle"]),
            false,
        );
    }
    r
}

#[test]
fn root_shift_propagates_through_descendants() {
    let root = row("root", [20., 24., 100., 100.], [0., 0., 100., 100.], None);
    let child = row(
        "child",
        [30., 34., 80., 20.],
        [10., 10., 80., 20.],
        Some(&root),
    );
    let grandchild = row(
        "grandchild",
        [35., 39., 30., 10.],
        [15., 15., 30., 10.],
        Some(&child),
    );
    let mut rows = [root, child, grandchild];
    classify(&mut rows);
    assert_eq!(
        rows.map(|r| js::text(&r["geometryClassification"])),
        ["root-cause", "inherited-drift", "inherited-drift"]
    );
}

#[test]
fn independent_changes_need_a_stable_frame() {
    let rect = [0., 0., 300., 200.];
    let parent = row("parent", rect, rect, None);
    let left = row(
        "left",
        [0., 0., 112., 20.],
        [0., 0., 100., 20.],
        Some(&parent),
    );
    let right = row(
        "right",
        [150., 49., 100., 20.],
        [150., 40., 100., 20.],
        Some(&parent),
    );
    let mut rows = [parent, left, right];
    classify(&mut rows);
    for r in &rows[1..] {
        assert_eq!(r["geometryClassification"], "root-cause");
    }
    classify(&mut rows[1..]);
    assert_eq!(rows[1]["geometryClassification"], "unclassified");
}

#[test]
fn sibling_displaced_by_resize_has_no_local_drift() {
    let rect = [0., 0., 200., 200.];
    let parent = row("parent", rect, rect, None);
    let root = row(
        "root",
        [0., 0., 200., 74.],
        [0., 0., 200., 50.],
        Some(&parent),
    );
    let child = row("child", rect, rect, Some(&root));
    let a = [0., 74., 200., 20.];
    let b = [0., 50., 200., 20.];
    let mut sibling = row("sibling", a, b, Some(&parent));
    sibling["previousSiblingNodeId"] = "root".into();
    sibling["previousSiblingOffset"] = comparison(a, b, (&root["renderer"], &root["oracle"]), true);
    let mut rows = [parent, root, child, sibling];
    classify(&mut rows);
    assert_eq!(rows[1]["geometryClassification"], "root-cause");
    assert_eq!(rows[2]["geometryClassification"], "within-threshold");
    let sibling = &rows[3];
    assert_eq!(sibling["geometryClassification"], "inherited-drift");
    assert_eq!(sibling["relativeToParent"]["deltas"]["y"], 24);
    assert_eq!(sibling["previousSiblingOffset"]["deltas"]["y"], 24);
    assert_eq!(sibling["previousSiblingOffset"]["deltas"]["yFromBottom"], 0);
    assert_eq!(sibling["localMaxAbsDelta"], 0);
}

#[test]
fn independent_svg_frame_can_have_nested_root_causes() {
    let parent = row("parent", [89., 0., 24., 13.], [100., 0., 13., 13.], None);
    let mut child = row(
        "child",
        [97.75, 4.875, 6.5, 3.25],
        [103.25, 4.875, 6.5, 3.25],
        Some(&parent),
    );
    child["independentParentFrame"] = true.into();
    let mut rows = [parent, child];
    classify(&mut rows);
    for r in rows {
        assert_eq!(r["geometryClassification"], "root-cause");
    }
}

#[test]
fn execution_evidence_excludes_even_exact_matches() {
    let mut data = case("screen");
    let verified = compare(&data);
    assert!(verified.get("verification").is_none());
    assert_eq!(verified["summary"]["compared"], 3);
    assert_eq!(verified["summary"]["within4px"]["all"]["count"], 3);
    let known = [
        (
            "layout-read-unknown",
            "layout read unknown",
            "unverifiedLayoutReadUnknown",
        ),
        (
            "never-settled-time-dependent",
            "never-settled time-dependent",
            "unverifiedNeverSettledTimeDependent",
        ),
        (
            "timer-drain-incomplete",
            "timer drain incomplete",
            "unverifiedTimerDrainIncomplete",
        ),
        (
            "script-animation-unverified",
            "script animation not interpolated",
            "unverifiedScriptAnimation",
        ),
        (
            "random-values-unseeded",
            "random values without a seed",
            "unverifiedRandomValues",
        ),
        (
            "shadow-root-unresolved",
            "shadow root unresolved",
            "unverifiedShadowRoot",
        ),
        (
            "unsupported-browser-api",
            "unsupported browser API",
            "unverifiedBrowserApi",
        ),
        (
            "executed-runs-differ",
            "two runs differ",
            "unverifiedRunsDiffer",
        ),
        (
            "dialog-presentation-unverified",
            "dialog presentation unverified",
            "unverifiedDialogPresentation",
        ),
    ];
    for (code, reason, count) in known {
        assert_eq!(verified["summary"][count], 0);
        data["model"]["diagnostics"] = json!([{"code": code}]);
        let report = compare(&data);
        let summary = &report["summary"];
        assert_eq!(
            report["verification"],
            json!({"status": "unverified", "reason": code})
        );
        for (_, _, other) in known {
            assert_eq!(summary[other], if other == count { 3 } else { 0 });
        }
        assert_eq!(summary["compared"], 0);
        assert_eq!(summary["within4px"]["all"]["count"], 0);
        assert_eq!(summary["background"]["compared"], 0);
        assert!(js::items(&report["worst"]).is_empty());
        for row in js::items(&report["rows"]) {
            assert_eq!(row["unverified"], reason);
            assert!(row.get("renderer").is_none());
        }
    }
}

#[test]
fn legacy_exclusions_respect_per_element_markers() {
    let legacy = compare(&case("legacy"));
    assert_eq!(legacy["referenceDeterminism"]["legacy"], true);
    assert_eq!(legacy["summary"]["compared"], 0);
    assert_eq!(legacy["summary"]["unverifiedLegacyUnseededReference"], 1);
    assert_eq!(legacy["rows"][0]["unverified"], "legacy unseeded reference");
    assert_eq!(legacy["rows"][0]["exclusion"], "legacy-unseeded-reference");
    let marked = compare(&case("marked"));
    assert_eq!(marked["summary"]["compared"], 2);
    assert_eq!(marked["summary"]["unverifiedLegacyUnseededReference"], 1);
    assert_eq!(marked["summary"]["within2px"]["all"]["share"], 1);
}

#[test]
fn explicit_unknown_fonts_and_placeholders_are_not_mismatches() {
    let report = compare(&case("font"));
    assert_eq!(report["summary"]["unverifiedFontEvidence"], 1);
    assert_eq!(report["summary"]["compared"], 2);
    assert!(report["rows"][1].get("unverified").is_none());
    assert_eq!(report["rows"][2]["fontEvidence"], "unknown");
    let report = compare(&case("placeholder"));
    assert_eq!(
        report["summary"]["background"],
        json!({"compared": 1, "matching": 1, "mismatched": 0, "notComparable": 1, "properties": {}})
    );
    assert_eq!(
        report["rows"][1]["background"]["reason"],
        "unrenderable (canvas drawing not rasterized)"
    );
    assert_eq!(report["rows"][1]["background"]["comparable"], false);
    assert_eq!(report["colorScheme"]["scheme"], "light");
    let text = printed(&report);
    assert!(text.contains("backgrounds not comparable 1"));
    assert!(text.contains("does not record its emulated color scheme"));
}

#[test]
fn repeated_layers_normalize_positions_sizes_and_color_channels() {
    let actual = json!({
        "background": {"image": "url('a,b'), linear-gradient(red, blue)",
        "size": "auto auto",
        "position": "0px 0px",
        "color": "oklch(0.627955 0.257683 29.2339)"}
    });
    let mut expected = json!({
        "computed": {"backgroundImage": "url('a,b'), linear-gradient(red, blue)",
        "backgroundSize": "auto, auto",
        "backgroundPosition": "0% 0%",
        "backgroundColor": "rgb(253 0 0)"}
    });
    assert_eq!(
        background::compare(&actual, &expected).expect("comparable")["equal"],
        true
    );
    expected["computed"]["backgroundColor"] = "color(srgb 0 0 1)".into();
    assert_eq!(
        background::compare(&actual, &expected).expect("comparable")["mismatches"],
        json!(["color"])
    );
}

#[test]
fn uncertain_positions_keep_approximate_boxes_separate() {
    let report = compare(&case("position"));
    let s = &report["summary"];
    assert_eq!(s["compared"], 2);
    assert_eq!(s["unverifiedPosition"], 3);
    assert!(printed(&report).contains("unverified (unresolved position) 3"));
    assert_eq!(
        chains(&report),
        json!({
            "uncertain-parent": ["uncertain-parent"],
            "uncertain-child": ["uncertain-parent"],
            "uncertain-grandchild": ["uncertain-parent"],
        })
    );
    assert_eq!(
        report["positioningSources"].as_object().map(|s| s.len()),
        Some(1)
    );
    assert_eq!(s["unverifiedPositionRoots"], 1);
    assert_eq!(s["unverifiedPositionDescendants"], 2);
    assert_eq!(
        report["rows"][1]["approximateRenderer"],
        bounds([0., -140., 300., 100.])
    );
    for (i, row) in js::items(&report["rows"])[1..4].iter().enumerate() {
        assert!(row.get("renderer").is_none());
        assert_eq!(row["unverified"], "unresolved position geometry");
        let evidence = &row["positionUncertainty"];
        assert_eq!(evidence["sourceNodeId"], "uncertain-parent");
        assert_eq!(evidence["approximation"], "normal-flow");
        assert_eq!(evidence["properties"], json!(["position"]));
        assert!(js::text(&evidence["reason"]).contains("position is unresolved"));
        assert_eq!(evidence["inherited"], i != 0);
    }
    let independent = &report["rows"][4];
    assert_eq!(independent["nodeId"], "independent");
    assert!(independent.get("unverified").is_none());
    assert!(independent["renderer"].is_object());
}

#[test]
fn nearest_uncertain_root_and_unpaired_ancestor_survive_remeasurement() {
    let mut data = case("nested");
    let report = compare(&data);
    assert_eq!(report["summary"]["compared"], 2);
    assert_eq!(report["summary"]["within4px"]["all"]["count"], 2);
    let reason = |i: usize| data["boxes"][i]["positioning"]["reason"].clone();
    assert_eq!(
        report["positioningSources"],
        json!({
            "outer-root": {"reason": reason(2), "approximation": "normal-flow",
                "properties": ["position"], "parentSourceNodeId": null},
            "nested-root": {"reason": reason(4), "approximation": "normal-flow",
                "properties": ["top"], "parentSourceNodeId": "outer-root"}
        })
    );
    assert_eq!(report["summary"]["relative"]["compared"], 3);
    assert_eq!(
        report["summary"]["relative"]["within4px"]["all"]["count"],
        2
    );
    let rows = &report["relativeRows"];
    let identities: Vec<_> = js::items(rows)
        .iter()
        .map(|r| {
            json!([
                r["nodeId"],
                r["rootNodeId"],
                r["rootReason"],
                r["within4px"]
            ])
        })
        .collect();
    assert_eq!(
        json!(identities),
        json!([
            ["outer-child", "outer-root", reason(2), false],
            ["nested-child", "nested-root", reason(4), true],
            ["nested-grandchild", "nested-root", reason(4), true]
        ])
    );
    assert_eq!(rows[0]["oracle"], bounds([10., 10., 200., 200.]));
    assert_eq!(rows[0]["renderer"], bounds([12., 16., 200., 200.]));
    assert_eq!(rows[0]["maxAbsDelta"], 6);
    assert_eq!(rows[1]["renderer"], bounds([11., 17., 50., 50.]));
    assert_eq!(rows[1]["oracle"], bounds([10., 15., 50., 50.]));
    data["boxes"][0]["positioning"] = json!({"status": "unverified"});
    data["boxes"][7]["positioning"] = json!({"status": "unverified"});
    let before = compare(&data);
    assert_eq!(
        chains(&before),
        json!({
            "body": ["html"],
            "outer-root": ["outer-root", "html"],
            "outer-child": ["outer-root", "html"],
            "nested-root": ["nested-root", "outer-root", "html"],
            "nested-child": ["nested-root", "outer-root", "html"],
            "nested-grandchild": ["nested-root", "outer-root", "html"],
            "independent": ["independent", "html"],
        })
    );
    data["boxes"][4]["positioning"] = Value::Null;
    let after = compare(&data);
    assert_eq!(
        before["summary"]["unverifiedPosition"],
        after["summary"]["unverifiedPosition"]
    );
    assert_eq!(after["summary"]["compared"], 0);
    let remaining = chains(&after);
    for id in ["nested-root", "nested-child", "nested-grandchild"] {
        assert_eq!(remaining[id], json!(["outer-root", "html"]));
    }
}

#[test]
fn html_root_can_supply_a_frame_by_xpath_outside_body_alignment() {
    let mut data = case("html");
    let report = compare(&data);
    assert_eq!(
        report["summary"]["relative"]["within4px"]["all"]["count"],
        2
    );
    assert_eq!(report["summary"]["relative"]["compared"], 2);
    let child = &report["relativeRows"][1];
    assert_eq!(child["nodeId"], "child");
    assert_eq!(child["rootNodeId"], "html");
    assert_eq!(child["renderer"], bounds([20., 30., 100., 50.]));
    assert_eq!(child["oracle"], child["renderer"]);
    data["chrome"]["elements"]
        .as_array_mut()
        .expect("elements")
        .remove(0);
    let report = compare(&data);
    assert_eq!(report["summary"]["relative"]["unpairedRoots"], 1);
    assert_eq!(report["summary"]["relative"]["compared"], 0);
    assert_eq!(report["summary"]["relative"]["exclusions"], 2);
    assert_eq!(
        report["rows"][1]["positionUncertainty"]["relativeExclusion"],
        rows::UNPAIRED
    );
    assert_eq!(
        report["rows"][1]["unverified"],
        "unresolved position geometry"
    );
    assert!(js::items(&report["relativeRows"]).is_empty());
    let source = &report["positioningSources"]["html"];
    assert_eq!(source["parentSourceNodeId"], Value::Null);
    assert_eq!(source["reason"], data["boxes"][0]["positioning"]["reason"]);
    for row in js::items(&report["relativeExclusions"]) {
        assert_eq!(row["rootNodeId"], "html");
        assert_eq!(
            row["excluded"],
            "position-uncertain root has no paired Chrome box"
        );
    }
}

#[test]
fn command_preserves_scores_across_provenance_changes() -> Result {
    let dir = tempfile::tempdir()?;
    let data = case("provenance");
    let mut args = vec!["--component".to_owned(), "test#Root".to_owned()];
    for key in ["model", "chrome", "boxes", "out"] {
        let path = dir.path().join(format!("{key}.json"));
        if key != "out" {
            fs::write(&path, data[key].to_string())?;
        }
        args.extend([format!("--{key}"), path.display().to_string()]);
    }
    let replay = |extra: &[&str]| -> Result<Value> {
        let mut flags = args.clone();
        flags.extend(extra.iter().map(|s| s.to_string()));
        let mut out = Vec::new();
        assert_eq!(run(&flags, &mut out)?, 0);
        let text = String::from_utf8(out)?;
        let report = audit::read_json(&args[9])?;
        assert_eq!(
            text.contains("exploratory"),
            report["provenance"]["exploratory"]
        );
        assert!(text.contains("geometry compared 1/1"));
        assert!(text.contains("root body body: local max 10.00px"));
        assert!(text.contains("worst body body: max 10.00px"));
        Ok(report)
    };
    let sha = "a".repeat(64);
    let mut extra = vec![
        "--model-width",
        "390",
        "--model-height",
        "844",
        "--model-build-sha256",
        &sha,
        "--chrome-build-sha256",
        &sha,
    ];
    let matched = replay(&extra)?;
    assert_eq!(matched["provenance"]["status"], "matched");
    assert_eq!(matched["provenance"]["exploratory"], false);
    assert_eq!(matched["summary"]["within4px"]["all"]["share"], 0);
    let other = "b".repeat(64);
    extra.extend(["--chrome-build-sha256", &other]);
    let different = replay(&extra)?;
    assert_eq!(different["provenance"]["conflicts"], json!(["buildSha256"]));
    assert_eq!(different["provenance"]["exploratory"], true);
    let resized = replay(&["--width", "1440"])?;
    assert_eq!(resized["provenance"]["conflicts"], json!(["render.width"]));
    let legacy = replay(&[])?;
    assert_eq!(
        legacy["provenance"]["missing"],
        json!([
            "model.buildSha256",
            "chrome.buildSha256",
            "model.width",
            "model.height"
        ])
    );
    assert_eq!(legacy["provenance"]["status"], "insufficient");
    assert_eq!(legacy["provenance"]["exploratory"], true);
    assert_eq!(resized["rows"], matched["rows"]);
    // Only the evidence may differ between runs of the same inputs.
    let scored = |report: &Value| {
        let mut report = report.clone();
        report["provenance"].take();
        report
    };
    for report in [different, legacy] {
        assert_eq!(scored(&report), scored(&matched));
    }
    args[1] = "missing".into();
    assert_eq!(
        run(&args, &mut Vec::new())
            .expect_err("unknown component")
            .to_string(),
        "component not found: missing"
    );
    assert_eq!(run(&[], &mut Vec::new())?, 2);
    // The boxes always come from a file: nothing draws the page to get them.
    let at = args.iter().position(|arg| arg == "--boxes").expect("boxes");
    args.drain(at..at + 2);
    assert_eq!(run(&args, &mut Vec::new())?, 2);
    Ok(())
}

#[test]
fn text_in_a_font_of_the_machine_is_named_and_still_compared() -> Result {
    let mut data = case("provenance");
    data["model"]["documentStyle"]["fontFaces"] = json!([{"family": "Page Font"}]);
    let line = |family: &str| json!({"text": "a", "style": {"font": {"family": family}}});
    let mut report = |lines: Value| {
        data["boxes"][0]["textLines"] = lines;
        let nodes = alignment::collect_model(&data["model"]["components"][0]["root"]);
        let mut boxes = data["boxes"].clone();
        evidence::add(&mut boxes, &data["model"], &data["chrome"], &nodes);
        let mut run = data.clone();
        run["boxes"] = boxes;
        compare(&run)
    };
    let own = report(json!([line("\"Page Font\", sans-serif")]));
    assert!(own["rows"][0]["machineFonts"].is_null());
    assert!(!printed(&own).contains("does not bring"));
    let named = report(json!([
        line("\"Page Font\""),
        line("system-ui, \"Page Font\"")
    ]));
    assert_eq!(
        named["rows"][0]["machineFonts"],
        json!(["system-ui, \"Page Font\""])
    );
    assert_eq!(named["summary"]["comparedWithMachineFonts"], 1);
    assert_eq!(named["rows"][0]["deltas"], own["rows"][0]["deltas"]);
    assert!(printed(&named).contains("machineFonts="));
    Ok(())
}

#[test]
fn color_scheme_prefers_override_then_record_then_capture_default() {
    let chrome = json!({
        "capture": {"emulatedMediaFeatures": [{"name": "prefers-color-scheme",
        "value": "dark"}]}
    });
    assert_eq!(scheme(&chrome, Some("light"))["source"], "command-line");
    assert_eq!(scheme(&chrome, None)["scheme"], "dark");
    assert_eq!(
        scheme(&Value::Null, None)["source"],
        "reference-capture-default"
    );
}
