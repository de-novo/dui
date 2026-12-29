use crate::{
    app::App,
    choice_fixture::{assert_output, plan},
    expanded::report_json,
};
use serde_json::Value;

#[test]
fn explore_native_choices_and_recheck_the_prefix_at_both_sizes() {
    let _guard = super::exclusive_search();
    let app = App::entry("choices.html", "choices.ts");
    for (width, height) in [(390, 844), (1440, 920)] {
        let size = (width, height);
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
