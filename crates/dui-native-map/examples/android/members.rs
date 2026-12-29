//! Members of public SDK values, each its own fact. Compare split facts to the
//! existing whole-object path and to independent controls.
use super::*;

const A: &str = "R.attr.";
const C: &str = "androidx.compose.ui.";
const STYLE: &str = "androidx.compose.ui.text.style.";
const FOUNDATION: &str = "androidx.compose.foundation.";
const LAYOUT: &str = "androidx.compose.foundation.layout.";

fn from() -> V {
    json!({
        "syntax": "inline", "text": "shape",
        "location": {"file": "example", "line": 1, "column": 1, "start": 0, "end": 5}
    })
}

fn elsewhere(text: &str) -> V {
    json!({"from": with(from(), json!({"text": text}))})
}

fn fact(path: impl AsRef<str>, value: impl Into<V>) -> V {
    let path = path.as_ref();
    let platform = if path.starts_with(A) {
        "Android"
    } else {
        "Compose"
    };
    json!({"platform": platform, "path": path, "value": value.into(), "from": from()})
}

fn measured(path: impl AsRef<str>, value: impl Into<V>, unit: &str) -> V {
    with(fact(path, value), json!({"unit": unit}))
}

fn changed(fact: &V, more: V) -> V {
    with(fact.clone(), more)
}

/// The facts with one of them replaced.
fn replaced(facts: &[V], index: usize, more: V) -> Vec<V> {
    let mut facts = facts.to_vec();
    facts[index] = changed(&facts[index], more);
    facts
}

fn without(facts: &[V], index: usize) -> Vec<V> {
    let mut facts = facts.to_vec();
    facts.remove(index);
    facts
}

#[track_caller]
fn result(facts: &[V]) -> V {
    let mut rows = call(
        "adapters/native-map/offline-styles.mts#convertElements",
        json!([[facts]]),
    );
    let out = rows[0].take();
    assert!(list(&out["parts"]).is_empty());
    out
}

#[track_caller]
fn values(facts: &[V]) -> V {
    let out = result(facts);
    same!(out["unresolvedStyle"], []);
    styles(&out, V::clone)
}

#[track_caller]
fn rejected(facts: &[V]) {
    let out = result(facts);
    assert!(!list(&out["unresolvedStyle"]).is_empty());
    let mut style = list(&out["style"]).iter();
    assert!(style.all(|d| d["value"]["kind"] == "unresolved"));
}

/// Deletion may leave an incomplete declaration. A different, valid SDK value
/// must independently change the model, even when deletion is invalid.
#[track_caller]
fn controls(facts: &[V], alternates: V, property: &str) -> V {
    assert_eq!(facts.len(), list(&alternates).len());
    let full = values(facts)[property].take();
    assert!(known(&full), "{property}");
    for (i, other) in list(&alternates).iter().enumerate() {
        let path = &facts[i]["path"];
        let wrong = values(&replaced(facts, i, json!({"value": other})))[property].take();
        assert!(known(&wrong), "{path}");
        assert!(!equal(&wrong, &full), "{path}");
        let off = result(&without(facts, i));
        assert!(!equal(&first(&off, property)["value"], &full), "{path}");
    }
    full
}

fn start() -> V {
    json!([0, 128, 255, 255])
}

fn end() -> V {
    json!([255, 128, 0, 255])
}

fn center() -> V {
    json!([255, 255, 0, 255])
}

fn attribute(name: &str, value: impl Into<V>) -> V {
    fact(format!("{A}{name}"), value)
}

fn stops() -> Vec<V> {
    vec![
        attribute("startColor", start()),
        attribute("endColor", end()),
    ]
}

/// The two stops and more attributes of a gradient.
fn stops_and(more: impl IntoIterator<Item = V>) -> Vec<V> {
    stops().into_iter().chain(more).collect()
}

fn fill(gradient: V) -> V {
    let gradient = with(json!({"startColor": start(), "endColor": end()}), gradient);
    let value = json!({"drawable": "shape", "gradient": gradient});
    values(&[attribute("background", value)])["fillLayers"].take()
}

// https://developer.android.com/guide/topics/resources/drawable-resource#Shape
// SDK 37.2 res/values/attrs.xml, GradientDrawableGradient.
#[test]
fn android_gradient_stops_orientation_and_type_have_distinct_effects() {
    let linear = stops_and([attribute("centerColor", center()), attribute("angle", 90)]);
    same!(
        controls(&linear, json!([end(), start(), start(), 180]), "fillLayers"),
        fill(json!({"centerColor": center(), "angle": 90}))
    );
    same!(values(&stops())["fillLayers"], fill(json!({"angle": 0})));
    same!(
        controls(
            &stops_and([attribute("type", "sweep")]),
            json!([center(), center(), "linear"]),
            "fillLayers"
        ),
        fill(json!({"type": "sweep"}))
    );
    let kind = attribute("type", "radial");
    let radius = measured(format!("{A}gradientRadius"), 15, "dp");
    let x = attribute("centerX", 0.3);
    let y = attribute("centerY", 0.7);
    let mut radial = stops_and([kind.clone(), radius.clone(), x.clone(), y]);
    radial.reverse();
    let expected = fill(json!({
        "type": "radial", "gradientRadius": dp(15), "centerX": 0.3, "centerY": 0.7
    }));
    same!(values(&radial)["fillLayers"], expected);
    for (index, other) in [(1, json!(0.6)), (0, json!(0.2)), (2, json!(24))] {
        let wrong = values(&replaced(&radial, index, json!({"value": other})));
        assert!(!equal(&wrong["fillLayers"], &expected));
        let off = result(&without(&radial, index));
        assert!(!equal(&first(&off, "fillLayers")["value"], &expected));
    }
    rejected(&stops_and([kind.clone()]));
    for change in [json!({"unit": "percent"}), json!({"value": 0})] {
        rejected(&stops_and([kind.clone(), changed(&radius, change)]));
    }
    rejected(&stops_and([
        kind,
        radius,
        changed(&x, json!({"value": 1.25})),
    ]));
}

#[test]
fn only_gradient_attributes_on_a_shape_can_share_separate_xml_source_spans() {
    let attributes = "a:type=\"radial\" a:startColor=\"#0080ff\" a:gradientRadius=\"15dp\" \
                      a:endColor=\"#ff8000\"";
    let shape = |tag: &str, fields: &str| {
        let xml = format!(
            "<shape xmlns:a=\"http://schemas.android.com/apk/res/android\"><{tag} {fields}/></shape>"
        );
        let rows = call("androidLayout", json!(["res/drawable/paint.xml", xml]));
        first(&rows[1], "fillLayers").clone()
    };
    let paint = shape("gradient", attributes);
    same!(
        paint["value"],
        fill(json!({"type": "radial", "gradientRadius": dp(15)}))
    );
    assert_eq!(paint["from"]["text"], attributes);
    assert!(shape("View", attributes).is_null());
    assert!(shape("gradient", &attributes.replacen("15dp", "25%", 1)).is_null());
    assert!(shape("gradient", &format!("{attributes} a:useLevel=\"true\"")).is_null());
}

#[test]
fn ambiguous_records_unresolved_stops_and_unsupported_geometry_stay_open() {
    let both = stops();
    rejected(&both[..1]);
    rejected(&stops_and([both[1].clone()]));
    rejected(&replaced(&both, 1, elsewhere("other")));
    for more in [
        attribute("useLevel", true),
        attribute("centerColor", undef()),
        attribute("angle", 45),
        measured(format!("{A}angle"), 90, "dp"),
        attribute("type", "unknown"),
    ] {
        rejected(&stops_and([more]));
    }
    rejected(&stops_and([
        attribute("centerColor", center()),
        attribute("centerX", 0.2),
    ]));
}

// AndroidX 1.14.0-alpha01, ui-text/commonMain, style/LineHeightStyle.kt,
// style/TextDecoration.kt, style/TextIndent.kt and BackgroundAnnotation.kt.
// https://developer.android.com/reference/kotlin/androidx/compose/ui/text/style/LineHeightStyle
#[test]
fn both_observed_trim_flags_the_four_line_modes_and_the_decoration_mask() {
    let flags = |top: bool, bottom: bool| {
        [
            fact(
                format!("{STYLE}LineHeightStyle.Trim.trimsFirstLineTop"),
                top,
            ),
            fact(
                format!("{STYLE}LineHeightStyle.Trim.trimsLastLineBottom"),
                bottom,
            ),
        ]
    };
    controls(&flags(true, true), json!([false, false]), "textBoxTrim");
    rejected(&flags(true, false)[..1]);
    rejected(&flags(true, false)[1..]);
    rejected(&replaced(&flags(true, true), 0, json!({"value": 1})));
    for (n, trim) in ["None", "FirstLineTop", "LastLineBottom", "Both"]
        .into_iter()
        .enumerate()
    {
        same!(
            values(&flags(n & 1 != 0, n & 2 != 0)),
            values(&[fact(format!("{STYLE}LineHeightStyle.trim"), trim)])
        );
    }
    let mode = format!("{STYLE}LineHeightStyle.mode");
    for key in ["Fixed", "Minimum", "PerLine", "Tight"] {
        let style = json!({"alignment": v("Center"), "trim": v("None"), "mode": v(key)});
        let whole = values(&[fact(format!("{C}text.TextStyle.lineHeightStyle"), style)]);
        let other = if key == "Tight" { "Fixed" } else { "Tight" };
        same!(
            controls(&[fact(&mode, key)], json!([other]), "lineHeightMode"),
            whole["lineHeightMode"]
        );
    }
    rejected(&[fact(&mode, "Auto")]);
    let mask = format!("{STYLE}TextDecoration.mask");
    for (n, lines) in [
        json!(["None"]),
        json!(["Underline"]),
        json!(["LineThrough"]),
        json!(["Underline", "LineThrough"]),
    ]
    .into_iter()
    .enumerate()
    {
        let whole = values(&[fact(format!("{C}text.TextStyle.textDecoration"), lines)]);
        same!(
            controls(&[fact(&mask, n)], json!([3 - n]), "textDecorationLine"),
            whole["textDecorationLine"]
        );
    }
    for n in [json!(-1), json!(4), json!(1.5)] {
        rejected(&[fact(&mask, n)]);
    }
}

#[test]
fn paragraph_indentation_accounts_for_the_other_lines_once_and_handles_each_zero_default() {
    let first = measured(format!("{STYLE}TextIndent.firstLine"), 9, "sp");
    let rest = measured(format!("{STYLE}TextIndent.restLine"), 3, "sp");
    let both = [first.clone(), rest.clone()];
    controls(&both, json!([1, 4]), "textIndent");
    for (facts, one, others) in [(&both[..], 9, 3), (&both[1..], 0, 3), (&both[..1], 9, 0)] {
        let indent = json!({"firstLine": sp(one), "restLine": sp(others)});
        let whole = values(&[fact(format!("{C}text.TextStyle.textIndent"), indent)]);
        same!(values(facts), whole);
    }
    same!(
        values(&both)["textIndent"],
        {"kind": "length", "value": 6, "unit": "sp"}
    );
    for change in [
        json!({"unit": "em"}),
        json!({"value": -1}),
        json!({"value": undef()}),
    ] {
        rejected(&replaced(&both, 1, change));
    }
}

// https://developer.android.com/reference/kotlin/androidx/compose/ui/graphics/Shadow
#[test]
fn text_shadow_keeps_pixel_geometry_distinct_from_a_dp_box_shadow() {
    let field = |name: &str| format!("{C}graphics.Shadow.{name}");
    let offset = json!({"x": 4, "y": 3});
    let facts = [
        fact(field("color"), start()),
        measured(field("offset"), offset.clone(), "px"),
        measured(field("blurRadius"), 5, "px"),
    ];
    let shadow = controls(&facts, json!([end(), {"x": -2, "y": 6}, 10]), "textShadow");
    let whole = json!({"color": start(), "offset": offset, "blurRadius": 5});
    let whole = measured(format!("{C}text.TextStyle.shadow"), whole, "px");
    same!(shadow, values(&[whole])["textShadow"]);
    for i in 0..facts.len() {
        rejected(&replaced(&facts, i, json!({"unit": "dp"})));
    }
    rejected(&facts[1..]);
    rejected(&replaced(&facts, 2, json!({"value": -1})));
}

#[test]
fn annotation_spread_is_physical_signed_and_requires_direction_for_asymmetric_edges() {
    let prefix = format!("{C}text.BackgroundAnnotation.");
    let side =
        |name: &str, value: i32| measured(format!("{prefix}SpreadValues.{name}"), value, "dp");
    for (direction, order) in [
        ("ltr", ["Start", "End", "Top", "Bottom"]),
        ("rtl", ["End", "Start", "Top", "Bottom"]),
    ] {
        let toward = json!({"direction": direction});
        let facts = [("left", 3), ("right", 7), ("top", 2), ("bottom", -1)]
            .map(|(name, value)| changed(&side(name, value), toward.clone()));
        let whole = json!({"left": dp(3), "right": dp(7), "top": dp(2), "bottom": dp(-1)});
        let whole = with(fact(format!("{prefix}spread"), whole), toward);
        same!(values(&facts), values(&[whole]));
        for (fact, suffix) in facts.iter().zip(order) {
            controls(
                std::slice::from_ref(fact),
                json!([9]),
                &format!("textBackgroundSpread{suffix}"),
            );
        }
    }
    rejected(&[side("left", 3)]);
    rejected(&[changed(&side("top", 2), json!({"unit": "sp"}))]);
}

fn receiver(owner: &str, path: &str, value: impl Into<V>) -> V {
    let more = json!({"direction": "rtl", "owner": owner});
    with(fact(format!("{C}{path}"), value), more)
}

#[test]
fn compose_uses_the_consumer_to_choose_both_axes_of_an_observed_bias() {
    for (name, x, y) in [
        ("BoxKt.Box", "justifyItems", "alignItems"),
        ("BoxScope.align", "justifySelf", "alignSelf"),
    ] {
        let owner = format!("{LAYOUT}{name}");
        let both = [
            receiver(&owner, "BiasAlignment.horizontalBias", -1),
            receiver(&owner, "BiasAlignment.verticalBias", 1),
        ];
        let given = values(&both);
        same!(
            given,
            {x: {"kind": "keyword", "value": "start"}, y: {"kind": "keyword", "value": "end"}}
        );
        same!(values(&[both[1].clone(), both[0].clone()]), given);
        let moved = values(&replaced(&both, 0, json!({"value": 0})));
        assert_eq!(moved[x]["value"], "center");
        same!(moved[y], given[y]);
        for declaration in list(&result(&both)["style"]) {
            same!(declaration["from"], from());
        }
        rejected(&both[..1]);
        rejected(&replaced(&both, 1, json!({"owner": "app.Box"})));
        rejected(&replaced(&both, 0, json!({"value": 0.25})));
        rejected(&replaced(&both, 1, elsewhere("another call")));
    }
    let absolute = receiver(
        &format!("{LAYOUT}ColumnScope.align"),
        "BiasAbsoluteAlignment.Horizontal.bias",
        -1,
    );
    let aligned = |more: V| values(&[changed(&absolute, more)])["alignSelf"]["value"].take();
    assert_eq!(aligned(json!({})), "end");
    assert_eq!(aligned(json!({"direction": "ltr"})), "start");
    rejected(&[changed(&absolute, json!({"direction": undef()}))]);
    let row = format!("{LAYOUT}RowScope.align");
    rejected(&[changed(&absolute, json!({"owner": row}))]);
}

#[test]
fn compose_dp_size_and_resolved_outlines_require_complete_matching_inputs() {
    let length = |value: i32| json!({"kind": "length", "value": value, "unit": "dp"});
    for key in ["size", "requiredSize"] {
        let owner = format!("{LAYOUT}SizeKt.{key}");
        let in_dp = json!({"unit": "dp"});
        let both = [
            with(receiver(&owner, "unit.DpSize.width", 17), in_dp.clone()),
            with(receiver(&owner, "unit.DpSize.height", 11), in_dp),
        ];
        let pair = values(&both);
        same!(pair, {"width": length(17), "height": length(11)});
        same!(values(&[both[1].clone(), both[0].clone()]), pair);
        same!(
            values(&replaced(&both, 0, json!({"value": 25})))["width"],
            length(25)
        );
        rejected(&both[1..]);
        rejected(&replaced(&both, 0, json!({"unit": "px"})));
        rejected(&replaced(&both, 0, json!({"owner": "app.Shape"})));
    }
    let outline = |r: i32| {
        let rect = json!({"left": 1, "top": 2, "right": 24, "bottom": 13});
        let round = json!({"rect": rect, "radii": [{"x": r, "y": r}]});
        json!({"shape": "Outline", "outline": {"roundRect": round}})
    };
    let path = format!("{FOUNDATION}shape.RoundedCornerShape.createOutline");
    let part = with(
        fact(path, outline(3)),
        json!({"owner": format!("{C}draw.ClipKt.clip")}),
    );
    let clip = values(std::slice::from_ref(&part));
    assert!(known(&clip["clipShape"]));
    assert!(clip["boxShape"].is_null());
    let other = values(&[changed(&part, json!({"value": outline(4)}))]);
    assert!(!equal(&clip, &other));
    let owner = format!("{FOUNDATION}BackgroundKt.background");
    let fill = values(&[changed(&part, json!({"owner": owner}))]);
    assert!(known(&fill["boxShape"]));
    assert!(fill["clipShape"].is_null());
    rejected(&[changed(&part, json!({"owner": "app.Round"}))]);
    rejected(&[changed(&part, json!({"value": outline(-1)}))]);
}
