//! Select only variants backed by actual requests or storage reads. Each
//! selected path executes the same built client against a fresh environment.
use super::{App, Value, expanded_text_by_id, fs, json, report_json};

fn inputs(indices: &[usize]) -> Value {
    let mut plan: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/variants.json"
    ))
    .expect("plan");
    let variants = &mut plan["states"]["default"]["execution"]["variants"];
    *variants = json!(
        indices
            .iter()
            .map(|i| variants[*i].clone())
            .collect::<Vec<_>>()
    );
    plan
}

fn expected() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/variants-expected.json"
    ))
    .expect("controlled reference")
}

fn redacted(output: &Value) {
    let raw = output.to_string();
    for value in [
        "sample-reader-marker",
        "sample-body-marker",
        "sample-recovery-marker",
        "sample-storage-marker",
        "/items",
        "/unused",
        "terms=sample",
        "/retry",
        "\"reader\"",
        "\"terms\"",
    ] {
        assert!(!raw.contains(value), "sample leaked {value}");
    }
}

fn check_page(trace: &Value, want: &Value) {
    let page = trace["pages"]
        .as_array()
        .expect("visits")
        .last()
        .expect("final");
    let enabled = page["controls"]
        .as_array()
        .expect("controls")
        .iter()
        .filter(|c| c["disabled"] == false)
        .map(|c| &c["targetId"])
        .collect::<Vec<_>>();
    if want[1].is_null() {
        assert!(enabled.is_empty())
    } else {
        assert_eq!(enabled, vec![&want[1]])
    }
}

fn restore(app: &App, size: (u32, u32), id: &str, expected: &Value) -> Value {
    let summary = app.restore_at(id, &size.0.to_string(), &size.1.to_string(), &[]);
    assert_eq!(summary["replay"]["matched"], true, "{summary}");
    redacted(&summary);
    let screen = report_json(&app.root.path().join("screen.json"));
    redacted(&screen);
    let label =
        expanded_text_by_id(&screen.to_string(), "index.html#document", "result").expect("text");
    assert_eq!(expected[0], label);
    screen
}

#[test]
fn declared_inputs_produce_independent_roots_with_the_observed_next_actions() {
    let app = App::entry("variants.html", "variants.ts");
    let expected = expected();
    for size in [(390, 844), (1440, 920)] {
        // Independent groups keep each bounded search small under load.
        for selected in [&[0, 1, 2][..], &[3, 4], &[5, 6, 7]] {
            let mut slots = selected.to_vec();
            slots.extend([8, 9]);
            let plan = inputs(&slots);
            let graph = app.explore_at(&plan, selected.len() + 1, 1, size);
            redacted(&graph);
            assert_eq!(
                graph["replays"].as_array().expect("roots").len(),
                selected.len() + 1
            );
            assert_eq!(
                graph["transitions"]
                    .as_array()
                    .expect("only the load action")
                    .len(),
                selected.len() + 1
            );
            check_page(&graph["replays"][0]["trace"], &expected["cases"][0]);
            for (i, &case) in selected.iter().enumerate() {
                let entry = &graph["variants"][i];
                let id = format!("r{}", i + 1);
                assert_eq!(entry["source"], "execution.variants");
                assert_eq!(entry["status"], "matched");
                assert_eq!(entry["observedIn"], "r0");
                assert_eq!(entry["replay"], id);
                assert_eq!(entry["generated"], false);
                let record = &graph["replays"][i + 1];
                assert_eq!(record["variant"], i);
                assert!(record["forkedAt"].is_null());
                assert_eq!(record["trace"]["replay"]["steps"][0]["targetId"], "load");
                let want = &expected["cases"][case + 1];
                check_page(&record["trace"], want);
                let req = &record["trace"]["pages"][1]["requests"];
                match case {
                    0 => {
                        assert_eq!(req[0]["outcome"], "pending");
                        assert!(req[0]["httpStatus"].is_null());
                        assert_eq!(graph["unresolved"][0]["reason"], "pending-response");
                    }
                    1 | 7 => assert_eq!(req[0]["httpStatus"], 200),
                    2 => assert_eq!(req[0]["httpStatus"], 503),
                    3 => assert_eq!(req[0]["httpStatus"], 403),
                    4 => assert_eq!(req[0]["outcome"], "failed"),
                    5 | 6 => assert_eq!(*req, json!([])),
                    _ => panic!("unexpected sample"),
                }
                let screen = restore(&app, size, &id, want);
                assert_eq!(
                    screen["executedDocument"]["replay"],
                    record["trace"]["replay"]
                );
            }
            for i in selected.len()..slots.len() {
                assert_eq!(graph["variants"][i]["status"], "unobserved");
            }
        }
    }
}

#[test]
fn retry_inherits_the_failed_request_sample_and_invalidates_on_input_change() {
    let app = App::entry("variants.html", "variants.ts");
    let mut plan = inputs(&[2]);
    let graph = app.explore(&plan, 5, 1);
    let retry = graph["replays"]
        .as_array()
        .expect("paths")
        .iter()
        .find(|path| {
            path["variant"] == 0 && path["trace"]["replay"]["steps"][1]["targetId"] == "retry"
        })
        .expect("retry from outage");
    assert_eq!(retry["forkedAt"], json!({"replay":"r1","visit":1}));
    assert_eq!(retry["trace"]["pages"][2]["requests"][0]["httpStatus"], 200);
    let want = &expected()["recovery"];
    check_page(&retry["trace"], want);
    let id = retry["id"].as_str().expect("id");
    restore(&app, (390, 844), id, want);
    let previous = fs::read(app.root.path().join("screen.json")).expect("restored");
    // The child repeats r1's outage before retrying. Even a fresh execution
    // cannot justify attaching that retry to the control's successful load.
    let mut moved = graph.clone();
    let child = moved["replays"]
        .as_array_mut()
        .expect("paths")
        .iter_mut()
        .find(|r| r["id"] == id)
        .expect("retry");
    child["forkedAt"]["replay"] = json!("r0");
    let saved = app.root.path().join("observed.json");
    fs::write(&saved, moved.to_string()).expect("changed parent");
    assert_ne!(app.replay(id, "390", &[])["status"], "ok");
    assert_eq!(
        fs::read(app.root.path().join("screen.json")).expect("kept"),
        previous
    );
    fs::write(&saved, graph.to_string()).expect("restore graph");
    plan["states"]["default"]["execution"]["variants"][0]["response"]["status"] = json!(403);
    fs::write(app.root.path().join("inputs.json"), plan.to_string()).expect("edited response");
    let failure = app.replay(id, "390", &[]);
    assert!(
        failure["reason"]
            .as_str()
            .is_some_and(|r| r.contains("replay-mismatch")),
        "{failure}"
    );
    assert_eq!(
        fs::read(app.root.path().join("screen.json")).expect("kept"),
        previous
    );
}

#[test]
fn an_unplanned_action_exposes_a_request_and_preserves_unvisited_samples() {
    let app = App::entry("variants.html", "variants.ts");
    let mut plan = inputs(&[3, 0, 8]);
    plan["states"]["default"]["execution"]
        .as_object_mut()
        .expect("execution")
        .remove("replay");
    let graph = app.explore(&plan, 3, 1);
    assert_eq!(graph["variants"][0]["observedIn"], "r1");
    assert_eq!(graph["variants"][0]["replay"], "r2");
    assert_eq!(graph["variants"][1]["status"], "unvisited");
    assert_eq!(graph["variants"][1]["reason"], "run-limit");
    assert_eq!(graph["variants"][2]["status"], "unobserved");
    assert_eq!(graph["replays"][2]["explicitSteps"], 0);
    let screen = restore(&app, (390, 844), "r2", &expected()["cases"][4]);
    assert_eq!(
        screen["mockValues"][0]["value"],
        json!({"httpStatus":403,"redacted":true})
    );
    for (path, bad) in [
        ("/replays/2/variant", json!(1)),
        // r0 precedes the request, r1 is the first run that made it.
        ("/variants/0/observedIn", json!("r0")),
        ("/variants/0/observedIn", json!("r2")),
        ("/variants/0/generated", json!(true)),
        ("/variants/0/kind", json!("failure")),
    ] {
        let mut edited = graph.clone();
        *edited.pointer_mut(path).expect("existing field") = bad;
        fs::write(app.root.path().join("observed.json"), edited.to_string())
            .expect("bad reference");
        let summary = app.replay("r2", "390", &[]);
        assert_ne!(summary["status"], "ok", "{path}");
        assert_eq!(report_json(&app.root.path().join("screen.json")), screen);
    }
}

#[test]
fn missing_answers_do_not_become_successful_requests() {
    let app = App::entry("variants.html", "variants.ts");
    let mut plan = inputs(&[3]);
    plan["states"]["default"]["execution"]["resources"]
        .as_object_mut()
        .expect("resources")
        .remove("/items");
    let graph = app.explore(&plan, 2, 1);
    redacted(&graph);
    let page = &graph["replays"][0]["trace"]["pages"][1];
    assert_eq!(page["requests"][0]["outcome"], "pending");
    assert!(page["requests"][0]["httpStatus"].is_null());
    check_page(&graph["replays"][0]["trace"], &expected()["cases"][1]);
    restore(&app, (390, 844), "r0", &expected()["cases"][1]);
    assert_eq!(graph["variants"][0]["observedIn"], "r0");
    assert_eq!(
        graph["replays"][1]["trace"]["pages"][1]["requests"][0]["httpStatus"],
        403
    );
}
