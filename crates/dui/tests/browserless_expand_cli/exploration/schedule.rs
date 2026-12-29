//! Keep the async order even when both application paths converge on
//! the same available action after closing and reopening a connection.
use super::{App, Value, expanded_text_by_id, fs, json, report_json};

fn inputs(reverse: bool) -> Value {
    let mut plan: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/schedule.json"
    ))
    .expect("plan");
    let channels = &mut plan["states"]["default"]["execution"]["schedule"];
    if reverse {
        channels[2]["delayMs"] = json!(14);
        channels[3]["delayMs"] = json!(6);
    }
    plan
}

fn redacted(value: &Value) {
    let raw = value.to_string();
    let plan = inputs(false);
    let execution = &plan["states"]["default"]["execution"];
    let mut sensitive = vec![];
    for item in execution["schedule"].as_array().expect("schedule") {
        sensitive.push(item["path"].as_str().expect("private path"));
        for event in item["events"].as_array().into_iter().flatten() {
            if let Some(data) = event["data"].as_str() {
                sensitive.push(data);
            }
        }
    }
    for resource in execution["resources"]
        .as_object()
        .expect("resources")
        .values()
    {
        sensitive.push(resource["body"][0].as_str().expect("private body"));
    }
    for private in sensitive {
        assert!(!raw.contains(private), "private schedule leaked {private}");
    }
}

#[test]
fn opposite_responses_select_different_actions_and_preserve_order_through_recovery() {
    let app = App::entry("schedule.html", "schedule.ts");
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/schedule-expected.json"
    ))
    .expect("reference");
    for size in [(390, 844), (1440, 920)] {
        for i in 0..2 {
            let plan = inputs(i == 1);
            let graph = app.explore_at(&plan, 1, 1, size);
            redacted(&graph);
            let path = &graph["replays"][0];
            assert_eq!(path["verification"], "matched");
            let pages = &path["trace"]["pages"];
            assert_eq!(
                pages[0]["deliveries"]["pending"]
                    .as_array()
                    .expect("declared")
                    .len(),
                16
            );
            assert!(
                pages[0]["deliveries"]["events"]
                    .as_array()
                    .expect("initial")
                    .is_empty()
            );
            assert_eq!(pages[1]["timeMs"], 30);
            assert_eq!(pages[1]["controls"][0]["targetId"], expected["next"][i]);
            assert_eq!(pages[1]["requests"].as_array().expect("answers").len(), 3);
            let first = pages[1]["deliveries"]["events"].as_array().expect("timers");
            let second = pages[2]["deliveries"]["events"]
                .as_array()
                .expect("streams");
            let sequence = first.iter().chain(second);
            for (position, e) in sequence.clone().enumerate() {
                assert_eq!(e["sequence"], position + 1);
                if e["cancelled"] == false {
                    assert_eq!(e["timeMs"], e["task"]["dueMs"]);
                }
            }
            let times = sequence
                .map(|e| e["timeMs"].as_u64().expect("time"))
                .collect::<Vec<_>>();
            assert_eq!(
                times,
                [
                    5, 10, 10, 12, 12, 16, 22, 30, 31, 33, 35, 38, 39, 39, 41, 43, 45, 46, 48
                ]
            );
            for (row, source, due) in [
                (&first[2], "interval", 15),
                (&first[4], "fetch", 45),
                (&second[5], "event-source", 44),
            ] {
                assert_eq!(row["cancelled"], true);
                assert_eq!(row["task"]["source"], source);
                assert_eq!(row["task"]["dueMs"], due);
            }
            assert_eq!(first[6]["task"]["channel"], 3 + i);
            assert_eq!(first[7]["task"]["channel"], 4 - i);
            assert_eq!(pages[2]["timeMs"], 48);
            assert_eq!(
                pages[2]["deliveries"]["pending"],
                json!([{"source":"event-source","channel":8,"index":0,"kind":"open"}])
            );
            assert_eq!(pages[2]["controls"][0]["targetId"], "done");
            let summary = app.restore_at("r0", &size.0.to_string(), &size.1.to_string(), &[]);
            assert_eq!(summary["replay"]["matched"], true, "{summary}");
            redacted(&summary);
            let screen = report_json(&app.root.path().join("screen.json"));
            redacted(&screen);
            let text = expanded_text_by_id(&screen.to_string(), "index.html#document", "result")
                .expect("label");
            let words = [
                &expected["prefix"],
                &expected["orders"][i],
                &expected["suffix"],
            ]
            .map(|v| v.as_str().expect("text"))
            .join(" ");
            assert_eq!(text, words);
        }
    }
}

#[test]
fn a_schedule_change_or_incomplete_journal_leaves_the_saved_screen_intact() {
    let app = App::entry("schedule.html", "schedule.ts");
    let graph = app.explore(&inputs(false), 1, 1);
    let root = app.root.path();
    assert_eq!(app.replay("r0", "390", &[])["status"], "ok");
    let screen = fs::read(root.join("screen.json")).expect("saved screen");
    for (path, value) in [
        ("/1/deliveries/events/1/sequence", json!(12)),
        ("/2/deliveries/pending", json!([])),
        ("/1/deliveries/events/4/cancelled", json!(false)),
        ("/2/deliveries/events/2/task/kind", json!("message")),
    ] {
        let mut edited = graph.clone();
        *edited["replays"][0]["trace"]["pages"]
            .pointer_mut(path)
            .expect("existing reference") = value;
        fs::write(root.join("observed.json"), edited.to_string()).expect("edited graph");
        assert_ne!(app.replay("r0", "390", &[])["status"], "ok", "{path}");
        assert_eq!(
            fs::read(root.join("screen.json")).expect("preserved"),
            screen
        );
    }
    fs::write(root.join("observed.json"), graph.to_string()).expect("graph");
    fs::write(root.join("inputs.json"), inputs(true).to_string()).expect("other order");
    let failure = app.replay("r0", "390", &[]);
    assert!(
        failure["reason"]
            .as_str()
            .is_some_and(|s| s.contains("replay-mismatch")),
        "{failure}"
    );
    assert_eq!(
        fs::read(root.join("screen.json")).expect("preserved"),
        screen
    );
}
