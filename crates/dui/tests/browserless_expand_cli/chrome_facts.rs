//! Geometry compared with recorded Chrome facts.

use crate::document_fixture::write_document_app_fixture;
use crate::expanded::report_json;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn assert_json_matches_zoom_reference(actual: &Value, expected: &Value, path: &str) {
    match (actual, expected) {
        (Value::Number(actual), Value::Number(expected)) => {
            let actual = actual.as_f64().expect("actual finite number");
            let expected = expected.as_f64().expect("expected finite number");
            assert!(
                (actual - expected).abs() <= 0.001,
                "{path}: expected {expected}, got {actual}"
            );
        }
        (Value::Array(actual), Value::Array(expected)) => {
            assert_eq!(actual.len(), expected.len(), "{path}: array length");
            for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
                assert_json_matches_zoom_reference(actual, expected, &format!("{path}[{index}]"));
            }
        }
        (Value::Object(actual), Value::Object(expected)) => {
            assert_eq!(
                actual.keys().collect::<Vec<_>>(),
                expected.keys().collect::<Vec<_>>(),
                "{path}: object keys"
            );
            for (key, expected) in expected {
                assert_json_matches_zoom_reference(
                    actual.get(key).expect("object key"),
                    expected,
                    &format!("{path}.{key}"),
                );
            }
        }
        _ => assert_eq!(actual, expected, "{path}"),
    }
}

#[test]
fn zoom_fact_fixture_matches_committed_chrome_reference() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = include_str!("../fixtures/chrome-facts/1575.html");
    let font =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chrome-facts/1537-lh-hhea.ttf");
    fs::create_dir_all(root.join("doc-app/dist")).expect("zoom fixture dist");
    for target in [
        root.join("doc-app/1537-lh-hhea.ttf"),
        root.join("doc-app/dist/1537-lh-hhea.ttf"),
    ] {
        fs::copy(&font, target).expect("copy zoom fixture font");
    }
    write_document_app_fixture(root, html, html, "", &[]);
    let source_model: Value = serde_json::from_slice(
        &fs::read(root.join("doc-model/source-model.json")).expect("zoom fixture source model"),
    )
    .expect("zoom fixture source model json");
    let font_asset = source_model["documentStyle"]["fontFaces"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|face| face["family"] == "DuiZoomLineHeight")
        .and_then(|face| face["sources"].as_array())
        .into_iter()
        .flatten()
        .find_map(|source| source["asset"].as_str())
        .expect("zoom fixture font asset");
    fs::copy(&font, root.join("doc-model").join(font_asset))
        .expect("copy zoom fixture archive font");
    let out = root.join("expanded.json");
    let report_path = root.join("report.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(root.join("doc-model/source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--width")
        .arg("800")
        .arg("--height")
        .arg("600")
        .arg("--out")
        .arg(&out)
        .arg("--execute")
        .arg("--execute-root")
        .arg(root.join("doc-app/dist"))
        .arg("--execution-report")
        .arg(&report_path)
        .output()
        .expect("dui expand runs");
    let response: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        serde_json::json!({
            "status":"not-json",
            "stderr":String::from_utf8_lossy(&output.stderr)
        })
    });
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    assert!(
        !reads.is_empty() && reads.iter().all(|read| read["status"] == "known"),
        "{reads:?}"
    );
    let document = report["html"].as_str().expect("executed html");
    let encoded = document
        .split("data-answer=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("answer attribute");
    let answer_text = encoded.replace("&quot;", "\"");
    let actual: Value = serde_json::from_str(&answer_text)
        .unwrap_or_else(|error| panic!("answer json {error}: {answer_text}"));
    let expected: Value =
        serde_json::from_str(include_str!("../fixtures/chrome-facts/1575.chrome.json"))
            .expect("chrome reference json");
    assert_json_matches_zoom_reference(&actual, &expected, "$");
}

/// Executes the generated math-function fixture (`tests/fixtures/chrome-facts/1565.html`) at its
/// reference viewport and compares every probe's geometry with the committed Chrome-measured
/// values in `1565.chrome.json`. Invalid type mixes must stay unresolved rather than collapse
/// to a guessed number.
#[test]
fn math_function_geometry_matches_chrome_facts() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chrome-facts/1565.html");
    let html = fs::read_to_string(&fixture).expect("fixture html");
    let chrome: Value = serde_json::from_str(
        &fs::read_to_string(fixture.with_file_name("1565.chrome.json")).expect("chrome facts"),
    )
    .expect("chrome facts json");

    let directory = tempfile::tempdir().expect("fixture dir");
    let root = directory.path();
    write_document_app_fixture(root, &html, &html, "", &[]);
    let out = root.join("expanded.json");
    let report_path = root.join("report.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(root.join("doc-model/source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--width")
        .arg("800")
        .arg("--height")
        .arg("600")
        .arg("--out")
        .arg(&out)
        .arg("--execute")
        .arg("--execute-root")
        .arg(root.join("doc-app/dist"))
        .arg("--execution-report")
        .arg(&report_path);
    let output = command.output().expect("dui expand runs");
    let response: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        serde_json::json!({
            "status":"not-json",
            "stderr":String::from_utf8_lossy(&output.stderr)
        })
    });
    assert_eq!(
        response["execution"]["status"],
        "executed",
        "{} {response}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = report_json(&report_path);
    let document = report["html"].as_str().expect("html");
    let attribute = document
        .split("data-answer=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("answer attribute")
        .replace("&quot;", "\"");
    let answers: Value = serde_json::from_str(&attribute).expect("answer json");

    // CSS Values 4 math-function probes: percentage/viewport mixes on width and margin,
    // nested min/max/clamp and nested calc flattening must match the committed Chrome
    // reference geometry. See the fixture for the hand-computed expectations.
    for probe in [
        "a-width",
        "b-margin",
        "c-nested",
        "f-clamp",
        "h-nested-calc",
        "g-fontmix",
        "d-absolute",
    ] {
        let expected = &chrome[probe]["rect"];
        let actual = &answers[probe]["rect"];
        for axis in ["x", "y", "width", "height"] {
            let expected = expected[axis].as_f64().expect("chrome number");
            let actual = actual[axis]
                .as_f64()
                .unwrap_or_else(|| panic!("{probe}.{axis} unresolved in {answers}"));
            assert!(
                (actual - expected).abs() <= 0.01,
                "{probe}.{axis}: dui {actual}, chrome {expected}\n{answers}"
            );
        }
    }

    // CSS Values 4 §10.1: `calc(10px + 5)` adds a number to a length and `calc(1px * 1px)`
    // multiplies two lengths, so both are invalid at computed-value time. Chrome drops the
    // declarations; dui keeps them unresolved and the bridge reports non-finite reads.
    for probe in ["e-invalid-add", "e-invalid-mul"] {
        assert_eq!(
            answers[probe]["rect"], "unknown",
            "{probe} must stay unresolved in {answers}"
        );
    }
    assert!(
        report["measurementReads"]["nonFiniteAnswers"]["count"]
            .as_u64()
            .is_some_and(|count| count >= 2),
        "{report}"
    );
}
