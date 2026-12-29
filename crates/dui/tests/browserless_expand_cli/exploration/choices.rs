//! Compare the explicit and discovered paths with the independent native input case.
use super::{App, Value, json, report_json};
use std::path::Path;

use super::choice_fixture::{assert_output, expected, plan};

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
