//! Check both inventory reports against installed rules and actual Node I/O.
use super::*;
#[test]
fn motion_names_cover_aliases_context_and_unknowns() {
    let cases = [
        (
            "Compose",
            "androidx.compose.animation.EnterExitTransitionKt.fadeIn",
        ),
        (
            "Compose",
            "androidx.compose.animation.EnterExitTransitionKt.scaleIn-L8ZKh-E$default",
        ),
        (
            "Compose",
            "androidx.compose.animation.core.EasingFunctionsKt.EaseInBounce",
        ),
        ("Compose", "androidx.compose.animation.unveilIn"),
        ("iOS", "UIKit.UIGravityBehavior.init(items:)"),
        ("iOS", "UIKit.UISnapBehavior.damping"),
        ("Android", "R.attr.windowEnterAnimation"),
        ("Android", "R.attr.windowEnterTransition"),
        ("Android", "R.attr.windowSharedElementEnterTransition"),
        ("Android", "R.attr.reparentWithOverlay"),
        ("Android", "R.attr.fadeDuration"),
        ("Flutter", "material.Nothing.known"),
    ];
    let rows = run(cases
        .iter()
        .map(|(p, k)| json!(["verdictOf", [p, k]]))
        .collect());
    for i in [0, 3, 4, 5, 6, 7, 8, 9] {
        assert_eq!(rows[i]["verdict"], "converted", "{:?}", cases[i])
    }
    assert_eq!(
        rows[1],
        json!({"verdict":"same-as","where":"androidx.compose.animation.EnterExitTransitionKt.scaleIn","note":"the same function under its compiled name"})
    );
    assert_eq!(
        rows[2],
        json!({"verdict":"converted","where":"`easing`","note":""})
    );
    assert_eq!(rows[10]["verdict"], "needs-context");
    assert_eq!(rows[11], json!({"$undefined":true}));
    let rules: V = serde_json::from_str(include_str!(
        "../../../../../rules/input/motion-inputs.v1.json"
    ))
    .expect("motion inventory");
    for table in rules["platforms"].as_object().expect("groups").values() {
        for rule in table.as_array().expect("rows") {
            let field = match rule["verdict"].as_str() {
                Some("converted" | "same-as") => "where",
                Some("needs-context" | "open" | "not-visual") => "note",
                _ => panic!("unrecognized inventory verdict {rule}"),
            };
            assert!(
                rule[field].as_str().is_some_and(|s| !s.is_empty()),
                "{rule}"
            )
        }
    }
}
#[test]
fn only_demonstrated_inputs_can_leave_the_control_queue() {
    let cases = json!([
        ["Flutter", "material.Icons.add", "needs-control"],
        ["Flutter", "material.Icons.add"],
        ["Compose", "SampleKt.view-1234567$default"],
        ["Flutter", "NoSuchControl.input", "needs-control"]
    ]);
    let rows = run(vec![
        json!(["unproven", [cases]]),
        json!([
            "proven",
            [cases, "Flutter\tmaterial.Icons.add", "slot icon"]
        ]),
    ]);
    assert_eq!(rows[0][0][2]["verdict"], "needs-control");
    assert_eq!(rows[0][1][2]["verdict"], "converted");
    assert_eq!(rows[0][2][2]["where"], "SampleKt.view");
    assert_eq!(rows[0][3][2]["verdict"], "needs-control");
    assert_eq!(
        rows[1][0][2],
        json!({"verdict":"converted","where":"slot icon","note":""})
    );
}

#[test]
fn motion_report_preserves_missing_rows_and_rejects_malformed_paths() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("dui-motion-verdicts-{}", std::process::id()));
    fs::create_dir(&dir).expect("isolated inventory");
    let src = dir.join("list.tsv");
    let out = dir.join("out.tsv");
    let report = |s: &str| {
        fs::write(&src, s).expect("inputs");
        Command::new("node")
            .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("adapters/native-map/motion-report.mts")
            .arg(&src)
            .arg(&out)
            .output()
            .expect("motion report")
    };
    let bad = report("Compose\n");
    let untouched = !out.exists();
    let open = report("Compose\tSample.view-1234567$default\nFlutter\tmaterial.Nothing.known\n");
    let lines = fs::read_to_string(&out).expect("verdicts");
    let success = report("Compose\tSample.view-1234567$default\n");
    assert!(success.status.success(), "{:?}", success.stderr);
    assert!(success.stderr.is_empty());
    let table = String::from_utf8_lossy(&success.stdout);
    assert!(
        table.contains("Compose") && table.contains("same-as"),
        "{table}"
    );
    fs::remove_file(&out).expect("replace output with a directory");
    fs::create_dir(&out).expect("unwritable report path");
    let failed_write = report("Compose\tSample.view-1234567$default\n");
    assert_eq!(failed_write.status.code(), Some(1));
    assert!(failed_write.stdout.is_empty());
    assert!(String::from_utf8_lossy(&failed_write.stderr).contains("EISDIR"));
    fs::remove_dir_all(dir).expect("remove report");
    assert!(untouched);
    assert_eq!(bad.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&bad.stderr)
            .contains("Cannot read properties of undefined (reading 'replace')")
    );
    assert_eq!(open.status.code(), Some(1));
    assert_eq!(open.stderr, b"no verdict: Flutter material.Nothing.known\n");
    assert_eq!(
        lines,
        "Compose\tSample.view-1234567$default\tsame-as\tSample.view\tthe same function under its compiled name\nFlutter\tmaterial.Nothing.known\tnone\t\t\n"
    );
}

#[test]
fn content_report_distinguishes_missing_verdicts_from_invalid_input() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("dui-content-verdicts-{}", std::process::id()));
    fs::create_dir(&dir).expect("isolated content inventory");
    let src = dir.join("list.tsv");
    let out = dir.join("out.tsv");
    let report = |source: &str| {
        fs::write(&src, source).expect("inputs");
        Command::new("node")
            .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("adapters/native-map/verdict-host.mts")
            .arg(&src)
            .arg(&out)
            .output()
            .expect("content report")
    };
    fs::write(&out, "previous").expect("existing report");
    let bad = report("Android\n");
    assert_eq!(bad.status.code(), Some(1));
    assert!(bad.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&bad.stderr)
            .contains("Cannot read properties of undefined (reading 'startsWith')")
    );
    assert_eq!(fs::read(&out).expect("unchanged"), b"previous");

    let open = report("Flutter\tmaterial.Icons.add\nFlutter\tExampleKt.view\n");
    assert_eq!(open.status.code(), Some(1));
    assert_eq!(open.stderr, b"no verdict: Flutter ExampleKt.view\n");
    assert_eq!(open.stdout, b"{\"converted\":1,\"none\":1}\n");
    assert_eq!(
        fs::read_to_string(&out).expect("open content"),
        "Flutter\tmaterial.Icons.add\tconverted\t`symbol` material-icons\t\nFlutter\tExampleKt.view\t\t\t\n"
    );
    let known = report("Compose\tExampleKt.view-1234567$default\n");
    assert!(known.status.success(), "{:?}", known.stderr);
    assert!(known.stderr.is_empty());
    assert_eq!(known.stdout, b"{\"same-as\":1}\n");
    assert_eq!(
        fs::read_to_string(&out).expect("alias"),
        "Compose\tExampleKt.view-1234567$default\tsame-as\tExampleKt.view\tthe same function under its compiled name\n"
    );
    fs::remove_dir_all(dir).expect("remove report");
}
