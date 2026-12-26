use super::*;
use serde_json::{Value, json};

mod placement;

fn run(operation: &str, input: Value) -> Value {
    let action: Action =
        serde_json::from_value(json!({"display":operation})).expect("display operation");
    action
        .read(&serde_json::from_value(input).expect("measurements"))
        .to_json()
}

#[test]
fn only_the_last_limit_for_the_current_orientation_counts() {
    let mut input = json!({"gives":"min","display":{"width":300,"height":600},
        "read":[{"path":"widthMinor","value":22},{"path":"widthMajor","value":"bad"},
                {"path":"widthMinor","unit":"percent","value":75}]});
    assert_eq!(
        run("leastWidth", input.clone()),
        json!([{"path":"min","value":225,"unit":"dp","on":"window"}])
    );
    input["display"]["height"] = json!(300);
    assert_eq!(
        run("leastWidth", input.clone())["error"],
        "widthMajor is not one number"
    );
    input["read"] = json!([{"path":"widthMinor","value":7}]);
    assert!(run("leastWidth", input.clone()).is_null());
    input["display"]["height"] = Value::Null;
    assert_eq!(
        run("leastWidth", input)["error"],
        "height is not one number"
    );
}

#[test]
fn a_nonfloating_window_resets_both_axes_without_adding_gravity() {
    let input = |flag| json!({"floating":flag,"gives":{"width":"w","height":"h","place":"where"}});
    let open = run("floating", input(true));
    assert_eq!(open[0]["value"], "wrap_content");
    assert_eq!(
        open[2],
        json!({"path":"where","value":"center","on":"window","container":{"tag":"FrameLayout"}})
    );
    assert_eq!(
        run("floating", input(false)),
        json!([
      {"path":"w","value":"match_parent","on":"window"},{"path":"h","value":"match_parent","on":"window"}])
    );
}

#[test]
fn orientation_overrides_both_ratios_and_conflicting_bounds_apply_in_order() {
    let mut input = json!({"display":{"width":400,"height":800},"gives":{"width":"w","height":"h"},"most":1.5,"least":2});
    let bounds = run("windowInDisplay", input.clone());
    assert_eq!(bounds[0]["value"], 300);
    assert_eq!(bounds[1]["value"], 600);
    input["orientation"] = json!("reverseLandscape");
    let rotated = run("windowInDisplay", input.clone());
    assert_eq!(rotated[0]["value"], 400);
    assert_eq!(rotated[1]["value"], 200);
    for mode in ["sensorPortrait", "unknown", "undefined"] {
        input["orientation"] = json!(mode);
        assert!(run("windowInDisplay", input.clone()).is_null());
    }
}

#[test]
fn free_windows_keep_declaration_order_and_the_percent_axis() {
    assert!(run("freeWindow", json!({"enabled":false})).is_null());
    let input = json!({"enabled":true,"gives":{"width":"w","height":"h"},"display":{"width":300,"height":800},
        "read":[{"path":"defaultHeight","unit":"percent","value":25},
                {"path":"defaultWidth","value":{"value":34}},{"path":"defaultWidth","unit":"percent","value":50}]});
    assert_eq!(
        run("freeWindow", input),
        json!([
      {"path":"h","value":200,"unit":"dp","on":"window"},
      {"path":"w","value":34,"unit":"dp","on":"window"},
      {"path":"w","value":150,"unit":"dp","on":"window"}])
    );
}

#[test]
fn cell_counts_read_only_the_requested_measurement() {
    let mut input =
        json!({"cell":{"width":73},"targetCellWidth":3,"gives":{"width":"w","height":"h"}});
    assert_eq!(
        run("launcherCells", input.clone()),
        json!([{"path":"w","unit":"dp","value":219}])
    );
    input["targetCellHeight"] = json!(2);
    assert_eq!(
        run("launcherCells", input.clone())["error"],
        "height is not one number"
    );
    input["targetCellHeight"] = Value::Null;
    assert_eq!(
        run("launcherCells", input)["error"],
        "targetCellHeight is not one number"
    );
}

#[test]
fn cutouts_exclude_covered_edges_and_rotate_the_short_pair() {
    let mut input = json!({"mode":"default","gives":"pad","display":{"width":400,"height":800},
       "cut":{"top":20,"left":4,"right":0},"bars":{"top":20,"right":"ignored"}});
    let left = json!([{"path":"padLeft","value":4,"unit":"dp","on":"behindWindow"}]);
    assert_eq!(run("cutout", input.clone()), left);
    input["bars"]["left"] = Value::Null;
    assert_eq!(
        run("cutout", input.clone())["error"],
        "left is not one number"
    );
    input["mode"] = json!("shortEdges");
    assert_eq!(run("cutout", input.clone()), left);
    input["display"] = json!({"width":800,"height":400});
    assert_eq!(run("cutout", input.clone())[0]["path"], "padTop");
    input["mode"] = json!("never");
    assert_eq!(
        run("cutout", input).as_array().expect("kept edges").len(),
        2
    );
    assert!(run("cutout", json!({"mode":"always"})).is_null());
}

#[test]
fn edge_to_edge_opt_out_writes_zero_and_only_the_vertical_edges() {
    assert!(run("betweenBars", json!({"enabled":false})).is_null());
    assert_eq!(
        run(
            "betweenBars",
            json!({"enabled":true,"gives":"pad","bars":{"left":9,"bottom":{"value":4}}})
        ),
        json!([{"path":"padTop","value":0,"unit":"dp","on":"window"},{"path":"padBottom","value":4,"unit":"dp","on":"window"}])
    );
}

#[test]
fn exceptional_results_do_not_serialize_as_missing_lengths() {
    for value in ["Infinity", "-Infinity", "NaN"] {
        let input = json!({"read":[{"path":"widthMinor","unit":"percent","value":value}],
            "display":{"width":300,"height":800},"gives":"w"});
        assert_eq!(run("leastWidth", input)[0]["value"]["$dimension"], value);
    }
    let overflow = json!({"targetCellWidth":2,"cell":{"width":1e308},"gives":{"width":"w"}});
    assert_eq!(
        run("launcherCells", overflow)[0]["value"]["$dimension"],
        "Infinity"
    );
    let invalid = json!({"read":[{"path":"widthMinor","value":null}],"display":{"width":300,"height":800},"gives":"w"});
    assert_eq!(
        run("leastWidth", invalid)["error"],
        "widthMinor is not one number"
    );
}
