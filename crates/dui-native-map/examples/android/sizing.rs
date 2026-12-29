//! Text sizes in device pixels, with the density as a supplied fact.
use super::*;

/// `textSizing` writes into the declarations it is given.
fn sizing(style: V, rest: V) -> V {
    let mut args = vec![json!({"$reply": [0]})];
    args.extend(list(&rest).iter().cloned());
    batch(vec![
        json!(["held", [style]]),
        json!(["scripts/platforms/android-sizing.mts#textSizing", args]),
    ])
    .remove(0)
}

fn placement(value: &str) -> V {
    json!({"property": "glyphPlacement", "value": {"kind": "keyword", "value": value}, "from": "uniform"})
}

#[test]
fn the_density_is_a_supplied_fact_and_never_a_guessed_scale() {
    let mode = json!({
        "property": "textFit", "value": {"kind": "keyword", "value": "grow-shrink"}, "from": "uniform"
    });
    let attributes = json!({"autoSizeTextType": "uniform"});
    let apply = |density: V, extra: V, tag: &str| {
        let given = with(attributes.clone(), extra);
        let style = sizing(json!([mode]), json!([tag, given, density]));
        json!(list(&style)[1..])
    };
    for density in [1.0, 2.0, 2.625] {
        let step = json!({"kind": "length", "value": 1.0 / density, "unit": "px"});
        same!(
            apply(json!(density), json!({}), "TextView"),
            [placement("pixel"), {"property": "textFitStep", "value": step, "from": "uniform"}]
        );
    }
    for bad in [
        undef(),
        json!(0),
        json!(-1),
        json!({"$number": "nan"}),
        json!({"$number": "infinity"}),
        json!(5e-324),
    ] {
        same!(apply(bad, json!({}), "TextView"), []);
    }
    for key in ["autoSizePresetSizes", "autoSizeStepGranularity"] {
        same!(
            apply(json!(2), json!({key: "?attr/unresolved"}), "TextView"),
            [placement("pixel")]
        );
    }
    let unresolved = json!({"autoSizeTextType": "?attr/unresolved"});
    same!(apply(json!(2), unresolved, "TextView"), []);
    let explicit = sizing(
        json!([mode, placement("free")]),
        json!(["TextView", attributes, 2]),
    );
    let placed: Vec<_> = list(&explicit)
        .iter()
        .filter(|d| d["property"] == "glyphPlacement")
        .map(|d| &d["value"]["value"])
        .collect();
    same!(placed, ["free"]);
    same!(apply(json!(2), json!({}), "EditText"), []);
}

#[test]
fn literal_px_sizes_resolve_only_on_a_text_view_and_leave_sp_defaults_intact() {
    for (property, attribute) in [
        ("fontSize", "textSize"),
        ("textFitMinimumSize", "autoSizeMinTextSize"),
        ("textFitMaximumSize", "autoSizeMaxTextSize"),
        ("textFitStep", "autoSizeStepGranularity"),
    ] {
        let make = |unit: &str| json!({"property": property, "from": "xml", "value": {"kind": "length", "unit": unit, "value": 17}});
        for (tag, literal, expected) in [
            ("TextView", "17px", 8.5),
            ("android.widget.TextView", "17px", 8.5),
            ("EditText", "17px", 17.0),
            ("TextView", "@dimen/px", 17.0),
        ] {
            let style = sizing(
                json!([make("sp"), make("px")]),
                json!([tag, {attribute: literal}, 2]),
            );
            same!(style[0]["value"]["value"], 17);
            same!(style[1]["value"]["value"], expected);
        }
    }
}

#[test]
fn only_the_same_xml_source_span_can_supply_a_resolved_device_measurement() {
    let location = json!({"file": "layout.xml", "start": 24, "end": 50});
    let from = json!({"location": location, "text": "a:textSize=\"@dimen/device\""});
    for (change, expected) in [
        (json!({}), 21),
        (json!({"file": "different.xml"}), 42),
        (json!({"start": 23}), 42),
        (json!({"end": 51}), 42),
    ] {
        let value = json!({"kind": "length", "unit": "px", "value": 42});
        let style = json!([{"property": "fontSize", "value": value, "from": from}]);
        let source = with(location.clone(), change);
        let fact = json!({"path": "R.attr.textSize", "from": {"location": source}, "value": 42, "unit": "px"});
        let given = json!({"textSize": "@dimen/device"});
        let style = sizing(style, json!(["TextView", given, 2, [], [fact]]));
        same!(style[0]["value"]["value"], expected);
        same!(style[0]["from"], from);
    }
}
