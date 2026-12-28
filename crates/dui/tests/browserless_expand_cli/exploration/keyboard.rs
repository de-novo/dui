//! Check the built keyboard client against native browser input and replay it again.
use super::{App, Value, expanded_text_by_id, fs, json, report_json};
use std::path::Path;

fn plan() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/keyboard.json"
    ))
    .expect("keyboard plan")
}

fn assert_output(path: &Path, expected: &Value) {
    let expanded = fs::read_to_string(path).expect("expanded");
    for (id, field) in [("result", "text"), ("events", "events")] {
        assert_eq!(
            expanded_text_by_id(&expanded, "index.html#document", id).expect("app output"),
            expected[field],
            "{field}"
        );
    }
}

#[test]
fn keyboard_path_matches_native_events_and_restores_the_same_form() {
    let app = App::entry("keyboard.html", "keyboard.ts");
    let inputs = plan();
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/keyboard-expected.json"
    ))
    .expect("keyboard observations");
    for (width, height) in [(390, 844), (1440, 920)] {
        let size = (width, height);
        let (result, explicit) = app.show(&inputs, size);
        assert_eq!(result, expected["text"]);
        let root = app.root.path();
        assert_output(&root.join("model.json"), &expected);
        let steps = &explicit["steps"];
        let key = |i: usize| &steps[i]["keyboard"];
        let kinds = |i: usize| {
            key(i)["events"]
                .as_array()
                .expect("events")
                .iter()
                .map(|event| event["kind"].as_str().expect("kind"))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds(1),
            ["keydown", "keypress", "click", "invalid", "keyup"]
        );
        assert_eq!(key(1)["events"][3]["prevented"], true);
        assert_eq!(key(1)["focusAfter"], "name");
        assert_eq!(steps[2]["stroke"]["ctrl"], true);
        assert_eq!(key(2)["defaultAction"], "cancelled");
        assert_eq!(key(4)["focusAfter"], "go");
        assert_eq!(steps[5]["stroke"]["shift"], true);
        assert_eq!(key(5)["focusAfter"], "name");
        assert_eq!(
            kinds(6),
            ["keydown", "keypress", "click", "submit", "keyup"]
        );
        assert_eq!(key(6)["events"][3]["submitterId"], "go");
        assert_eq!(key(6)["events"][3]["prevented"], true);
        assert!(key(6)["events"][3].get("submissionBlocked").is_none());
        assert_eq!(kinds(9), ["keydown", "keyup"]);
        assert_eq!(key(9)["defaultAction"], "cancelled");
        assert_eq!(
            kinds(11),
            ["keydown", "keypress", "keyup", "click", "submit"]
        );
        assert_eq!(key(11)["events"][4]["submitterId"], "send");
        for step in steps
            .as_array()
            .expect("steps")
            .iter()
            .filter(|s| s["kind"] == "key")
        {
            assert_eq!(step["keyboard"]["trusted"], false);
            assert_eq!(step["keyboard"]["focusBefore"], step["targetId"]);
        }
        let graph = app.explore_at(&inputs, 1, 1, size);
        let pages = graph["replays"][0]["trace"]["pages"]
            .as_array()
            .expect("pages");
        let focus: Vec<_> = pages
            .iter()
            .skip(1)
            .map(|page| {
                page["controls"]
                    .as_array()
                    .expect("controls")
                    .iter()
                    .find(|control| control["focused"] == true)
                    .expect("active")["targetId"]
                    .clone()
            })
            .collect();
        let enabled: Vec<_> = pages.last().expect("last")["controls"]
            .as_array()
            .expect("controls")
            .iter()
            .filter(|control| control["disabled"] == false)
            .map(|control| control["targetId"].clone())
            .collect();
        assert_eq!(json!(focus), expected["focus"]);
        assert_eq!(json!(enabled), expected["enabled"]);
        let matrix = report_json(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/support-matrix.v1.json"),
        );
        let id = format!("web.catalog.keyboard.{width}x{height}");
        let row = matrix["replayCases"]["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["caseId"] == id)
            .expect("keyboard case");
        let actions: Vec<_> = graph["transitions"]
            .as_array()
            .expect("edges")
            .iter()
            .map(|edge| edge["action"].clone())
            .collect();
        assert_eq!(row["actions"], json!(actions));
        assert_eq!(row["expectedText"], result);
        assert_eq!(graph["replays"][0]["trace"]["replay"], explicit);
        for (visit, action) in [
            (1, "key name Enter"),
            (5, "key go Shift+Tab"),
            (11, "key send Space"),
        ] {
            assert!(
                graph["configurations"][visit]["availableActions"]
                    .as_array()
                    .expect("actions")
                    .iter()
                    .any(|item| item == action)
            );
        }
        let restored = app.restore_at("r0", &width.to_string(), &height.to_string(), &[]);
        assert_eq!(restored["replay"]["matched"], true, "{restored}");
        assert_output(&root.join("screen.json"), &expected);
        assert_eq!(
            report_json(&root.join("screen.json"))["executedDocument"]["replay"],
            explicit
        );
    }
}

#[test]
fn no_focus_no_dispatch_and_no_default_on_a_disabled_first_submitter() {
    let app = App::entry("keyboard.html", "keyboard.ts");
    let mut inputs = plan();
    let focus = |target: &str| json!({"kind":"focus","targetId":target});
    let key =
        |target: &str, name: &str| json!({"kind":"key","targetId":target,"stroke":{"key":name}});
    inputs["states"]["default"]["execution"]["replay"]["steps"] = json!([
        focus("title"),key("title","Enter"),focus("post"),key("post","Space"),
        {"kind":"input","targetId":"comment","sampleId":"feedback","value":"typed sample"},
        key("comment","Enter"),key("go","Space"),focus("name")
    ]);
    let (_, replay) = app.show(&inputs, (390, 844));
    let steps = &replay["steps"];
    assert_eq!(steps[1]["outcome"], "unchanged", "{replay}");
    assert_eq!(steps[1]["keyboard"]["defaultAction"], "none");
    assert_eq!(steps[3]["keyboard"]["focusAfter"], "comment");
    let sent = &steps[5]["keyboard"]["events"][3];
    assert_eq!(sent["submitterId"], "post");
    assert_eq!(sent["prevented"], false);
    assert_eq!(sent["submissionBlocked"], true);
    assert_eq!(steps[6]["outcome"], "notFocused");
    assert!(steps[6].get("keyboard").is_none());
    assert_eq!(steps[7]["outcome"], "unvisited");
}
