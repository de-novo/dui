//! Compare the shipped converter and playback host with the original toolkit recordings.
use crate::android_proofs::{batch, call, check, list, near, num, read, with, word};
use serde_json::{Value as V, json};

const CONVERT: &str = "scripts/platforms/convert-motion.mts#convertMotion";
const SHOWN: &str = "scripts/platforms/play-motion.mts#shownAt";
const STARTED: &str = "scripts/platforms/started-values.mts#valueAt";

fn source(syntax: &str) -> V {
    json!({"syntax":syntax,"text":"sample","location":{"file":"a","line":1,"column":1,"start":0,"end":6}})
}
fn flutter(fact: V) -> V {
    let fact = with(
        json!({"from":source("modifier"),"platform":"Flutter"}),
        fact,
    );
    call(CONVERT, json!([[fact],{"target":"card"}]))
}
fn rows(name: &str) -> Vec<V> {
    let file = read(&format!("fixtures/native-motion/{name}.json"));
    let rows = file["rows"].as_array().expect("recorded rows");
    assert!(!rows.is_empty(), "{name}");
    rows.clone()
}
fn fact(name: &str) -> V {
    rows("flutter-physics")
        .into_iter()
        .find(|r| r["name"] == name)
        .expect("named physics")["facts"][0]
        .take()
}
fn close(actual: &V, expected: &V, tolerance: f64, note: &str) {
    assert!(
        (num(actual) - num(expected)).abs() < tolerance,
        "{note}: {actual} vs {expected}"
    );
}

#[test]
fn flutter_scrolls_follow_the_recorded_physics_and_remain_at_rest() {
    for row in rows("flutter-physics") {
        let name = word(&row["name"]);
        let result = flutter(row["facts"][0].clone());
        assert_eq!(result["unresolved"], json!([]), "{name}");
        assert_eq!(result["animations"], row["animations"], "{name}");
        let samples = list(&row["at"]);
        let last = samples.last().expect("recorded position");
        let mut times: Vec<_> = samples.iter().map(|s| s[0].clone()).collect();
        times.push(json!(60000));
        let calls = times
            .iter()
            .map(|time| json!([STARTED, [result["animations"][0], time]]))
            .collect();
        let expected = samples.iter().chain(std::iter::once(last));
        for ((actual, sample), time) in batch(calls).iter().zip(expected).zip(times) {
            close(
                actual,
                &sample[1]["top"],
                num(&row["tolerance"]),
                &format!("{name} at {time} ms"),
            );
        }
    }
}

#[test]
fn flings_report_the_missing_input_without_writing_an_animation() {
    for (key, reason) in [
        ("velocity", "speed at the start"),
        ("values", "`values`"),
        ("extents", "scroll extents"),
        ("pixelRatio", "pixels of the screen"),
        ("refreshRate", "frames of the screen"),
    ] {
        let mut f = fact("ClampingScrollPhysics");
        f.as_object_mut()
            .expect("fact")
            .remove(key)
            .expect("required input");
        let result = flutter(f);
        assert_eq!(result["animations"], json!([]), "{key}");
        assert!(
            word(&result["unresolved"][0]["reason"]).contains(reason),
            "{key}: {result}"
        );
    }
}

#[test]
fn scroll_view_uses_platform_physics_unless_overridden() {
    let base = with(
        fact("ClampingScrollPhysics"),
        json!({"call":"widgets.ScrollView.physics"}),
    );
    let unknown = flutter(base.clone());
    assert!(word(&unknown["unresolved"][0]["reason"]).contains("platform the application runs on"));
    let compare = |input: V, name: &str| {
        let result = flutter(with(base.clone(), input));
        assert_eq!(result["unresolved"], json!([]), "{name}");
        let expected = flutter(fact(name));
        assert!(result["animations"][0].is_object());
        assert_eq!(result["animations"][0], expected["animations"][0], "{name}");
    };
    compare(json!({"targetPlatform":"android"}), "ClampingScrollPhysics");
    compare(json!({"targetPlatform":"iOS"}), "BouncingScrollPhysics");
    compare(
        json!({"call":"widgets.PageView.physics","arguments":{"physics":{"type":"PageScrollPhysics"}},"values":{"from":430},"velocity":500}),
        "PageScrollPhysics",
    );
}

fn transitions(file: &str) {
    // Alpha has 256 steps. The corner tolerances come from each measured row.
    const STEP: f64 = 0.012;
    for row in rows(file) {
        let name = word(&row["name"]);
        let base = json!({"from":source("call"),"platform":"iOS","motion":"transition"});
        let facts: Vec<_> = list(&row["facts"])
            .iter()
            .map(|f| with(base.clone(), f.clone()))
            .collect();
        let result = call(CONVERT, json!([facts,{"target":"card"}]));
        assert_eq!(result["unresolved"], json!([]), "{name}");
        let phase: Vec<_> = list(&result["animations"])
            .iter()
            .filter(|a| a["trigger"]["phase"] == row["phase"])
            .collect();
        let samples = list(&row["at"]);
        assert!(!samples.is_empty(), "{name}");
        let calls = samples
            .iter()
            .map(|s| json!([SHOWN, [phase, s[0], facts[0]["size"]]]))
            .collect();
        for (shown, sample) in batch(calls).iter().zip(samples) {
            let note = format!("{name} at {} ms", sample[0]);
            let expected = &sample[1];
            close(&shown["opacity"], &expected["opacity"], STEP, &note);
            if expected["corners"].is_null() {
                continue;
            }
            close(&shown["shade"], &expected["shade"], STEP, &note);
            close(
                &shown["blur"],
                expected.get("blur").unwrap_or(&json!(0)),
                0.01,
                &note,
            );
            let corners = |v: &V| {
                list(&v["corners"])
                    .iter()
                    .flat_map(|p| list(p).iter().map(num))
                    .collect::<Vec<_>>()
            };
            let (actual, want) = (corners(shown), corners(expected));
            assert_eq!((actual.len(), want.len()), (8, 8), "{note}");
            for (a, b) in actual.into_iter().zip(want) {
                near(a, b, num(&row["tolerance"]), &note);
            }
        }
    }
}
#[test]
fn uikit_transitions() {
    transitions("uikit-transitions")
}
#[test]
fn uikit_screens() {
    transitions("uikit-screens")
}
#[test]
fn swiftui_contents() {
    transitions("swiftui-contents")
}
#[test]
fn swiftui_scrolls() {
    transitions("swiftui-scrolls")
}

#[test]
fn playback_boundaries_and_part_order() {
    let progress = "scripts/platforms/play-motion.mts#progressAt";
    let timing = json!({"durationMs":100,"delayMs":-25,"paused":true,"direction":"reverse"});
    check(
        &call(progress, json!([{"timing":timing},200])),
        &json!(0.75),
        "paused reverse",
    );
    let ops = json!([{"translate":{"x":{"value":50,"unit":"percent"},"y":{"value":4}}}]);
    let tracks = json!([
        {"property":"transform","part":"translate","keyframes":[{"offset":0},{"offset":1,"value":{"operations":ops}}]},
        {"property":"transform","part":"scale","keyframes":[{"offset":0},{"offset":1,"value":{"operations":[{"scale":{"x":3,"y":1}}]}}]}
    ]);
    let card = json!({"target":"card","timing":{"durationMs":100},"tracks":tracks});
    let size = json!({"width":20,"height":10});
    let shown = call(SHOWN, json!([[card], 50, size]));
    check(
        &shown["corners"],
        &json!([[-15, -3], [25, -3], [25, 7], [-15, 7]]),
        "scale before translation",
    );
    let expired = call(SHOWN, json!([[card], 101, size]));
    check(
        &expired["corners"],
        &json!([[-10, -5], [10, -5], [10, 5], [-10, 5]]),
        "expired",
    );
}

#[test]
fn repeated_color_and_duplicate_offsets_use_the_active_segment() {
    let frames = json!([
        {"offset":0,"value":{"kind":"color","value":"#ffffff00"}},
        {"offset":0.5,"value":{"kind":"color","value":"#ffffffff"}},
        {"offset":0.5,"value":{"kind":"color","value":"#ffffff00"}},
        {"offset":1,"value":{"kind":"color","value":"#ffffffff"}}
    ]);
    let animation =
        json!({"timing":{"durationMs":100,"iterations":3},"tracks":[{"keyframes":frames}]});
    let samples = batch(
        [125, 150, 175, 200]
            .map(|t| json!(["scripts/platforms/play-motion.mts#valueAt", [animation, t]]))
            .to_vec(),
    );
    for (value, alpha) in samples.iter().zip([0.5, 0., 0.5, 0.]) {
        assert_eq!(num(&value["alpha"]), alpha);
    }
}

#[test]
fn unsupported_transform_preserves_the_host_type_error() {
    // The proof process exits on an unhandled exception. Isolate this negative case
    // so it cannot terminate another test's shared converter.
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("node")
        .arg("adapters/native-map/widget-proofs.mts")
        .current_dir(crate::android_proofs::root())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("proof host");
    let request =
        json!([["scripts/platforms/play-motion.mts#pointAt",[[{"unknown":{}}],[1,2],{}]]]);
    writeln!(child.stdin.take().expect("input"), "{request}").expect("send unknown transform");
    let result = child.wait_with_output().expect("host error");
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(!result.status.success());
    assert!(
        error.contains("TypeError: MOVES[name] is not a function"),
        "{error}"
    );
}
