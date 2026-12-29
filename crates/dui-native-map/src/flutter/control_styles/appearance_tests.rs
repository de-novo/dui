use super::{F, Styles, control_styles};
use serde_json::{Value, json};

fn fact(path: &str, value: Value) -> Value {
    json!({"platform":"Flutter","path":path,"value":value})
}

fn select(kind: &str, class: &str, facts: Vec<Value>, given: &[&str]) -> Styles {
    let node: F =
        serde_json::from_value(json!({"kind":kind,"type":class,"facts":facts,"given":given}))
            .expect("control");
    control_styles(&node).expect("resolved widget members")
}

#[test]
fn concrete_slider_shapes_preserve_units_and_the_state_specific_thumb() {
    for (kind, class, key, thumb) in [
        (
            "slider",
            "material.Slider",
            "thumbShape",
            "material.RoundSliderThumbShape",
        ),
        (
            "range-slider",
            "material.RangeSlider",
            "rangeThumbShape",
            "material.RoundRangeSliderThumbShape",
        ),
    ] {
        for n in [0., 7.5, 18.] {
            let shape = json!({"type":thumb,"arguments":{"enabledThumbRadius":{"value":n,"unit":"dp"},"disabledThumbRadius":3,"pressedElevation":2}});
            let data = fact("material.SliderTheme.data", json!({(key):{"value":shape}}));
            let got = select(kind, class, vec![data], &[]);
            assert_eq!(
                got.arguments[key]["arguments"]["enabledThumbRadius"].as_f64(),
                Some(n)
            );
            assert_eq!(got.facts.len(), 2);
            for (field, value) in [("disabledThumbRadius", 3.), ("pressedElevation", 2.)] {
                let p = got
                    .facts
                    .iter()
                    .find(|p| p.path == format!("{thumb}.{field}"))
                    .expect("separate state");
                assert_eq!(p.index, 0);
                assert_eq!(p.replacement, Some(json!({"value":value,"unit":"dp"})));
            }
        }
    }
}

#[test]
fn a_wrong_shape_never_supplies_a_radius_or_an_enum() {
    for v in [
        json!({"type":"app.RoundSliderThumbShape","arguments":{"enabledThumbRadius":2}}),
        json!({"type":"material.RoundRangeSliderThumbShape","arguments":{"enabledThumbRadius":2}}),
        json!({"type":"material.RoundSliderThumbShape","arguments":{"elevation":-1}}),
        json!({"type":"material.RoundSliderThumbShape","arguments":{"enabledThumbRadius":{"value":2,"unit":"px"}}}),
        json!("SliderComponentShape.noOverlay"),
    ] {
        let got = select(
            "slider",
            "material.Slider",
            vec![fact("material.SliderThemeData.thumbShape", v)],
            &[],
        );
        assert!(got.arguments.is_empty());
        assert_eq!(got.facts.len(), 1);
        assert!(got.facts[0].problem.is_some());
    }
    let theme = fact(
        "material.ThemeData.sliderTheme",
        json!({"year2023":{"value":false}}),
    );
    let empty = fact("material.SliderTheme.data", json!({}));
    let got = select("slider", "material.Slider", vec![empty, theme.clone()], &[]);
    assert!(got.arguments.is_empty());
    let own = select("slider", "material.Slider", vec![theme], &["year2023"]);
    assert!(own.arguments.is_empty());
}

#[test]
fn tinted_and_filled_buttons_choose_different_theme_members_independent_of_order() {
    let primary = fact(
        "cupertino.CupertinoThemeData.primaryColor",
        json!([1, 2, 3, 40]),
    );
    let contrast = fact(
        "cupertino.CupertinoThemeData.primaryContrastingColor",
        json!([4, 5, 6, 255]),
    );
    for (name, opacity) in [("light", 31), ("dark", 66)] {
        let brightness = fact(
            "cupertino.NoDefaultCupertinoThemeData.brightness",
            json!(name),
        );
        let got = select(
            "button",
            "cupertino.CupertinoButton.tinted",
            vec![contrast.clone(), brightness, primary.clone()],
            &["onPressed"],
        );
        assert_eq!(got.facts.len(), 2);
        let fill = got
            .facts
            .iter()
            .find(|p| p.path == "cupertino.CupertinoButton.color")
            .expect("tint");
        assert_eq!(fill.replacement, Some(json!({"value":[1,2,3,opacity]})));
        assert!(got.facts.iter().all(|p| p.index == 2));
    }
    let got = select(
        "button",
        "cupertino.CupertinoButton.filled",
        vec![contrast, primary],
        &["onLongPress"],
    );
    assert_eq!(
        got.facts[0].path,
        "cupertino.CupertinoButton.foregroundColor"
    );
    assert_eq!(got.facts[0].index, 0);
    assert_eq!(got.facts[1].index, 1);
    let missing = select(
        "button",
        "cupertino.CupertinoButton.tinted",
        vec![fact(
            "cupertino.CupertinoButton.color",
            json!([1, 2, 3, 255]),
        )],
        &["onPressed"],
    );
    assert!(missing.facts[0].problem.is_some());
}

#[test]
fn small_action_text_does_not_leak_a_color_or_use_the_other_action_style() {
    let theme = fact(
        "cupertino.CupertinoTheme.data",
        json!({"textTheme":{"value":{
            "actionTextStyle":{"value":{"fontSize":{"value":22,"unit":"dp"}}},
            "actionSmallTextStyle":{"value":{"fontSize":{"value":13,"unit":"dp"},"color":{"value":[1,2,3,255]}}}
        }}}),
    );
    let small = fact(
        "cupertino.CupertinoButton.sizeStyle",
        json!("CupertinoButtonSize.small"),
    );
    let got = select(
        "button",
        "cupertino.CupertinoButton",
        vec![small, theme],
        &[],
    );
    assert_eq!(got.arguments["sizeStyle"], "CupertinoButtonSize.small");
    assert_eq!(got.facts.len(), 1);
    assert_eq!(got.facts[0].index, 1);
    assert_eq!(got.facts[0].without, Some("color"));
    assert_eq!(got.facts[0].keys, ["textTheme", "actionSmallTextStyle"]);
}

#[test]
fn state_borders_need_a_matching_side_and_preserve_the_four_corners() {
    let border = json!({"type":"material.OutlineInputBorder","arguments":{
        "borderSide":{"type":"painting.BorderSide","arguments":{"color":[8,7,6,255],"width":2}},
        "borderRadius":{"type":"painting.BorderRadius.only","arguments":{
            "topLeft":{"type":"dart:ui.Radius.circular","arguments":{"radius":8}}
        }}
    }});
    let input = |value| {
        select(
            "text-field",
            "material.TextField",
            vec![fact(
                "material.InputDecorationThemeData.focusedBorder",
                value,
            )],
            &[],
        )
    };
    let got = input(border.clone());
    let value = &got.facts[0].replacement.as_ref().expect("model side")["value"];
    assert_eq!(value["topLeft.x"]["value"].as_f64(), Some(8.));
    assert_eq!(value["bottomLeft.y"]["value"].as_f64(), Some(0.));
    assert_eq!(value["borderSide.width"]["unit"], "dp");
    assert_eq!(
        got.facts[0].path,
        "material.InputDecorationThemeData.focusedBorder"
    );
    let mut wrong = border;
    wrong["arguments"]["borderSide"]["type"] = json!("app.BorderSide");
    assert!(input(wrong).facts[0].problem.is_some());
}

#[test]
fn nearest_cupertino_theme_applies_before_member_selection_in_either_order() {
    let app = fact(
        "cupertino.CupertinoApp.theme",
        json!({"primaryContrastingColor":{"value":[1,2,3,255]}}),
    );
    let near = fact(
        "cupertino.CupertinoTheme.data",
        json!({"primaryContrastingColor":{"value":[9,8,7,255]}}),
    );
    for (facts, index) in [
        (vec![near.clone(), app.clone()], 0),
        (vec![app.clone(), near], 1),
    ] {
        let selected = select(
            "button",
            "cupertino.CupertinoButton.filled",
            facts,
            &["onPressed"],
        );
        assert_eq!(selected.facts.len(), 1);
        assert_eq!(selected.facts[0].index, index);
        assert_eq!(selected.facts[0].keys, ["primaryContrastingColor"]);
    }
    let empty = fact("cupertino.CupertinoTheme.data", json!({}));
    assert!(
        select(
            "button",
            "cupertino.CupertinoButton.filled",
            vec![empty, app],
            &["onPressed"]
        )
        .facts
        .is_empty()
    );
}
