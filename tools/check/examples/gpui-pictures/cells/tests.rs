use super::{
    PIXELS, Row, Shot, View, controls, corner, finish, image, judge, page, stage, stored,
    verdicts::{Known, outcome, sorted, supported},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A white stage with `dark` black pixels in one row.
fn picture(dark: usize) -> Vec<u8> {
    let mut rgba = vec![255; 180 * 120 * 4];
    for pixel in rgba.chunks_exact_mut(4).skip(180 * 60).take(dark) {
        pixel[..3].fill(0);
    }
    image::encode(180, 120, &rgba).expect("picture")
}

fn view(must_show: bool) -> View {
    let assertions = if must_show {
        json!([{ "type": "regionEqual" }, { "type": "regionsDiffer" }])
    } else {
        json!([{ "type": "regionEqual" }])
    };
    View {
        cell: "cell".into(),
        file: "cell".into(),
        size: (390, 844),
        model: Value::Null,
        without: None,
        spec: json!({ "assertions": assertions }),
        control: false,
    }
}

fn judged(ours: usize, reference: usize, baseline: usize, must_show: bool, report: Value) -> Row {
    let dir = tempfile::tempdir().expect("folder");
    let drawn = dir.path().join("cell.png");
    fs::write(&drawn, picture(ours)).expect("picture");
    fs::write(dir.path().join("cell.png.json"), report.to_string()).expect("report");
    let shot = Shot {
        reference: picture(reference),
        baseline: picture(baseline),
        dropped: Vec::new(),
    };
    judge(&view(must_show), &drawn, &Ok(shot))
}

fn drawn() -> Value {
    json!({ "unrenderable": [] })
}

#[test]
fn a_cell_passes_up_to_the_limit_of_pixels() {
    assert!(judged(40, 40, 0, true, drawn()).faults.is_empty());
    // A row of pixels next to painted ones: only what is beyond the neighbour counts.
    let far = judged(40, 40 + PIXELS + 2, 0, true, drawn());
    assert_eq!(far.faults.len(), 1, "{far:?}");
    assert!(far.faults[0].starts_with("differs: "), "{far:?}");
}

#[test]
fn an_empty_picture_proves_nothing_where_the_value_shows() {
    let empty = judged(0, 0, 0, true, drawn());
    assert_eq!(empty.faults, ["the reference looks like its baseline"]);
    assert!(judged(0, 0, 0, false, drawn()).faults.is_empty());
}

#[test]
fn what_dui_does_not_draw_fails_even_when_the_pictures_agree() {
    let report = json!({ "unrenderable": [{ "property": "elevation", "reason": "no unit" }] });
    let row = judged(40, 40, 0, true, report);
    assert_eq!(row.faults, [r#"dui does not draw "elevation": "no unit""#]);
    let row = judged(40, 40, 0, true, json!({ "error": "invalid model" }));
    assert_eq!(row.faults, ["dui drew nothing: invalid model"]);
}

#[test]
fn only_the_stage_of_a_picture_counts() {
    let mut pixels = vec![255; 200 * 130 * 4];
    pixels[(119 * 200 + 179) * 4] = 7;
    pixels[(119 * 200 + 180) * 4] = 9;
    let full = image::Image {
        width: 200,
        height: 130,
        channels: 4,
        pixels,
    };
    let stage = corner(&full).expect("stage");
    assert_eq!((stage.width, stage.height), (180, 120));
    assert_eq!(stage.pixels[(119 * 180 + 179) * 4], 7);
    assert!(!stage.pixels.contains(&9));
}

#[test]
fn a_run_fails_on_a_control_it_does_not_see_and_on_a_lost_proof() {
    let row = |control, faults: &[&str]| Row {
        cell: "cell".into(),
        file: "cell.390".into(),
        control,
        pixels: None,
        place: String::new(),
        shown: 1,
        effect: 9,
        without: None,
        faults: faults.iter().map(|&fault| fault.to_owned()).collect(),
    };
    let none = BTreeMap::new();
    assert!(finish(&[row(true, &["differs: 9 pixels"])], &none).is_ok());
    assert!(finish(&[row(true, &[])], &none).is_err());
    // A control that fails for another reason was not compared.
    assert!(finish(&[row(true, &["dui drew nothing: x"])], &none).is_err());
    for name in ["lost", "proven", "visible"] {
        let table = BTreeMap::from([(name, vec![json!({ "cell": "cell", "faults": [] })])]);
        assert!(finish(&[], &table).is_err(), "{name}");
    }
    let table = BTreeMap::from([("gained", vec![json!({ "cell": "cell" })])]);
    assert!(finish(&[], &table).is_ok());
    assert_eq!(outcome(true, false, false), "lost");
    assert_eq!(outcome(false, true, false), "gained");
    assert_eq!(outcome(false, false, true), "same");
    assert_eq!(outcome(false, true, true), "proven");
}

#[test]
fn the_column_has_the_verdict_of_every_listed_cell() {
    let (supported, stored) = (supported(&repo()), stored(&repo()));
    let (supported, stored) = (supported.expect("verdicts"), stored.expect("cells"));
    let known = Known::read().expect("picture-check.json");
    // Each list may only become shorter. A longer one needs a decision.
    assert!(known.failing().count() <= 214);
    assert!(known.normal_line_height.len() <= 14);
    assert!(known.cannot_show.len() <= 2);
    let mut groups = known.failing.iter();
    assert!(groups.all(|group| !group.reason.is_empty() && group.issue > 0));
    let mut proofs = known.cannot_show.values();
    assert!(proofs.all(|proof| !proof.reason.is_empty()));
    for cell in known.names() {
        assert!(stored.contains_key(cell), "{cell} is not stored");
    }
    for cell in known.failing() {
        assert!(!supported.contains(cell), "{cell} fails and has a proof");
    }
    let mut cannot_show = known.cannot_show.keys();
    assert!(cannot_show.all(|cell| supported.contains(cell)));
}

#[test]
fn a_cell_that_shows_nothing_passes_only_when_it_cannot_show() {
    let places = |shown: usize, listed: bool| {
        let proof = json!({ "reason": "why", "file": "file", "test": "test" });
        let known = json!({
            "failing": [], "normalLineHeight": [],
            "cannotShow": if listed { json!({ "cell": proof }) } else { json!({}) },
        });
        let known: Known = serde_json::from_value(known).expect("known");
        let row = judged(40, 40, 40 - shown, false, drawn());
        assert!(row.faults.is_empty(), "{row:?}");
        let table = sorted(&["cell".to_owned()].into(), &known, &[row]);
        table.into_keys().collect::<Vec<_>>()
    };
    assert_eq!(places(0, false), ["lost"]);
    // No more than the limit of the comparison.
    assert_eq!(places(PIXELS, false), ["lost"]);
    assert_eq!(places(0, true), ["same"]);
    assert_eq!(places(40, false), ["same"]);
    assert_eq!(places(40, true), ["same", "visible"]);
}

#[test]
fn a_renderer_that_ignores_the_value_does_not_prove_it() {
    let dir = tempfile::tempdir().expect("folder");
    let drawn_at = dir.path().join("cell.png");
    let shows = |with: usize, without: usize| {
        for (name, dark) in [("cell.png", with), ("cell.without.png", without)] {
            fs::write(dir.path().join(name), picture(dark)).expect("picture");
            let report = dir.path().join(format!("{name}.json"));
            fs::write(report, drawn().to_string()).expect("report");
        }
        let shot = Shot {
            reference: picture(80),
            baseline: picture(0),
            dropped: Vec::new(),
        };
        let view = View {
            without: Some(Value::Null),
            ..view(true)
        };
        judge(&view, &drawn_at, &Ok(shot)).shows()
    };
    assert!(shows(80, 0));
    assert!(!shows(80, 80));
}

#[test]
fn every_cell_has_a_picture_without_its_value() {
    let supported = supported(&repo()).expect("verdicts");
    let stored = stored(&repo()).expect("cells");
    check_inset_baselines(&stored);
    let all = stored.iter().filter(|(cell, _)| supported.contains(*cell));
    let missing: Vec<_> = all
        .filter(|(cell, stored)| stage::without(cell, &stored["model"]).is_none())
        .map(|(cell, _)| cell)
        .collect();
    assert_eq!(missing, Vec::<&String>::new());
}

#[test]
fn the_faintest_change_of_one_pixel_is_seen() {
    let plain = picture(40);
    let mut rgba = image::rgba_pixels(&image::decode(&plain).expect("picture")).expect("pixels");
    rgba[0] = 254;
    let faint = image::encode(180, 120, &rgba).expect("picture");
    let dir = tempfile::tempdir().expect("folder");
    let drawn_at = dir.path().join("cell.png");
    fs::write(&drawn_at, &plain).expect("picture");
    fs::write(dir.path().join("cell.png.json"), drawn().to_string()).expect("report");
    let shot = Shot {
        reference: plain,
        baseline: faint,
        dropped: Vec::new(),
    };
    let row = judge(&view(true), &drawn_at, &Ok(shot));
    assert_eq!((row.shown, row.faults.len()), (1, 0), "{row:?}");
}

#[test]
fn a_cell_that_cannot_show_needs_its_test() {
    let mut known = Known::read().expect("picture-check.json");
    assert_eq!(known.without_test(&repo()), Vec::<String>::new());
    let proofs = json!({ "role.list": {
        "reason": "why", "file": "crates/dui-layout/src/engine/tests/flex_layout.rs", "test": "no_such_test",
    }});
    known.cannot_show = serde_json::from_value(proofs).expect("proof");
    assert_eq!(known.without_test(&repo()).len(), 1);
}

#[test]
fn both_sides_leave_the_line_height_to_the_font_when_asked() {
    assert_eq!(page::page("", false).matches("line-height:24px").count(), 2);
    assert_eq!(
        page::page("", true).matches("line-height:normal").count(),
        2
    );
    let stored = stored(&repo()).expect("cells");
    let (cell, value) = stored.first_key_value().expect("cell");
    let mut view = View::of(cell, value).expect("views").remove(0);
    let has_height = |view: &View| {
        let model = stage::model(view, &view.model).expect("model");
        let style = model["components"][0]["root"]["style"].clone();
        let mut style = style.as_array().expect("style").iter();
        style.any(|one| one["property"] == "lineHeight")
    };
    assert!(has_height(&view));
    view.spec["normalLines"] = json!(true);
    assert!(!has_height(&view));
}

#[test]
fn every_action_of_the_stored_cells_can_be_played() {
    let stored = stored(&repo()).expect("cells");
    let mut played = 0;
    for (cell, stored) in &stored {
        for view in View::of(cell, stored).expect("views") {
            if view.spec["actions"]
                .as_array()
                .is_some_and(|all| !all.is_empty())
            {
                let staged = stage::model(&view, &view.model)
                    .unwrap_or_else(|error| panic!("{cell}: {error}"));
                assert_ne!(staged["components"], view.model["components"]);
                played += 1;
            }
        }
    }
    assert!(played >= 24, "{played}");
    assert_eq!(controls::views(&stored).expect("controls").len(), 12);
}

#[test]
fn a_motion_stops_at_its_time_and_a_pointer_rests_on_its_element() {
    let stored = stored(&repo()).expect("cells");
    let text = |cell: &str| {
        let views = View::of(cell, &stored[cell]).expect("views");
        stage::model(&views[0], &views[0].model).expect("model")["components"].to_string()
    };
    // Between 20px and 100px, `ease` is at 84.19px after half of its time.
    assert!(text("motion.easing.ease").contains("84.19"), "ease");
    assert!(
        text("motion.trigger.state").contains(r#""value":60"#),
        "state"
    );
    assert!(!text("when.interaction").contains("hover"), "hover");
}

#[test]
fn declarations_end_only_at_their_own_semicolon() {
    let style = r#"width: 1px; background: url("a;b:c") ; content: 'x\';y'; color: red !important;; --a: {b;c}"#;
    let expected = [
        ("width", "1px"),
        ("background", r#"url("a;b:c")"#),
        ("content", r"'x\';y'"),
        ("color", "red"),
        ("--a", "{b;c}"),
    ];
    assert_eq!(page::declarations(style), expected);
}

#[test]
fn only_the_family_serif_is_replaced() {
    assert_eq!(
        stage::with_serif("Missing, serif"),
        "Missing, Liberation Serif"
    );
    assert_eq!(stage::with_serif("sans-serif"), "sans-serif");

    let mut style = json!([{"property": "fontFamily", "value": {
        "kind": "token",
        "token": "font",
        "resolved": {"kind": "keyword", "value": "serif"},
    }}]);
    stage::named_fonts(&mut style);
    assert_eq!(style[0]["value"]["resolved"]["value"], "Liberation Serif");
}

fn check_inset_baselines(stored: &BTreeMap<String, Value>) {
    for (edge, opposite) in [("Start", "End"), ("End", "Start")] {
        let property = format!("textDecorationInset{edge}");
        let cell = format!("style.{property}=auto");
        let plain = stage::without(&cell, &stored[&cell]["model"]).expect("inset contrast");
        let styles = plain["components"][0]["root"]["children"][0]["style"]
            .as_array()
            .expect("target style");
        for (name, pixels) in [
            (&property, 16),
            (&format!("textDecorationInset{opposite}"), 0),
        ] {
            let entry = styles
                .iter()
                .rev()
                .find(|item| item["property"] == name.as_str())
                .expect("inset edge");
            assert_eq!(
                entry["value"],
                json!({"kind":"length","value":pixels,"unit":"px"})
            );
        }
    }
}
