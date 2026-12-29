use super::*;
use serde_json::{Value, json};

fn plan(name: &str, input: Value) -> Value {
    let action: Action = serde_json::from_value(json!({"part":{"write":name}})).expect("part rule");
    action
        .read(&serde_json::from_value(input).expect("observations"))
        .expect("part response")
        .to_json()
}

#[test]
fn theme_scope_matches_descendants_but_not_a_similar_name() {
    for (on, inside) in [
        ("popup", true),
        ("popup/button", true),
        ("popupMenu", false),
        ("button", false),
    ] {
        assert_eq!(plan("themeScope", json!({"scope":"popup","on":on})), inside);
    }
    assert_eq!(
        plan("themeLink", json!("R.attr.colorPrimary")),
        json!({"key":"colorPrimary"})
    );
    assert_eq!(
        plan("themeLink", json!("other.R.attr.colorPrimary")),
        json!({})
    );
}

#[test]
fn picture_bounds_clip_in_pixels_and_scale_before_positioning() {
    assert_eq!(
        plan("ratioOfPicture", json!({"width":4,"height":3}))[0]["model"],
        json!({"property":"aspectRatio","value":{"kind":"number","value":1.333333}})
    );
    assert_eq!(
        plan("ratioOfPicture", json!({"width":4,"height":0}))[0]["model"]["value"]["value"],
        "Infinity"
    );
    let clip = plan(
        "clippedByLevel",
        json!({"level":5000,"bounds":{"width":5,"height":2},"gravity":"center","axes":"horizontal"}),
    );
    let inset = &clip[0]["model"]["value"]["clips"][0]["shape"]["inset"];
    assert_eq!(inset["left"], json!({"value":1.25,"unit":"px"}));
    assert_eq!(inset["right"], inset["left"]);
    let scaled = plan(
        "scaledByLevel",
        json!({"bounds":{"width":13,"height":8},"least":{"width":2,"height":0},
        "gravity":"right|bottom","level":5000,"width":{"percent":100},"height":0.5}),
    );
    assert_eq!(
        scaled[0],
        json!({"path":"R.attr.layout_x","value":5,"on":"drawable","unit":"dp"})
    );
    assert_eq!(scaled[1]["value"], 2);
    assert_eq!(scaled[2]["value"], 8);
    assert_eq!(scaled[3]["value"], 6);
}

#[test]
fn state_edges_keep_the_name_only_for_variable_non_default_rows() {
    let mut v = json!({"variable":true,"states":[{"left":3,"top":7},{"left":5}],"names":["default","pressed"]});
    let rows = plan("statePadding", v.clone());
    assert_eq!(
        rows[0],
        json!({"direction":"ltr","path":"R.attr.paddingLeft","unit":"dp","value":3})
    );
    assert_eq!(rows[4]["state"], "pressed");
    v["variable"] = json!(false);
    let merged = plan("statePadding", v.clone());
    assert_eq!(merged.as_array().expect("four edges").len(), 4);
    assert_eq!(merged[0]["value"], 5);
    assert_eq!(merged[1]["value"], 7);
    let child = plan("opticalBounds", json!({"states":[{"right":4}]}));
    assert_eq!(
        child[2],
        json!({"direction":"ltr","on":"child","path":"R.attr.layout_marginRight","unit":"dp","value":-4})
    );
    v["states"][1]["left"] = json!("wrong");
    assert_eq!(plan("statePadding", v)["error"], "left is not one number");
    assert_eq!(
        plan("opticalBounds", json!({"states":[{"top":null}]}))["error"],
        "Top is not one number"
    );
}

#[test]
fn animator_and_outline_keep_input_indices_and_replace_only_named_shadows() {
    let writes = plan(
        "stateAnimator",
        json!({"fields":[{"key":"translationZ","numeric":true,"state":true},
        {"key":"translationZ","numeric":false}],"properties":{"translationZ":"elevation"}}),
    );
    assert_eq!(
        writes,
        json!([{"path":"R.attr.elevation","source":0,"useState":true,"unit":"dp"},
        {"path":"R.attr.elevation","source":1}])
    );
    let none = plan(
        "outline",
        json!({"provider":"none","gives":"height","shadows":["height","z"]}),
    );
    assert_eq!(
        none,
        json!({"facts":[{"path":"height","unit":"dp","value":0}],"drop":["height","z"]})
    );
    assert!(plan("outline", json!({"provider":"bounds","corners":true}))["error"].is_string());
    assert_eq!(
        plan("outline", json!({"provider":"background","corners":true})),
        json!({})
    );
}

#[test]
fn child_popup_and_action_bar_target_only_their_parts() {
    let clip = plan("clippedChildren", json!({}));
    assert_eq!(clip[0]["on"], "child");
    assert_eq!(
        clip[0]["model"]["value"]["clips"][0]["shape"]["inset"]["top"],
        json!({"value":0,"unit":"dp"})
    );
    assert_eq!(plan("clippedChildren", json!({"clip":false})), json!({}));
    let popup = plan(
        "otherAnchor",
        json!({"left":4,"x":7,"bottom":21,"y":2,"right":14}),
    );
    assert_eq!(
        popup[0],
        json!({"path":"R.attr.layout_x","on":"popup","value":-3,"unit":"dp"})
    );
    assert_eq!(popup[1]["value"], 19);
    assert_eq!(popup[2]["value"], 10);
    let parts = plan(
        "barParts",
        json!({"parts":{"home":"icon","title":"label"},"flags":"home | subtitle","gives":"v"}),
    );
    assert_eq!(
        parts,
        json!([{"path":"v","value":"visible","on":"icon"},{"path":"v","value":"gone","on":"label"}])
    );
    assert_eq!(
        plan("iconSpace", json!({"reserved":true,"gives":"v"}))[0]["value"],
        "invisible"
    );
    assert_eq!(
        plan("selectorOrder", json!({"top":false}))[0]["model"]["value"]["value"],
        -1
    );
}

#[test]
fn fast_scrolling_clamps_text_and_writes_both_track_ends() {
    assert_eq!(
        plan("fadingBars", json!({"scrolling":true,"gives":"bars"})),
        json!({})
    );
    assert_eq!(
        plan("fadingBars", json!({"hasBars":true,"gives":"bars"}))["drop"],
        json!(["bars"])
    );
    let fast = |long| plan("fastScroll", json!({"long":long,"always":true,"gives":"v"}));
    assert_eq!(fast(false)[0]["value"], "gone");
    assert_eq!(fast(true)[0]["value"], "visible");
    let text = |position| {
        plan(
            "fastScrollText",
            json!({"list":60,"height":20,"middle":90,"position":position,"gives":"y"}),
        )
    };
    assert_eq!(
        text("aboveThumb")[0],
        json!({"on":"fastScroll/text","value":40,"path":"y","unit":"dp"})
    );
    assert!(text("below")["error"].is_string());
    let track = plan(
        "fastScrollTrack",
        json!({"gives":["top","bottom"],"height":11}),
    );
    assert_eq!(track[0]["value"], 5.5);
    assert_eq!(track[1]["on"], "fastScroll/track");
    assert_eq!(track[1]["path"], "bottom");
}

mod details;
