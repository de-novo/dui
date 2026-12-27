use super::{F, writes};
use crate::foundation::rules::Rules;
use dui_core::source_model::{StyleProperty, StyleValue, accepts_style_value};
use serde_json::{Value, json};
use std::sync::LazyLock;

static RULES: LazyLock<Rules> = LazyLock::new(|| Rules::read().expect("native rules"));

fn field(owner: &str, part: &str, value: Value) -> Value {
    let path = format!("R.attr.{part}");
    let rule = RULES
        .rule(&format!("Android/{path}"))
        .expect("registered member");
    assert_eq!(rule.kind.as_deref(), Some("androidDrawable"));
    assert_eq!(rule.part.as_deref(), Some(part));
    let mut fact = json!({"path":path,"owner":owner,"value":value});
    if matches!(owner, "solid" | "corners" | "stroke") {
        fact["container"] = json!({"tag":"shape"});
    }
    json!({"part":part,"fact":fact})
}

fn dp(owner: &str, part: &str, n: i32) -> Value {
    let mut entry = field(owner, part, json!(n));
    entry["fact"]["unit"] = json!("dp");
    entry
}

fn model(entries: &[Value]) -> Option<Value> {
    let rule = RULES
        .rule("Android/R.attr.background")
        .expect("whole drawable");
    let input: F =
        serde_json::from_value(json!({"entries":entries,"writes":rule.writes})).expect("input");
    let mut out = json!({});
    for row in writes(&input)?.items() {
        let key = row.string("property").expect("name");
        let property: StyleProperty = serde_json::from_value(json!(key)).expect("property");
        let raw = row.at("value").to_json();
        let value: StyleValue = serde_json::from_value(raw.clone()).expect("typed value");
        assert!(accepts_style_value(property, &value), "{key} {raw}");
        out[key] = raw;
    }
    Some(out)
}

// Require the destination itself to change. An unrelated fallback or
// another property becoming unresolved is not a witness.
fn effect(entries: &[Value], index: usize, alternate: Value, property: &str) {
    let mut fields = entries.to_vec();
    let full = model(&fields).expect("present");
    assert!(!full[property].is_null(), "{property}");
    fields[index]["fact"]["value"] = alternate;
    let wrong = model(&fields).expect("valid alternate");
    assert_ne!(full[property], wrong[property], "{property} alternate");
    fields.remove(index);
    if let Some(omitted) = model(&fields) {
        assert_ne!(full[property], omitted[property], "{property} omitted");
    }
}

#[test]
fn shape_color_and_corners_use_only_their_own_declarations() {
    let oval = field("shape", "shape", json!("oval"));
    effect(&[oval], 0, json!("rectangle"), "borderTopLeftRadius");
    let solid = field("solid", "color", json!([8, 9, 10, 255]));
    effect(&[solid], 0, json!([18, 19, 20, 255]), "background");
    let common = dp("corners", "radius", 6);
    effect(
        std::slice::from_ref(&common),
        0,
        json!(12),
        "borderTopLeftRadius",
    );
    for (name, property) in [
        ("topLeftRadius", "borderTopLeftRadius"),
        ("topRightRadius", "borderTopRightRadius"),
        ("bottomRightRadius", "borderBottomRightRadius"),
        ("bottomLeftRadius", "borderBottomLeftRadius"),
    ] {
        let fields = [common.clone(), dp("corners", name, 9)];
        effect(&fields, 1, json!(14), property);
        let out = model(&fields).expect("override");
        assert_eq!(out[property]["value"], 9);
        assert_eq!(
            out.as_object()
                .expect("corners")
                .values()
                .filter(|v| v["value"] == 6)
                .count(),
            3
        );
    }
}

#[test]
fn measured_width_and_dimension_precedence_control_ring_arcs() {
    let mut shape = field("shape", "shape", json!("ring"));
    shape["fact"]["size"] = json!({"width":90,"height":90});
    let mut fields = vec![
        shape,
        field("shape", "useLevel", json!(false)),
        field("shape", "innerRadiusRatio", json!(6)),
        field("shape", "thicknessRatio", json!(5)),
    ];
    effect(&fields, 1, json!(true), "boxShape");
    effect(&fields, 2, json!(4), "boxShape");
    effect(&fields, 3, json!(10), "boxShape");
    let out = model(&fields).expect("ring");
    let segments = &out["boxShape"]["clips"][0]["shape"]["boxPath"]["segments"];
    assert_eq!(segments[1]["rx"]["value"], 33);
    assert_eq!(segments[5]["rx"]["value"], 15);
    fields[0]["fact"]
        .as_object_mut()
        .expect("shape")
        .remove("size");
    assert!(model(&fields).is_none());
    fields[0]["fact"]["size"] = json!({"width":90,"height":90});
    fields.push(dp("shape", "innerRadius", 20));
    fields.push(dp("shape", "thickness", 6));
    effect(&fields, 4, json!(22), "boxShape");
    effect(&fields, 5, json!(4), "boxShape");
    let full = model(&fields).expect("explicit");
    fields[2]["fact"]["value"] = json!(8);
    fields[3]["fact"]["value"] = json!(8);
    assert_eq!(model(&fields), Some(full));
}

#[test]
fn inset_sides_override_the_all_sides_distance() {
    let child = field("inset", "drawable", json!([10, 20, 30, 255]));
    let base = dp("inset", "inset", 4);
    effect(
        &[child.clone(), base.clone()],
        0,
        json!([70, 80, 90, 255]),
        "background",
    );
    effect(&[child.clone(), base.clone()], 1, json!(8), "boxShape");
    for (key, side) in [
        ("insetLeft", "left"),
        ("insetRight", "right"),
        ("insetTop", "top"),
        ("insetBottom", "bottom"),
    ] {
        let fields = [child.clone(), base.clone(), dp("inset", key, 9)];
        effect(&fields, 2, json!(12), "boxShape");
        let out = model(&fields).expect("inset");
        assert_eq!(
            out["boxShape"]["clips"][0]["shape"]["inset"][side]["value"],
            9
        );
    }
}

#[test]
fn malformed_or_unrelated_members_do_not_apply_partial_ink() {
    let common = dp("corners", "radius", 6);
    let mut bad = dp("corners", "topRightRadius", 5);
    bad["fact"]["problem"] = json!("unknown");
    for field in [
        bad,
        common.clone(),
        dp("corners", "topLeftRadius", -1),
        dp("View", "radius", 5),
        dp("shape", "innerRadius", 3),
        field("shape", "shape", json!("line")),
        field("solid", "color", json!([0, 0, 256, 255])),
    ] {
        assert!(model(&[common.clone(), field]).is_none());
    }
    assert!(model(&[dp("inset", "insetLeft", 3)]).is_none());
    assert!(model(&[field("stroke", "color", json!([8, 9, 10, 255]))]).is_none());
}

#[test]
fn xml_stroke_and_corners_keep_their_own_spans_and_share_a_shape() {
    let root = json!({"text":"<shape"});
    let radius = json!({"text":"a:radius='5dp'"});
    let width = json!({"text":"a:width='2dp'"});
    let ink = json!({"text":"a:color='#204080'"});
    let mut nodes = json!([
        {"tag":"shape","opening":root,"facts":[]},
        {"tag":"corners","parent":0,"facts":[
            {"owner":"corners","path":"R.attr.radius","value":5,"unit":"dp","from":radius}
        ]},
        {"tag":"stroke","parent":0,"facts":[
            {"owner":"stroke","path":"R.attr.width","value":2,"unit":"dp","from":width},
            {"owner":"stroke","path":"R.attr.color","value":[32,64,128,255],"from":ink}
        ]}
    ]);
    let fold = |nodes: &Value| {
        let input: F = serde_json::from_value(json!({"nodes":nodes})).expect("xml input");
        super::xml(&input).expect("shape").to_json()
    };
    let rows = fold(&nodes);
    assert_eq!(rows[0][0]["from"], radius);
    assert_eq!(rows[0][1]["from"], ink);
    assert_eq!(rows[0][1]["strokeSources"], json!([width, ink]));
    assert_eq!(rows[0][1]["drawableSource"], root);
    assert_eq!(rows[1], json!([]));
    assert_eq!(rows[2], json!([]));
    let mut entries = [
        json!({"part":"radius","fact":rows[0][0]}),
        json!({"part":"color","fact":rows[0][1]}),
    ];
    let out = model(&entries).expect("valid shape");
    assert_eq!(out["borderTopLeftRadius"]["value"], 6);
    assert_eq!(out["boxShadow"]["value"], "inset 0px 0px 0px 2px #204080ff");
    effect(&entries, 1, json!([255, 0, 0, 255]), "boxShadow");
    entries[1]["fact"]["strokeFields"][0]["value"] = json!(4);
    assert_eq!(
        model(&entries).expect("wider")["borderTopLeftRadius"]["value"],
        7
    );
    entries[1]["fact"]["strokeFields"] = json!([]);
    assert!(model(&entries).is_none());
    nodes[2]["parent"] = json!(1);
    let bad = fold(&nodes);
    assert_eq!(bad[2][0]["from"], width);
    assert!(bad[2][0]["problem"].is_string());
    assert!(bad[1][0]["problem"].is_string());
}

#[test]
fn an_explicit_zero_fraction_replaces_a_general_inset_but_a_zero_length_inherits_it() {
    let mut fields = [
        field("inset", "drawable", json!([10, 20, 30, 255])),
        dp("inset", "inset", 5),
        dp("inset", "insetLeft", 0),
    ];
    let left = |entries: &[Value]| {
        model(entries).expect("inset")["boxShape"]["clips"][0]["shape"]["inset"]["left"].clone()
    };
    assert_eq!(left(&fields), json!({"value":5,"unit":"dp"}));
    fields[2]["fact"]["unit"] = json!("percent");
    assert_eq!(left(&fields), json!({"value":0,"unit":"px"}));
    fields[2]["fact"]["value"] = json!(12.5);
    assert_eq!(left(&fields), json!({"value":12.5,"unit":"percent"}));
    fields[2]["fact"]["value"] = json!(100);
    assert!(model(&fields).is_none());
}

mod paints;
