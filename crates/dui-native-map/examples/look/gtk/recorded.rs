//! Verify the geometry formulas against both sets of original measurements.
//! The CLI comparisons additionally exercise the full Wasm object boundary.
use super::{font_marks, grid_gap, tree_offsets};
use serde_json::Value;
fn number(value: &Value) -> f64 {
    value.as_f64().expect("numeric observation")
}
fn verify(data: &str, table: &str) {
    let data: Value = serde_json::from_str(data).expect("measured GTK cases");
    let table: Value = serde_json::from_str(table).expect("recorded GTK look");
    let cases = &data["cases"];
    let controls = &table["controls"];
    let nodes = |case: &str, name: &str| {
        cases[case]["parts"]["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .filter(|p| p["name"] == name)
            .map(|p| &p["frame"])
            .collect::<Vec<_>>()
    };
    let light = |id: &str| &cases[id]["scenes"]["light"]["measured"];
    let buttons = nodes("number-field", "button");
    let width = number(&buttons[0]["width"]);
    assert_eq!(
        super::check_steps(number(&buttons[0]["x"]), number(&buttons[1]["x"]), width),
        Ok(())
    );
    let steps = controls["number-field"]["root"]["parts"]
        .as_array()
        .expect("spin parts")
        .iter()
        .find(|p| p["name"] == "buttons")
        .expect("step buttons");
    assert_eq!(width, number(&steps["parts"][0]["style"]["width"]));
    let inset = number(&nodes("slider-marks", "indicator")[0]["x"])
        - number(&nodes("slider-marks", "trough")[0]["x"]);
    let half = number(&nodes("slider", "slider")[0]["width"]) / 2.;
    let track = controls["slider"]["root"]["parts"]
        .as_array()
        .expect("slider parts")
        .iter()
        .find(|p| p["name"] == "area")
        .expect("horizontal area");
    let left = &track["parts"][3]["style"]["left"];
    assert_eq!(
        super::slider_offset(inset, half),
        (number(&left["by"]), number(&left["plus"]))
    );
    if table["look"] == "gtk" {
        let area = number(&light("radio-button-checked")["mark"]["area"]);
        let dot = &controls["radio-button"]["root"]["parts"][0]["parts"][0]["style"];
        assert_eq!(super::radio_diameter(area), number(&dot["square"]));
    }
    let plain = &light("tree")["numbers"];
    let moved = &light("tree-expander-second")["numbers"];
    let width = number(&moved[0]["x"]) + number(&moved[0]["width"])
        - number(&plain[0]["x"])
        - number(&plain[0]["width"]);
    let (width, indent) = tree_offsets(width, number(&moved[1]["x"]) - number(&plain[1]["x"]));
    let place = &controls["tree-item"]["root"]["parts"][0]["parts"][0]["parts"][0]["style"];
    assert_eq!(width, number(&place["width"]));
    assert_eq!(indent, number(&place["marginStart"]["by"]));
    let icons = &light("grid-list-icons-text")["cell"];
    let cells = nodes("grid-list-view", "child");
    let gap = grid_gap(
        number(&icons["x"]),
        number(&icons["y"]),
        number(&icons["width"]),
        number(&cells[2]["y"]),
        number(&cells[0]["height"]),
    )
    .expect("contiguous rows");
    let style = &controls["grid-list"]["root"]["parts"][0]["when"][0]["style"];
    assert_eq!(gap, number(&style["gap"]));
    assert_eq!(gap, number(&style["padding"]));
    let xs = nodes("font-picker", "mark")
        .iter()
        .map(|p| number(&p["x"]))
        .collect::<Vec<_>>();
    let (by, plus, marks) = font_marks(&xs);
    let scale =
        &controls["font-picker"]["root"]["parts"][1]["parts"][3]["parts"][1]["use"]["numbers"];
    assert_eq!(by, number(&scale["value"]["by"]));
    assert_eq!(plus, number(&scale["value"]["plus"]));
    assert!(!marks.is_empty());
    for (index, share) in marks.iter().enumerate() {
        assert_eq!(*share, number(&scale[format!("mark-after-{}", index + 1)]))
    }
}
#[test]
fn adwaita_geometry() {
    verify(
        include_str!("../../../../../rules/controls/measured/gtk.v1.json"),
        include_str!("../../../../../rules/controls/adwaita.v1.json"),
    )
}
#[test]
fn gtk_geometry() {
    verify(
        include_str!("../../../../../rules/controls/measured/gtk-default.v1.json"),
        include_str!("../../../../../rules/controls/gtk.v1.json"),
    )
}
