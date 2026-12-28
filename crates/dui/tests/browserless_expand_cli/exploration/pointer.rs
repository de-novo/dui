//! Reopen a gesture path on a fresh page. A generated row only names the
//! regression and input. The native reference is an independent, opt-in test.
use super::{App, Value, expanded_text_by_id, fs, json, report_json};
use std::path::Path;

fn client() -> App {
    App::styled("pointer.html", "pointer.ts", "pointer.built.css")
}
fn plan() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/pointer.json"
    ))
    .expect("plan")
}
fn pointer(id: &str, kind: &str) -> Value {
    json!({"kind":"gesture","targetId":id,"gesture":{"kind":kind}})
}
fn control<'a>(page: &'a Value, id: &str) -> Option<&'a Value> {
    page["controls"]
        .as_array()
        .expect("controls")
        .iter()
        .find(|c| c["targetId"] == id)
}

#[test]
fn measured_gestures_reopen_with_the_same_events_points_and_next_actions() {
    let app = client();
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/pointer-expected.json"
    ))
    .expect("reference");
    let matrix = report_json(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/support-matrix.v1.json"),
    );
    for (width, height) in [(390, 844), (1440, 920)] {
        let graph = app.explore_at(&plan(), 1, 1, (width, height));
        let trace = &graph["replays"][0]["trace"];
        let steps = &trace["replay"]["steps"];
        let pages = &trace["pages"];
        assert_eq!(pages.as_array().expect("pages").len(), 12, "{steps}");
        for (index, id) in ["menu", "handle", "drag", "drop", "tap", "scroll"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                control(&pages[0], id).expect("control")["access"]["point"],
                expected["points"][index],
                "{id}"
            );
        }
        assert!(control(&pages[0], "extra").is_none());
        assert!(control(&pages[1], "extra").is_some());
        assert!(control(&pages[2], "extra").is_none());
        assert_eq!(
            control(&pages[0], "menu").expect("menu")["gestures"],
            json!(["hover"])
        );
        assert_eq!(
            control(&pages[1], "menu").expect("menu")["gestures"],
            json!(["leave"])
        );
        assert_eq!(
            control(&pages[3], "handle").expect("handle")["gestures"],
            json!(["release", "cancel"])
        );
        assert_eq!(control(&pages[9], "next").expect("next")["disabled"], true);
        assert_eq!(
            control(&pages[10], "next").expect("next")["disabled"],
            false
        );
        for step in steps.as_array().expect("steps").iter().take(10) {
            assert_eq!(step["motion"]["trusted"], false);
            assert_eq!(step["motion"]["viewport"], json!([width, height]));
        }
        let release = &steps[3];
        assert_eq!(release["targetId"], "drop");
        assert_eq!(release["motion"]["events"][1]["kind"], "pointerup");
        assert_eq!(release["motion"]["events"][1]["targetId"], "handle");
        assert_eq!(
            release["motion"]["events"][1]["point"],
            expected["points"][3]
        );
        assert_eq!(steps[5]["motion"]["events"][1]["kind"], "pointercancel");
        let drag = &steps[6]["motion"]["events"];
        assert_eq!(drag[0]["point"], expected["points"][2]);
        assert_eq!(drag[4]["point"], expected["points"][3]);
        assert_eq!(drag[6]["prevented"], true);
        assert_eq!(drag[7]["kind"], "drop");
        assert_eq!(steps[8]["motion"]["scroll"], json!([0, expected["scroll"]]));
        assert_eq!(steps[9]["motion"]["finalViewport"], json!([640, 720]));
        let case = format!("web.catalog.pointer.{width}x{height}");
        let row = matrix["replayCases"]["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|r| r["caseId"] == case)
            .expect("gesture row");
        let actions: Vec<_> = graph["transitions"]
            .as_array()
            .expect("edges")
            .iter()
            .map(|e| e["action"].clone())
            .collect();
        assert_eq!(row["actions"], json!(actions));
        assert_eq!(row["status"], "unverified");
        let reopened = app.restore_at("r0", &width.to_string(), &height.to_string(), &[]);
        assert_eq!(reopened["replay"]["matched"], true);
        let screen = app.root.path().join("screen.json");
        assert_eq!(
            report_json(&screen)["executedDocument"]["replay"],
            trace["replay"]
        );
        let output = fs::read_to_string(&screen).expect("screen");
        for (id, field) in [("result", "text"), ("events", "events")] {
            assert_eq!(
                expanded_text_by_id(&output, "index.html#document", id).expect("rendered text"),
                expected[field]
            );
        }
    }
}

#[test]
fn a_missing_hidden_or_missed_control_never_dispatches_following_steps() {
    let app = client();
    for (first, second, outcome) in [
        (
            pointer("menu", "hover"),
            pointer("shield", "press"),
            "missed",
        ),
        (pointer("menu", "hover"), pointer("away", "touch"), "missed"),
        (
            pointer("menu", "hover"),
            pointer("handle", "release"),
            "unsupported",
        ),
        (
            pointer("tap", "hover"),
            pointer("extra", "touch"),
            "unsupported",
        ),
        (
            pointer("remove", "press"),
            pointer("remove", "release"),
            "missing",
        ),
    ] {
        let mut inputs = plan();
        inputs["states"]["default"]["execution"]["replay"]["steps"] =
            json!([first, second, pointer("handle", "press")]);
        let (_, replay) = app.show(&inputs, (390, 844));
        let steps = &replay["steps"];
        if first["targetId"] == "tap" {
            assert_eq!(steps[0]["outcome"], "unchanged");
        }
        assert_eq!(steps[1]["outcome"], outcome, "{steps}");
        assert!(steps[1].get("motion").is_none());
        assert_eq!(steps[2]["outcome"], "unvisited");
    }
}
