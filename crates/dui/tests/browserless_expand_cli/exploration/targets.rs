//! The same visible labels cannot select a control. Replay the actual tree scope.
use super::{App, Value, expanded_text_by_id, fs, json, report_json};
use std::path::Path;
fn client() -> App {
    App::styled("targets.html", "targets.ts", "targets.built.css")
}
fn plan() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/targets.json"
    ))
    .expect("targets")
}
fn control<'a>(page: &'a Value, id: &str) -> &'a Value {
    page["controls"]
        .as_array()
        .expect("controls")
        .iter()
        .find(|v| v["targetId"] == id)
        .expect("target")
}
fn target_ids(page: &Value) -> Vec<&str> {
    page["controls"]
        .as_array()
        .expect("controls")
        .iter()
        .map(|v| v["targetId"].as_str().expect("address"))
        .collect()
}
#[test]
fn observe_target_scopes_and_replay_the_correct_nodes_at_both_sizes() {
    let app = client();
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/targets-expected.json"
    ))
    .expect("native observations");
    let inputs = plan();
    let matrix = report_json(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/support-matrix.v1.json"),
    );
    for (width, height) in [(390, 844), (1440, 920)] {
        let size = (width, height);
        let graph = app.explore_at(&inputs, 1, 1, size);
        assert!(!graph.to_string().contains("closed-content-marker"));
        let trace = &graph["replays"][0]["trace"];
        let pages = &trace["pages"];
        let steps = &trace["replay"]["steps"];
        assert_eq!(pages.as_array().expect("pages").len(), 6, "{steps}");
        assert_eq!(steps[2]["clickTarget"], "panel");
        assert_eq!(steps[3]["clickTarget"], "slotted");
        let initial = &pages[0];
        let targets = target_ids(initial);
        assert!(targets.contains(&"@1.2.1.2~1"));
        assert!(targets.contains(&"@1.2.1.3~1"));
        assert!(targets.contains(&"@1.2.1.4.s.1~1"));
        assert!(targets.contains(&"@1.2.1.5.f.1.2.1~1"));
        assert!(!targets.contains(&"clone"));
        assert!(target_ids(&pages[1]).contains(&"@1.2.1.1~2"));
        assert_eq!(control(initial, "slotted")["access"]["slotted"], true);
        for reason in [
            "hidden",
            "inert",
            "unassigned",
            "closed-shadow",
            "inaccessible-frame",
        ] {
            assert!(
                initial["omissions"]
                    .as_array()
                    .expect("omissions")
                    .iter()
                    .any(|item| item["reason"] == reason && item["count"] == 1),
                "{initial}"
            );
        }
        for (id, reason) in [
            ("through", "pointer-events"),
            ("veiled", "invisible"),
            ("blocked", "disabled"),
            ("under", "occluded"),
            ("cut", "clipped"),
            ("off", if width == 390 { "outside" } else { "eligible" }),
            ("@1.2.1.5.f.1.2.1~1", "unknown"),
        ] {
            let access = &control(initial, id)["access"];
            assert_eq!(access["pointer"], reason, "{id} {access}");
            if matches!(
                id,
                "through" | "veiled" | "blocked" | "under" | "cut" | "off"
            ) {
                // Native hit testing includes disabled controls. They still
                // cannot be activated, so preserve the separate disabled flag.
                let hit = expected["hit"][width.to_string()]
                    .as_array()
                    .expect("native hits")
                    .contains(&json!(id));
                assert_eq!(
                    access["pointer"] == "eligible",
                    hit && id != "blocked",
                    "{id}"
                );
                assert_eq!(
                    access["focus"] == "eligible",
                    expected["focus"]
                        .as_array()
                        .expect("observed focus")
                        .contains(&json!(id))
                );
            }
        }
        let case = format!("web.catalog.targets.{width}x{height}");
        let row = matrix["replayCases"]["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|r| r["caseId"] == case)
            .expect("target row");
        let actions: Vec<_> = graph["transitions"]
            .as_array()
            .expect("edges")
            .iter()
            .map(|edge| edge["action"].clone())
            .collect();
        assert_eq!(row["actions"], json!(actions));
        let restored = app.restore_at("r0", &width.to_string(), &height.to_string(), &[]);
        assert_eq!(restored["replay"]["matched"], true);
        let screen = app.root.path().join("screen.json");
        let text = fs::read_to_string(&screen).expect("screen");
        assert_eq!(
            report_json(&screen)["executedDocument"]["replay"],
            trace["replay"]
        );
        for (id, field) in [("result", "text"), ("events", "events")] {
            assert_eq!(
                expanded_text_by_id(&text, "index.html#document", id).expect("rendered output"),
                expected[field]
            );
        }
    }
}

#[test]
fn never_click_the_replacement_or_a_document_duplicate_by_accident() {
    let app = client();
    let mut inputs = plan();
    let first = inputs["states"]["default"]["execution"]["replay"]["steps"][0].clone();
    let slot = json!({"kind":"click","targetId":"slotted"});
    for (action, reason) in [
        (first.clone(), "missing"),
        (json!({"kind":"click","targetId":"clone"}), "ambiguous"),
        (json!({"kind":"click","targetId":"@1.2.1.1~2"}), "missing"),
    ] {
        inputs["states"]["default"]["execution"]["replay"]["steps"] = json!([first, action, slot]);
        let (shown, replay) = app.show(&inputs, (390, 844));
        assert_eq!(shown, "first");
        assert_eq!(replay["steps"][1]["outcome"], reason, "{replay}");
        assert_eq!(replay["steps"][2]["outcome"], "unvisited");
    }
}

#[test]
fn discover_and_reopen_an_anonymous_control_without_a_plan() {
    let app = client();
    let inputs = json!({"states":{"default":{"execution":{}}}});
    let graph = app.explore_at(&inputs, 2, 1, (390, 844));
    let step = &graph["replays"][1]["trace"]["replay"]["steps"][0];
    assert_eq!(step["scoped"], true);
    assert_eq!(step["targetId"], "@1.2.1.1~1");
    assert_eq!(
        app.restore_at("r1", "390", "844", &[])["replay"]["matched"],
        true
    );
    let output = fs::read_to_string(app.root.path().join("screen.json")).expect("reopened");
    assert_eq!(
        expanded_text_by_id(&output, "index.html#document", "result").as_deref(),
        Some("first")
    );
}
