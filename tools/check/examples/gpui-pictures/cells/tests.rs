use super::{
    PIXELS, Row, Shot, View, controls, corner, finish, image, judge, outcome, page, stage, stored,
    supported, undecided,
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

fn judged(ours: usize, reference: usize, baseline: usize, must_show: bool, report: Value) -> Row {
    let dir = tempfile::tempdir().expect("folder");
    let drawn = dir.path().join("cell.png");
    fs::write(&drawn, picture(ours)).expect("picture");
    fs::write(dir.path().join("cell.png.json"), report.to_string()).expect("report");
    let assertions = if must_show {
        json!([{ "type": "regionEqual" }, { "type": "regionsDiffer" }])
    } else {
        json!([{ "type": "regionEqual" }])
    };
    let view = View {
        cell: "cell".into(),
        file: "cell".into(),
        size: (390, 844),
        model: Value::Null,
        spec: json!({ "assertions": assertions }),
        control: false,
    };
    let shot = Shot {
        reference: picture(reference),
        baseline: picture(baseline),
        dropped: Vec::new(),
    };
    judge(&view, &drawn, &Ok(shot))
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
        faults: faults.iter().map(|&fault| fault.to_owned()).collect(),
    };
    let none = BTreeMap::new();
    assert!(finish(&[row(true, &["differs: 9 pixels"])], &none).is_ok());
    assert!(finish(&[row(true, &[])], &none).is_err());
    // A control that fails for another reason was not compared.
    assert!(finish(&[row(true, &["dui drew nothing: x"])], &none).is_err());
    for name in ["lost", "decided"] {
        let table = BTreeMap::from([(name, vec![json!({ "cell": "cell", "faults": [] })])]);
        assert!(finish(&[], &table).is_err(), "{name}");
    }
    let table = BTreeMap::from([("gained", vec![json!({ "cell": "cell" })])]);
    assert!(finish(&[], &table).is_ok());
    assert_eq!(outcome(true, false, false), "lost");
    assert_eq!(outcome(false, true, false), "gained");
    assert_eq!(outcome(true, false, true), "undecided");
    assert_eq!(outcome(true, true, true), "decided");
}

#[test]
fn the_undecided_cells_are_five_supported_ones_with_a_reason() {
    let supported = supported(&repo()).expect("verdicts");
    let undecided = undecided().expect("cells");
    assert_eq!(undecided.len(), 5, "a new exception needs a decision");
    for (cell, reason) in undecided {
        assert!(supported.contains(&cell) && !reason.is_empty(), "{cell}");
    }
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
                let staged = stage::model(&view).unwrap_or_else(|error| panic!("{cell}: {error}"));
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
        stage::model(&views[0]).expect("model")["components"].to_string()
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
}
