//! An action can move or clip the controls that stay on the page. Each visit is checked with
//! the boxes of its own document, so a path shows the same controls as its page alone.
use super::{App, Value};

fn plan(text: &str) -> Value {
    serde_json::from_str(text).expect("plan")
}

fn steps(inputs: &mut Value) -> &mut Vec<Value> {
    inputs["states"]["default"]["execution"]["replay"]["steps"]
        .as_array_mut()
        .expect("steps")
}

#[test]
fn a_container_that_shrinks_after_the_click_keeps_its_path_and_its_sample() {
    let mut app = App::styled("shrinking.html", "shrinking.ts", "shrinking.built.css");
    let inputs = plan(include_str!(
        "../../../../../fixtures/state-replay/shrinking.json"
    ));
    #[cfg(unix)]
    app.count_workers();
    // `explore` fails on a path that was dropped.
    let graph = app.explore(&inputs, 3, 1);
    let paths = graph["replays"].as_array().expect("paths");
    assert_eq!(paths.len(), 3);
    #[cfg(unix)]
    assert_eq!(app.workers(), 2 * paths.len());
    for path in paths {
        let first = &path["trace"]["pages"][0]["controls"][0];
        assert_eq!(first["targetId"], "load");
        assert_eq!(first["access"]["pointer"], "eligible", "{first}");
    }
    assert_eq!(graph["variants"][0]["status"], "matched");
    let failed = paths
        .iter()
        .find(|path| path["variant"] == 0)
        .expect("failed request");
    assert_eq!(
        failed["trace"]["pages"][1]["requests"][0]["httpStatus"],
        503
    );
}

/// The text that each key adds pushes the controls below it down.
#[test]
fn a_page_far_along_a_path_shows_the_controls_of_that_page_alone() {
    let mut app = App::entry("keyboard.html", "keyboard.ts");
    let inputs = plan(include_str!(
        "../../../../../fixtures/state-replay/keyboard.json"
    ));
    #[cfg(unix)]
    app.count_workers();
    let whole = app.explore(&inputs, 1, 1);
    #[cfg(unix)]
    assert!(app.workers() <= 3);
    let pages = whole["replays"][0]["trace"]["pages"]
        .as_array()
        .expect("pages");
    // More documents than the live layouts of a page with much content.
    assert_eq!(pages.len(), 13);
    for visit in [1, 7] {
        let mut short = inputs.clone();
        steps(&mut short).truncate(visit);
        let alone = app.explore(&short, 1, 1);
        assert_eq!(
            alone["replays"][0]["trace"]["pages"][visit]["controls"], pages[visit]["controls"],
            "visit {visit}"
        );
    }
}

/// A path that begins again gets a layout of each visit too, also after the sixth.
#[test]
fn a_page_that_reads_its_own_layout_shows_the_controls_of_each_visit() {
    let app = App::styled("pointer.html", "pointer.ts", "pointer.built.css");
    let inputs = plan(include_str!(
        "../../../../../fixtures/state-replay/pointer.json"
    ));
    let whole = app.explore(&inputs, 1, 1);
    let pages = &whole["replays"][0]["trace"]["pages"];
    for visit in [3, 9] {
        let mut short = inputs.clone();
        steps(&mut short).truncate(visit);
        let alone = app.explore(&short, 1, 1);
        assert_eq!(
            alone["replays"][0]["trace"]["pages"][visit]["controls"], pages[visit]["controls"],
            "visit {visit}"
        );
    }
}
