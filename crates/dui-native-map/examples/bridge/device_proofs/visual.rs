//! SDK measurement controls for colors and other appearance-dependent values.
use super::*;
fn case(name: &str, rule: &V, value: V, near: V) -> V {
    json!(["visual", [name, rule, value, near, "dark"]])
}
fn painted(v: V) -> V {
    json!({"last":[{"path":"text","value":v}]})
}
#[test]
fn disabled_and_highlighted_labels_use_only_observed_colors() {
    let disabled = |value| {
        case(
            "disabledText",
            &json!({"scheme":"scheme","gives":"text","colors":{"light":[0,0,0,66],"dark":[255,255,255,64]}}),
            json!(value),
            V::Null,
        )
    };
    let marked = |value, near| {
        case(
            "highlightedText",
            &json!({"color":"highlightedTextColor","gives":"text"}),
            json!(value),
            near,
        )
    };
    let color = json!([1, 2, 3, 255]);
    let rows = run(vec![
        disabled(false),
        disabled(true),
        marked(true, color.clone()),
        marked(true, json!({"$undefined":true})),
        marked(false, color.clone()),
    ]);
    assert_eq!(rows[0]["result"], painted(json!([255, 255, 255, 64])));
    assert_eq!(rows[0]["calls"], json!(["scheme"]));
    assert_eq!(rows[2]["result"], painted(color));
    for i in [1, 3, 4] {
        assert_eq!(rows[i], json!({"result":{},"calls":[]}))
    }
}
#[test]
fn shadows_and_unknown_button_styles() {
    let shadow = |value| {
        case(
            "viewShadow",
            &json!({"usual":[0,0,0,85],"gives":"shadow"}),
            value,
            V::Null,
        )
    };
    let rows = run(vec![
        shadow(json!({"shadowBlurRadius":6,"shadowOffset":{"width":2,"height":-3}})),
        shadow(V::Null),
        case(
            "barButtonFont",
            &json!({"weights":{"plain":"medium"},"size":17,"gives":"font"}),
            json!("loud"),
            V::Null,
        ),
    ]);
    let value = &rows[0]["result"]["gives"][0]["value"];
    assert_eq!(value["color"], json!({"value":[0,0,0,85]}));
    for (k, v) in [("radius", 6), ("x", 2), ("y", 3)] {
        assert_eq!(value[k], json!({"value":v,"unit":"dp"}))
    }
    assert_eq!(rows[1]["result"], json!({}));
    assert_eq!(
        rows[2]["error"],
        "The style loud of a bar button is not known"
    );
}
#[test]
fn measured_channels_transformers_and_missing_colors() {
    let rule = json!({"color":"color","scheme":"scheme","gives":"text","colors":{"light":[60,60,67,153],"dark":[235,235,245,153]}});
    let read = |value| case("transformedColor", &rule, value, json!({"$undefined":true}));
    let rows = run(vec![
        json!(["grayOf", [[51, 102, 204, 128]]]),
        json!(["grayOf", [[255, 0, 0, 255]]]),
        json!(["grayOf", [[0, 255, 0, 255]]]),
        json!(["grayOf", [[0, 0, 255, 255]]]),
        case(
            "transformedColor",
            &rule,
            json!(".grayscale"),
            json!([51, 102, 204, 255]),
        ),
        read(json!(".monochromeTint")),
        read(json!([1, 2, 3, 255])),
        read(json!(".preferredTint")),
        read(V::Null),
        read(json!(".own")),
        read(json!(".grayscale")),
    ]);
    for (row, (v, alpha)) in rows
        .iter()
        .zip([(167, 128), (127, 255), (220, 255), (76, 255)])
    {
        assert_eq!(*row, json!([v, v, v, alpha]))
    }
    assert_eq!(rows[4]["result"], painted(json!([167, 167, 167, 255])));
    assert_eq!(rows[4]["calls"], json!(["color"]));
    assert_eq!(rows[5]["result"], painted(json!([235, 235, 245, 153])));
    assert_eq!(rows[5]["calls"], json!(["scheme"]));
    assert_eq!(rows[6]["result"], painted(json!([1, 2, 3, 255])));
    for i in [7, 8] {
        assert_eq!(rows[i]["result"], json!({}))
    }
    assert_eq!(
        rows[9]["error"],
        "What the color transformer own of the application returns"
    );
    assert_eq!(
        rows[10]["error"],
        "The color before its transformer is no color of its own"
    );
}
