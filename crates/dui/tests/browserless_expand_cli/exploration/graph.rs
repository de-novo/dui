//! A visit is a verified prefix of an observed path. Loading it must not
//! publish a later screen or grant authority to source paths in the graph.
mod archive;

use super::{App, Value, expanded_text_by_id, fs, json, report_json};
use dui_core::state_machine::viewer::{GraphView, SourceProof, VisitResult};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/schedule.json"
    ))
    .expect("schedule fixture")
}
fn visit(app: &App, graph: &Value, path: &str, index: usize, size: (u32, u32)) -> Value {
    app.restore_at(
        path,
        &size.0.to_string(),
        &size.1.to_string(),
        &[
            "--replay-revision",
            graph["revision"].as_str().expect("revision"),
            "--replay-visit",
            &index.to_string(),
        ],
    )
}
fn matched(summary: &Value) -> VisitResult {
    assert_eq!(summary["status"], "ok", "{summary}");
    let proof: VisitResult =
        serde_json::from_value(summary["visitResult"].clone()).expect("typed selection result");
    assert!(matches!(proof, VisitResult::Matched { .. }), "{proof:?}");
    proof
}

#[test]
fn select_each_visit_and_verify_the_original_component_location() {
    let app = App::entry("schedule.html", "schedule.ts");
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/schedule-expected.json"
    ))
    .expect("reference");
    let target: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/graph-expected.json"
    ))
    .expect("visit reference");
    for size in [(390, 844), (1440, 920)] {
        let graph = app.explore_at(&fixture(), 1, 2, size);
        let view = GraphView::from_graph(&graph).expect("viewer projection");
        assert_eq!(view.transitions.len(), 2);
        assert!(view.transitions[0].guard.is_none());
        assert!(view.transitions[0].effects.is_none());
        assert!(!view.unvisited.is_empty());
        for at in [1, 0, 2] {
            let key = view.key(&view.configurations[at].id);
            let destination = view.visit(&key).expect("address");
            if at == 1 {
                assert_eq!(json!(destination.id), target["selection"]);
                for next in target["next"].as_array().expect("next actions") {
                    assert!(
                        destination
                            .available_actions
                            .iter()
                            .any(|action| *next == *action)
                    );
                }
            }
            assert!(
                destination
                    .available_actions
                    .contains(&format!("click {}", ["start", "inspect-right", "done"][at]))
            );
            let summary = visit(&app, &graph, "r0", at, size);
            let receipt = matched(&summary);
            assert_eq!(receipt.selection(), &key);
            assert_eq!(summary["replay"]["steps"], at);
            let VisitResult::Matched {
                source: SourceProof::Verified { location, sha256 },
                ..
            } = receipt
            else {
                panic!("missing source proof: {summary}")
            };
            assert_eq!(
                (location.file.as_str(), location.line, location.column),
                ("index.html", 2, 1)
            );
            assert_eq!(sha256.len(), 64);
            let raw = fs::read_to_string(app.root.path().join("screen.json")).expect("visit model");
            let model: Value = serde_json::from_str(&raw).expect("model");
            assert_eq!(model["schemaVersion"], 1);
            let label =
                expanded_text_by_id(&raw, "index.html#document", "result").unwrap_or_default();
            let words = match at {
                0 => "",
                1 => target["text"].as_str().expect("selection text"),
                _ => expected["text"].as_str().expect("final label"),
            };
            assert_eq!(label, words);
        }
    }
}

#[test]
fn stale_or_unsupported_selections_do_not_replace_the_open_screen() {
    let app = App::entry("schedule.html", "schedule.ts");
    let graph = app.explore(&fixture(), 1, 2);
    let root = app.root.path();
    let restore = |graph: &Value, path: &str, index| visit(&app, graph, path, index, (390, 844));
    matched(&restore(&graph, "r0", 1));
    let original = fs::read(root.join("screen.json")).expect("verified screen");
    let reject = |response: Value| {
        assert_eq!(response["status"], "error", "{response}");
        let result: VisitResult =
            serde_json::from_value(response["visitResult"].clone()).expect("typed failure");
        assert!(matches!(result, VisitResult::Failed { .. }));
        assert_eq!(
            fs::read(root.join("screen.json")).expect("previous screen"),
            original
        );
    };
    let mut stale = graph.clone();
    stale["revision"] = json!("a".repeat(64));
    reject(restore(&stale, "r0", 1));
    reject(restore(&graph, "r1", 1));
    reject(restore(&graph, "r0", 3));
    reject(restore(&graph, "r00", 1));
    for (path, value) in [
        ("/transitions/0/to/visit", json!(2)),
        ("/transitions/0/guard", json!("guessed")),
        (
            "/configurations/1/availableActions",
            json!(["click imaginary"]),
        ),
        ("/replays/0/verification", json!("failed")),
        ("/replays/0/trace/pages/1/timeMs", json!(20)),
    ] {
        let mut edited = graph.clone();
        *edited.pointer_mut(path).expect("existing field") = value;
        assert!(GraphView::from_graph(&edited).is_err(), "{path}");
        fs::write(root.join("observed.json"), edited.to_string()).expect("invalid graph");
        reject(restore(&graph, "r0", 1));
    }
    fs::write(root.join("observed.json"), graph.to_string()).expect("restore report");
    let script = root.join("dist/schedule.js");
    let current = fs::read_to_string(&script).expect("client");
    fs::write(script, current + "\n// changed build").expect("save");
    reject(restore(&graph, "r0", 0));
}

fn denied_variant() -> Value {
    let mut plan: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/variants.json"
    ))
    .expect("declared samples");
    let execution = &mut plan["states"]["default"]["execution"];
    execution["variants"] = json!([execution["variants"][3]]);
    plan
}

#[test]
fn both_generated_and_declared_steps_can_be_cut_at_a_visit() {
    let app = App::entry("variants.html", "variants.ts");
    let mut plan = denied_variant();
    plan["states"]["default"]["execution"]
        .as_object_mut()
        .expect("execution")
        .remove("replay");
    let graph = app.explore(&plan, 3, 1);
    let view = GraphView::from_graph(&graph).expect("generated steps");
    let id = graph["variants"][0]["replay"].as_str().expect("variant");
    let chosen = view
        .transitions
        .iter()
        .find(|edge| edge.from.replay == id)
        .expect("access denied");
    assert_eq!(chosen.action, "click load");
    assert_eq!(chosen.to.visit, 1);
    for (index, label) in [(0, "Catalog"), (1, "Denied")] {
        let response = visit(&app, &graph, id, index, (390, 844));
        assert_eq!(matched(&response).selection().visit, index);
        let screen = report_json(&app.root.path().join("screen.json"));
        let text = expanded_text_by_id(&screen.to_string(), "index.html#document", "result")
            .expect("label");
        assert_eq!(text, label);
    }
}
