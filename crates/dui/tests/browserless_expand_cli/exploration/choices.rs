//! Compare the explicit and discovered paths with the independent native input case.
use super::{App, Value, expanded_text_by_id, fs, json, report_json};
use std::path::Path;

fn plan() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/choices.json"
    ))
    .expect("choice inputs")
}
fn expected() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/choices-expected.json"
    ))
    .expect("native observations")
}

fn assert_output(path: &Path) {
    let expanded = fs::read_to_string(path).expect("expanded");
    for (id, field) in [("result", "text"), ("events", "events")] {
        assert_eq!(
            expanded_text_by_id(&expanded, "index.html#document", id).expect("app output"),
            expected()[field],
            "{field}"
        );
    }
}

#[test]
fn native_choice_replay_matches_the_recorded_event_order_and_selection() {
    let app = App::entry("choices.html", "choices.ts");
    let root = app.root.path();
    let inputs = plan();
    for (width, height) in [(390, 844), (1440, 920)] {
        let size = (width, height);
        let (result, explicit) = app.show(&inputs, size);
        assert_eq!(result, expected()["text"]);
        assert_output(&root.join("model.json"));
        let steps = &explicit["steps"];
        assert_eq!(steps[0]["selection"]["before"]["indeterminate"], true);
        assert_eq!(steps[0]["selection"]["after"]["checked"], true);
        assert_eq!(steps[0]["selection"]["after"]["indeterminate"], false);
        assert_eq!(steps[1]["selection"]["before"]["checked"], false);
        assert_eq!(steps[1]["selection"]["after"]["checked"], true);
        assert_eq!(steps[2]["outcome"], "unchanged");
        assert_eq!(
            steps[3]["selection"]["after"]["options"][1]["selected"],
            true
        );
        assert_eq!(steps[4]["outcome"], "unchanged");
        assert_eq!(steps[5]["effects"]["control"], true);
        assert_eq!(steps[5]["effects"]["markup"], false);
        assert_eq!(
            steps[6]["selection"]["after"]["options"][0]["selected"],
            false
        );
        let graph = app.explore_at(&inputs, 1, 1, size);
        let matrix = report_json(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/support-matrix.v1.json"),
        );
        let id = format!("web.catalog.choices.{width}x{height}");
        let row = matrix["replayCases"]["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["caseId"] == id)
            .expect("choice case");
        let actions: Vec<_> = graph["transitions"]
            .as_array()
            .expect("edges")
            .iter()
            .map(|edge| edge["action"].clone())
            .collect();
        assert_eq!(row["actions"], json!(actions));
        assert_eq!(row["expectedText"], result);
        assert_eq!(graph["replays"][0]["trace"]["replay"], explicit);
        let pages = &graph["replays"][0]["trace"]["pages"];
        assert_eq!(pages[0]["controls"][1]["selection"]["checked"], true);
        assert_eq!(pages[2]["controls"][1]["selection"]["checked"], false);
        assert_eq!(pages[2]["controls"][2]["selection"]["checked"], true);
        let edge = &graph["transitions"][5];
        assert_eq!(edge["markupChanged"], false);
        assert_eq!(edge["availableActionsChanged"], true);
        assert_eq!(edge["action"], "select tags green");
        assert!(!graph.to_string().contains("private-choice-marker"));
        let restored = app.restore_at("r0", &width.to_string(), &height.to_string(), &[]);
        assert_eq!(restored["replay"]["matched"], true, "{restored}");
        assert_output(&root.join("screen.json"));
        assert_eq!(
            report_json(&root.join("screen.json"))["executedDocument"]["replay"],
            explicit
        );
    }
}

#[test]
fn explore_native_choices_and_recheck_the_prefix_at_both_sizes() {
    let app = App::entry("choices.html", "choices.ts");
    for (width, height) in [(390, 844), (1440, 920)] {
        let size = (width, height);
        // Apply locks the delivery fields. The remaining immediate choices
        // fit in a small search even when the rest of the suite runs in parallel.
        let graph = app.explore_at(&plan(), 5, 1, size);
        let paths = graph["replays"].as_array().expect("paths");
        let last = |path: &Value| {
            path["trace"]["replay"]["steps"]
                .as_array()
                .and_then(|s| s.last())
                .cloned()
                .expect("last")
        };
        assert_eq!(paths.len(), 5);
        let apply = paths
            .iter()
            .skip(1)
            .find(|path| last(path)["targetId"] == "apply")
            .expect("apply");
        let id = apply["id"].as_str().expect("path");
        assert_eq!(
            app.restore_at(id, &width.to_string(), &height.to_string(), &[])["replay"]["matched"],
            true
        );
        assert_output(&app.root.path().join("screen.json"));
        for (kind, option, selected) in [("deselect", "green", false), ("select", "red", true)] {
            let choice = paths
                .iter()
                .find(|path| last(path)["kind"] == kind && last(path)["optionId"] == option)
                .expect("automatic selection");
            let restored = app.restore_at(
                choice["id"].as_str().expect("id"),
                &width.to_string(),
                &height.to_string(),
                &[],
            );
            assert_eq!(restored["replay"]["matched"], true);
            let output = report_json(&app.root.path().join("screen.json"));
            assert_eq!(
                output["executedDocument"]["replay"],
                choice["trace"]["replay"]
            );
            let step = last(choice);
            let options = step["selection"]["after"]["options"]
                .as_array()
                .expect("selected options");
            let found = options
                .iter()
                .find(|item| item["targetId"] == option)
                .expect("target option");
            assert_eq!(found["selected"], selected);
        }
        assert!(
            graph["unvisited"]
                .as_array()
                .expect("skipped")
                .iter()
                .any(|gap| gap["reason"] == "disabled-option")
        );
        let pages = paths[0]["trace"]["pages"].as_array().expect("prefix");
        let locked = &pages.last().expect("delivery fixed")["controls"];
        for index in 0..4 {
            assert_eq!(locked[index]["disabled"], true);
        }
        assert_eq!(locked[4]["disabled"], false);
        let first = &pages[0];
        let last_control = first["controls"]
            .as_array()
            .expect("controls")
            .last()
            .expect("ambiguous");
        assert_eq!(last_control["selection"]["omitted"], 3);
    }
}

#[test]
fn disabled_or_unresolved_choices_cannot_change_the_form() {
    let app = App::entry("choices.html", "choices.ts");
    let click = |target: &str| json!({"kind":"click","targetId":target});
    let select =
        |target: &str, option: &str| json!({"kind":"select","targetId":target,"optionId":option});
    for (request, reason) in [
        (click("blocked"), "disabled"),
        (select("plan", "closed"), "disabled"),
        (select("plan", "sold"), "disabled"),
        (select("ambiguous", "duplicate"), "ambiguous"),
        (select("tags", "green"), "missing"),
        (select("plan", "blue"), "unsupported"),
        (
            json!({"kind":"deselect","targetId":"plan","optionId":"basic"}),
            "unsupported",
        ),
    ] {
        let mut inputs = plan();
        inputs["states"]["default"]["execution"]["replay"]["steps"] =
            json!([click("remove"), request, click("accept")]);
        let (_, replay) = app.show(&inputs, (390, 844));
        assert_eq!(replay["steps"][1]["outcome"], reason, "{replay}");
        assert_eq!(
            replay["steps"][2]["outcome"],
            if reason == "disabled" {
                "changed"
            } else {
                "unvisited"
            }
        );
    }
}

#[test]
fn deferred_focus_and_changed_markup_use_the_current_document() {
    use crate::expanded::{element_with_id, expanded_root, literal_prop};

    let app = App::entry("focus.html", "focus.ts");
    let inputs: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/focus.json"
    ))
    .expect("focus plan");
    for size in [(390, 844), (1440, 920)] {
        let (text, replay) = app.show(&inputs, size);
        assert_eq!(text, "delivery@0 delivery@15 page@16");
        assert_eq!(replay["steps"][0]["effects"]["control"], true);
        let root = expanded_root(&app.root.path().join("model.json"), "index.html#document");
        let prop = |id: &str, name: &str| {
            let control = element_with_id(&root, id).expect("observed control");
            literal_prop(control, &format!("data-dui-control-{name}")).map(str::to_owned)
        };
        assert_eq!(prop("revision", "value").as_deref(), Some("saved"));
        assert_eq!(prop("revision", "value-source").as_deref(), Some("markup"));
        assert_eq!(prop("attachment", "value"), None);
        assert_eq!(prop("pickup", "selected-index").as_deref(), Some("1"));
        for (id, value) in [("shop", "false"), ("counter", "true")] {
            assert_eq!(prop(id, "selected").as_deref(), Some(value));
            assert_eq!(prop(id, "selected-source").as_deref(), Some("property"));
        }
    }
}
