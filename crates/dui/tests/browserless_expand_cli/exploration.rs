//! Run a compiled client through map and expand. Nothing in the worker knows this application.
mod archived;
mod cached;
mod choices;
mod document_font;
mod graph;
mod history;
mod keyboard;
mod live;
mod pointer;
mod schedule;
mod targets;
mod variants;

use crate::expanded::{expanded_text_by_id, report_json};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};

struct App {
    root: tempfile::TempDir,
    model: PathBuf,
    inputs: Value,
}

impl App {
    fn build() -> Self {
        Self::entry("index.html", "client.ts")
    }

    fn entry(html: &str, client: &str) -> Self {
        Self::styled(html, client, "catalog.built.css")
    }

    fn styled(html: &str, client: &str, sheet: &str) -> Self {
        let root = tempfile::tempdir().expect("fixture");
        let project = root.path().join("dist");
        let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fixture = workspace.join("fixtures/state-replay");
        fs::create_dir(&project).expect("build directory");
        fs::copy(fixture.join(html), project.join("index.html")).expect("entry");
        fs::copy(fixture.join(sheet), project.join(sheet)).expect("built styles");
        let compile = Command::new("node")
            .arg(workspace.join("node_modules/typescript/bin/tsc"))
            .args([
                "--ignoreConfig",
                "--target",
                "es2022",
                "--module",
                "esnext",
                "--skipLibCheck",
                "--outDir",
            ])
            .arg(&project)
            .arg(fixture.join(client))
            .output()
            .expect("compile");
        assert!(compile.status.success(), "{compile:?}");
        let mapped = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", root.path())
            .env(
                "DUI_REMOTE_CACHE",
                root.path().join(".dui/cache/remote-resources/v1"),
            )
            .args(["--offline", "map"])
            .arg(&project)
            .output()
            .expect("map");
        let summary: Value = serde_json::from_slice(&mapped.stdout).expect("map summary");
        assert!(mapped.status.success(), "{summary}");
        let model =
            PathBuf::from(summary["output"].as_str().expect("archive")).join("source-model.json");
        Self {
            root,
            model,
            inputs: report_json(&fixture.join("inputs.json")),
        }
    }

    fn expand(&self, inputs: &Value, size: (u32, u32)) -> (Value, PathBuf) {
        let given = self.root.path().join("inputs.json");
        let out = self.root.path().join("model.json");
        fs::write(&given, inputs.to_string()).expect("inputs");
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", self.root.path())
            .env(
                "DUI_REMOTE_CACHE",
                self.root.path().join(".dui/cache/remote-resources/v1"),
            )
            .args(["--offline", "expand"])
            .arg(&self.model)
            .args([
                "--component",
                "index.html#document",
                "--execute",
                "--inputs",
            ])
            .arg(given)
            .arg("--width")
            .arg(size.0.to_string())
            .arg("--height")
            .arg(size.1.to_string())
            .arg("--out")
            .arg(&out)
            .output()
            .expect("expand");
        let summary: Value = serde_json::from_slice(&output.stdout).expect("summary");
        (summary, out)
    }

    fn show(&self, inputs: &Value, size: (u32, u32)) -> (String, Value) {
        let (summary, out) = self.expand(inputs, size);
        assert_eq!(summary["execution"]["status"], "executed", "{summary}");
        assert_eq!(summary["execution"]["evidence"]["secondRun"]["same"], true);
        let text = fs::read_to_string(out).expect("expanded");
        let result = expanded_text_by_id(&text, "index.html#document", "result").expect("result");
        let model = SourceModel::from_json(&text).expect("valid model");
        let round_trip = model.to_json().expect("serialize");
        assert_eq!(
            model.executed_document,
            SourceModel::from_json(&round_trip)
                .expect("read back")
                .executed_document
        );
        let json: Value = serde_json::from_str(&text).expect("model");
        (result, json["executedDocument"]["replay"].clone())
    }
}

impl App {
    fn explore(&self, inputs: &Value, runs: usize, depth: usize) -> Value {
        self.explore_at(inputs, runs, depth, (390, 844))
    }
    fn explore_at(&self, inputs: &Value, runs: usize, depth: usize, size: (u32, u32)) -> Value {
        let given = self.root.path().join("inputs.json");
        let graph = self.root.path().join("observed.json");
        fs::write(&given, inputs.to_string()).expect("inputs");
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", self.root.path())
            .env(
                "DUI_REMOTE_CACHE",
                self.root.path().join(".dui/cache/remote-resources/v1"),
            )
            .args(["--offline", "expand"])
            .arg(&self.model)
            .args([
                "--component",
                "index.html#document",
                "--execute",
                "--width",
                &size.0.to_string(),
                "--height",
                &size.1.to_string(),
                "--explore",
                "--explore-runs",
            ])
            .arg(runs.to_string())
            .arg("--explore-depth")
            .arg(depth.to_string())
            .arg("--inputs")
            .arg(given)
            .arg("--out")
            .arg(&graph)
            .output()
            .expect("explore");
        let summary: Value = serde_json::from_slice(&output.stdout).expect("summary");
        assert!(output.status.success(), "{summary}");
        let measured = &summary["exploration"];
        assert_eq!(measured["failed"], 0, "{summary}");
        assert!(measured["attempts"].as_u64().expect("attempts") <= runs as u64);
        report_json(&graph)
    }

    fn replay(&self, id: &str, width: &str, flags: &[&str]) -> Value {
        self.restore_at(id, width, "844", flags)
    }

    fn restore_at(&self, id: &str, width: &str, height: &str, flags: &[&str]) -> Value {
        self.restore_to(id, width, height, flags, "screen.json")
    }

    fn restore_to(
        &self,
        id: &str,
        width: &str,
        height: &str,
        flags: &[&str],
        output: &str,
    ) -> Value {
        let root = self.root.path();
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", root)
            .env(
                "DUI_REMOTE_CACHE",
                root.join(".dui/cache/remote-resources/v1"),
            )
            .args(["--offline", "expand"])
            .arg(&self.model)
            .args([
                "--component",
                "index.html#document",
                "--execute",
                "--width",
                width,
                "--height",
                height,
                "--inputs",
            ])
            .arg(root.join("inputs.json"))
            .arg("--replay")
            .arg(root.join("observed.json"))
            .args(["--replay-id", id, "--out"])
            .arg(root.join(output))
            .args(flags)
            .output()
            .expect("replay");
        let result = serde_json::from_slice::<Value>(&output.stdout).expect("summary");
        assert_eq!(
            output.status.success(),
            result["status"] == "ok",
            "{result}"
        );
        result
    }
}

#[test]
fn discover_actions_without_a_plan_and_keep_an_unchanged_click() {
    let app = App::build();
    let mut inputs = app.inputs.clone();
    inputs["states"]["default"]["execution"]
        .as_object_mut()
        .expect("state")
        .remove("replay");
    let graph = app.explore(&inputs, 7, 4);
    assert_eq!(graph["schemaVersion"], 1);
    assert_eq!(
        graph["configurations"][0]["availableActions"],
        json!(["focus query"])
    );
    assert!(graph["replays"][0]["trace"]["replay"].is_null());
    assert!(
        graph["transitions"]
            .as_array()
            .expect("edges")
            .iter()
            .any(|edge| edge["sampleOrigin"] == "generated" && edge["sampleRef"] == "synthetic")
    );
    let initial = &graph["configurations"][0]["regions"];
    assert_eq!(
        initial[0]["activePath"],
        json!(["text", "enabled", "editable"])
    );
    assert_eq!(initial[1]["activePath"], json!(["button", "disabled"]));
    assert_eq!(initial[1]["origin"], "pages/0/controls/1");
    assert_eq!(initial[3]["region"], "focus");
    assert!(initial[3]["activePath"].is_null());
    assert_eq!(
        graph["configurations"][2]["regions"][3]["activePath"],
        json!(["query"])
    );
    let path = &graph["replays"][6];
    assert_eq!(path["forkedAt"], json!({"replay":"r3","visit":3}));
    assert_eq!(path["trace"]["pages"][4]["requests"][0]["httpStatus"], 503);
    let edges: Vec<_> = graph["transitions"]
        .as_array()
        .expect("edges")
        .iter()
        .filter(|e| e["from"]["replay"] == "r6")
        .collect();
    assert_eq!(edges.len(), 4);
    assert_eq!(edges[2]["action"], "click submit");
    assert_eq!(edges[2]["markupChanged"], false);
    assert_ne!(edges[2]["from"], edges[2]["to"]);
    assert_eq!(edges[3]["action"], "click submit");
    assert_eq!(edges[3]["markupChanged"], true);
    let unvisited = graph["unvisited"].as_array().expect("unvisited");
    for reason in ["disabled", "depth-limit", "run-limit"] {
        assert!(unvisited.iter().any(|item| item["reason"] == reason));
    }
    let result = app.replay("r6", "390", &[]);
    assert_eq!(result["replay"]["matched"], true, "{result}");
    let restored = app.root.path().join("screen.json");
    assert_eq!(
        report_json(&restored)["executedDocument"]["replay"],
        path["trace"]["replay"]
    );
    assert_eq!(
        expanded_text_by_id(
            &fs::read_to_string(restored).expect("screen"),
            "index.html#document",
            "result"
        )
        .as_deref(),
        Some("Failed")
    );
}

#[test]
fn a_missing_target_stops_the_plan_without_an_invented_visit() {
    let app = App::build();
    let mut inputs = app.inputs.clone();
    inputs["states"]["default"]["execution"]["replay"]["steps"] = json!([
        {"kind":"click","targetId":"absent"},
        {"kind":"focus","targetId":"query"}
    ]);
    let graph = app.explore(&inputs, 4, 4);
    assert_eq!(
        graph["configurations"].as_array().expect("initial").len(),
        1
    );
    assert_eq!(graph["transitions"], json!([]));
    assert_eq!(graph["gaps"][0]["reason"], "missing");
    assert_eq!(graph["gaps"][1]["reason"], "unvisited");
    assert_eq!(graph["gaps"][0]["at"], graph["gaps"][1]["at"]);
    assert_eq!(graph["replays"].as_array().expect("stopped").len(), 1);
}

#[test]
fn extend_a_selected_prefix_and_compare_a_save_with_a_clean_execution() {
    let app = App::build();
    let mut inputs = app.inputs.clone();
    let execution = &mut inputs["states"]["default"]["execution"];
    execution["replay"]["steps"]
        .as_array_mut()
        .expect("plan")
        .pop();
    execution["replay"]["steps"][1]["value"] = json!("this-is-a-synthetic-secret");
    execution["sessionStorage"]["unread"] = json!("never-in-the-graph");
    let first = app.explore(&inputs, 3, 1);
    let encoded = first.to_string();
    for omitted in [
        "this-is-a-synthetic-secret",
        "never-in-the-graph",
        "sample outage",
        "/items",
        "/retry",
    ] {
        assert!(!encoded.contains(omitted), "{omitted}");
    }
    let retry = &first["replays"][2]["trace"];
    assert_eq!(retry["replay"]["steps"][4]["targetId"], "retry");
    assert_eq!(retry["pages"][5]["requests"][0]["httpStatus"], 200);
    assert_eq!(app.explore(&inputs, 3, 1), first);
    let script = app.root.path().join("dist/client.js");
    let changed = fs::read_to_string(&script)
        .expect("client")
        .replace("Failed", "Interrupted");
    fs::write(&script, changed).expect("save");
    let saved = app.explore(&inputs, 1, 1);
    assert_ne!(first["revision"], saved["revision"]);
    assert_ne!(first["replays"][0]["trace"], saved["replays"][0]["trace"]);
    let (result, clean) = app.show(&inputs, (390, 844));
    assert_eq!(result, "Interrupted");
    assert_eq!(saved["replays"][0]["trace"]["replay"], clean);
}

#[test]
fn replay_cases_match_the_matrix_at_both_sizes() {
    let app = App::build();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog = report_json(&root.join("fixtures/state-replay/cases.json"));
    let matrix = report_json(&root.join("rules/support-matrix.v1.json"));
    let rows = matrix["replayCases"]["rows"]
        .as_array()
        .expect("generated rows");
    let mut checked = std::collections::BTreeSet::new();
    let mut histories = std::collections::BTreeMap::new();
    for case in catalog["cases"].as_array().expect("cases") {
        let inputs = (case["fixture"].is_null() && case["server"] != true).then(|| {
            let mut inputs = app.inputs.clone();
            let execution = &mut inputs["states"]["default"]["execution"];
            if case["session"] == "guest" {
                execution["sessionStorage"] = json!({});
            }
            if !case["requests"].is_null() {
                execution["requests"] = case["requests"].clone();
            }
            if let Some(items) = case["items"].as_array() {
                execution["resources"]["/items"] = json!({"body":items,"provenance":"sample list"});
            }
            let steps: Vec<_> = case["steps"]
                .as_array()
                .expect("steps")
                .iter()
                .map(|n| {
                    execution["replay"]["steps"][n.as_u64().expect("action index") as usize].clone()
                })
                .collect();
            execution["replay"]["steps"] = Value::Array(steps);
            inputs
        });
        for (width, height) in [(390, 844), (1440, 920)] {
            let id = format!(
                "web.catalog.{}.{width}x{height}",
                case["id"].as_str().expect("name")
            );
            let row = rows
                .iter()
                .find(|r| r["caseId"] == id)
                .expect("case registered");
            assert!(checked.insert(id.clone()));
            if case["fixture"].is_string() {
                assert_eq!(case["result"], row["expectedText"]);
                assert_eq!(
                    row["test"],
                    format!(
                        "crates/dui/tests/browserless_expand_cli/exploration/{}.rs",
                        if let Some(selection) = case.get("selection") {
                            assert_eq!(
                                row["actions"].as_array().expect("prefix").len(),
                                selection["visit"].as_u64().expect("visit") as usize
                            );
                            case["id"].as_str().expect("selected case")
                        } else {
                            case["fixture"].as_str().expect("fixture")
                        }
                    )
                );
                continue;
            }
            if case["server"] == true {
                // The loopback test executes these rows using the served client.
                assert_eq!(row["server"], true);
                assert_eq!(case["result"], row["expectedText"]);
                assert!(matches!(case["id"].as_str(), Some("live" | "refresh")));
                continue;
            }
            let inputs = inputs.as_ref().expect("catalog case");
            let (result, trace) = app.show(inputs, (width, height));
            assert_eq!(row["expectedText"], result, "{id}");
            assert_eq!(case["result"], result, "{id}");
            let graph = app.explore_at(inputs, 1, 1, (width, height));
            let path = &graph["replays"][0]["trace"];
            assert_eq!(path["replay"], trace, "{id}");
            let steps = trace["steps"].as_array().expect("trace");
            let pages = path["pages"].as_array().expect("pages");
            if matches!(case["id"].as_str(), Some("guest" | "outage")) {
                histories.insert(
                    (width, case["id"].as_str().expect("case")),
                    (pages.clone(), steps.clone()),
                );
            }
            let last = steps.last().expect("last action");
            if let Some(reason) = case["gap"].as_str() {
                assert_eq!(steps[0]["outcome"], reason, "{id}");
                assert_eq!(graph["gaps"][0]["reason"], reason, "{id}");
                assert_eq!(last["outcome"], "changed", "{id}");
                assert_eq!(pages.len(), 2);
                assert_eq!(graph["transitions"][0]["from"]["visit"], 0);
                assert_eq!(graph["transitions"][0]["step"], "replay/steps/1");
                continue;
            }
            assert!(last["effects"].is_object(), "{id}");
            let facts = pages.last().expect("end");
            if let Some(target) = case["focused"].as_str() {
                assert!(
                    facts["controls"]
                        .as_array()
                        .expect("controls")
                        .iter()
                        .any(|c| c["targetId"] == target && c["focused"] == true),
                    "{id}"
                );
            }
            if let Some(edit) = case["valueChanged"].as_bool() {
                assert_eq!(last["effects"]["control"], edit, "{id}");
            }
            if let Some(changed) = case["markupChanged"].as_bool() {
                let before = &pages[pages.len() - 2];
                assert_eq!(
                    facts["markupSha256"] != before["markupSha256"],
                    changed,
                    "{id}"
                );
            }
            let request = &facts["requests"][0];
            assert_eq!(request["outcome"], case["outcome"], "{id}");
            assert_eq!(request["httpStatus"], case["httpStatus"], "{id}");
        }
    }
    assert_eq!(checked.len(), rows.len());
    for width in [390, 1440] {
        let (guest, guest_actions) = &histories[&(width, "guest")];
        let (sample, sample_actions) = &histories[&(width, "outage")];
        assert_eq!(guest[..4], sample[..4]);
        assert_eq!(guest_actions[..3], sample_actions[..3]);
        assert_eq!(guest_actions[2]["outcome"], "unchanged");
        assert_eq!(guest_actions[3]["targetId"], "submit");
        assert_eq!(sample_actions[3]["targetId"], "submit");
        assert_ne!(guest[4]["markupSha256"], sample[4]["markupSha256"]);
        assert_ne!(guest[4]["controls"], sample[4]["controls"]);
    }
}

#[test]
fn reopen_a_branch_only_when_the_recorded_inputs_and_artifacts_still_match() {
    let app = App::build();
    let mut inputs = app.inputs.clone();
    inputs["states"]["default"]["execution"]["replay"]["steps"]
        .as_array_mut()
        .expect("steps")
        .pop();
    let graph = app.explore(&inputs, 3, 1);
    let root = app.root.path();
    let plan = root.join("inputs.json");
    let out = root.join("screen.json");
    let replay = |id: &str, width: &str| app.replay(id, width, &[]);
    let result = replay("r2", "390");
    assert_eq!(result["replay"]["matched"], true, "{result}");
    assert_eq!(result["replay"]["steps"], 5);
    let old = fs::read_to_string(&out).expect("recovered page");
    assert_eq!(
        expanded_text_by_id(&old, "index.html#document", "result").as_deref(),
        Some("Recovered")
    );
    assert_eq!(
        report_json(&out)["executedDocument"]["replay"],
        graph["replays"][2]["trace"]["replay"]
    );
    assert_eq!(replay("missing", "390")["status"], "error");
    assert_eq!(replay("r2", "1440")["status"], "error");
    let other_route = app.replay("r2", "390", &["--execute-route", "/other"]);
    assert_eq!(other_route["status"], "error", "{other_route}");
    let graph_file = root.join("observed.json");
    for field in ["verification", "explicitSteps", "id", "trace"] {
        let mut tampered = graph.clone();
        let record = &mut tampered["replays"][2];
        match field {
            "verification" => record[field] = json!("unverified"),
            "explicitSteps" => record[field] = json!(3),
            "id" => record[field] = json!("r0"),
            "trace" => record[field]["pages"][0]["markupSha256"] = json!("0".repeat(64)),
            _ => unreachable!(),
        }
        fs::write(&graph_file, tampered.to_string()).expect("changed graph");
        assert_eq!(replay("r2", "390")["status"], "error", "{field}");
    }
    fs::write(&graph_file, graph.to_string()).expect("reset graph");
    let mut changed = inputs.clone();
    changed["states"]["default"]["execution"]["replay"]["steps"][1]["value"] =
        json!("a-different-value");
    fs::write(&plan, changed.to_string()).expect("change input");
    let mismatch = replay("r2", "390");
    assert_eq!(mismatch["status"], "error", "{mismatch}");
    assert!(!mismatch.to_string().contains("a-different-value"));
    fs::write(&plan, inputs.to_string()).expect("reset input");
    let client = root.join("dist/client.js");
    let mut original = fs::read_to_string(&client).expect("script");
    // A byte-only change must invalidate the result even when the screen looks identical.
    original.push('\n');
    fs::write(client, original).expect("save");
    assert_eq!(replay("r2", "390")["status"], "error");
    assert_eq!(fs::read_to_string(out).expect("previous model"), old);
}
