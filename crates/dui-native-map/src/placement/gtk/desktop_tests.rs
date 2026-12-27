use super::*;
use dui_core::source_model::StyleValue;
use serde_json::{Value, json};

fn plan(kind: Kind, input: Value) -> Value {
    let args = serde_json::from_value(input).expect("placement arguments");
    Action::Gtk(kind).read(&args).to_json()
}

fn typed(row: &Value) {
    serde_json::from_value::<StyleValue>(row["value"].clone()).expect("typed model value");
}

#[test]
fn crop_translates_then_scales_and_keeps_far_edges() {
    let mut input = json!({"op":"layerSource","owner":"QtQuick.Item","rect":{"x":-3,"y":7,"width":30,"height":20}});
    assert_eq!(plan(Kind::Geometry, input.clone())["need"], "size");
    input["size"] = json!({"width":90,"height":50});
    let rows = plan(Kind::Geometry, input.clone());
    for row in rows.as_array().expect("placed layer") {
        typed(row);
    }
    let ops = &rows[0]["value"]["operations"];
    assert_eq!(ops[0]["translate"]["x"]["value"], 3);
    assert_eq!(ops[0]["translate"]["y"]["value"], -7);
    assert_eq!(ops[1]["scale"], json!({"x":3,"y":2.5}));
    let inset = &rows[3]["value"]["clips"][0]["shape"]["inset"];
    assert_eq!(inset["right"]["value"], 63);
    assert_eq!(inset["bottom"]["value"], 23);
    input["rect"]["width"] = json!(45);
    assert_eq!(
        plan(Kind::Geometry, input.clone())[0]["value"]["operations"][1]["scale"]["x"],
        2
    );
    for bad in [
        json!({"owner":"Other.Item"}),
        json!({"rect":{"x":0,"y":1,"height":5}}),
        json!({"rect":{"x":0,"y":0,"width":0,"height":4}}),
    ] {
        let mut fail = input.clone();
        for (k, v) in bad.as_object().expect("change") {
            fail[k] = v.clone();
        }
        assert!(plan(Kind::Geometry, fail)["error"].is_string());
    }
}

#[test]
fn conditional_measurement_reads_only_the_needed_metrics() {
    let mut input = json!({"op":"characters","rule":{"fewest":3,"given":"box","gives":{"least":"min","most":"max"}},"one":7.5,"width":-1});
    assert_eq!(plan(Kind::Measure, input.clone()), json!([]));
    input["width"] = json!(1);
    assert_eq!(
        plan(Kind::Measure, input.clone()),
        json!([{"path":"min","value":22.5}])
    );
    input["max"] = json!(7);
    assert_eq!(plan(Kind::Measure, input.clone())["need"], "given");
    input["align"] = json!("GTK_ALIGN_END");
    assert_eq!(plan(Kind::Measure, input.clone())[1]["value"], 52.5);
    input["ellipsis"] = json!("PANGO_ELLIPSIZE_END");
    assert_eq!(plan(Kind::Measure, input.clone())["need"], "text");
    input["text"] = json!(14);
    assert_eq!(
        plan(Kind::Measure, input),
        json!([{"path":"min","value":14}])
    );
    let mut v = json!({"op":"contentSize","rule":{"side":"height"},"least":0,"most":0,"content":{"height":33}});
    assert!(plan(Kind::Measure, v.clone())["error"].is_string());
    v["propagate"] = json!(false);
    assert_eq!(plan(Kind::Measure, v.clone()), Value::Null);
    v["propagate"] = json!(true);
    assert_eq!(plan(Kind::Measure, v), 0);
}

#[test]
fn layout_receiver_units_dpi_and_icon_choice_are_independent() {
    let mut layout = json!({"op":"layoutObject","path":"Widget.layout-manager","owner":"Gtk.Box","api":"Gtk.BoxLayout",
        "args":[{"name":"orientation","numeric":true},{"name":"spacing","numeric":true}]});
    let plan_box = plan(Kind::Appearance, layout.clone());
    typed(&plan_box["display"]);
    assert_eq!(
        plan_box["fields"],
        json!([{"path":"Orientable.orientation"},{"path":"BoxLayout.spacing","unit":"dp"}])
    );
    layout["owner"] = json!("Other.Box");
    assert!(plan(Kind::Appearance, layout)["error"].is_string());
    let dpi = |x| {
        plan(
            Kind::Appearance,
            json!({"op":"textResolution","rule":{"sizes":["TextTag.size-points"],"usual":96},
        "path":"TextTag.size-points","size":12,"dpi":x}),
        )
    };
    assert_eq!(dpi(147456), 18);
    assert_eq!(dpi(196608), 24);
    assert_eq!(dpi(-1), Value::Null);
    let q = plan(
        Kind::Appearance,
        json!({"op":"iconFile","style":"regular","near":"mail-symbolic","theme":"Blue"}),
    );
    assert_eq!(q["keys"], json!(["mail", "mail-symbolic"]));
    assert_eq!(q["theme"], "Blue");
    let rows = plan(
        Kind::Appearance,
        json!({"op":"picture","path":"icons/mail-symbolic.svg"}),
    );
    assert_eq!(rows[0]["value"]["value"], "currentcolor");
    assert_eq!(rows[1]["property"], "maskLayers");
    typed(&rows[1]);
    assert_eq!(
        plan(Kind::Appearance, json!({"op":"iconFile","source":"none"})),
        json!({"hide":true})
    );
    assert_eq!(
        plan(
            Kind::Appearance,
            json!({"op":"iconFile","source":"builtin"})
        ),
        Value::Null
    );
}

#[test]
fn edges_keep_signed_offsets_strength_and_consumed_inputs() {
    let anchors = plan(
        Kind::Edges,
        json!({"op":"anchors","fields":{"right":"parent.right","top":"icon.bottom","topMargin":0},
        "near":{"margins":6,"leftMargin":1}}),
    );
    assert_eq!(anchors["take"], json!(["anchors.margins"]));
    assert_eq!(
        anchors["model"]["value"]["value"],
        r#""right = parent.right - 6, top = #icon.bottom""#
    );
    typed(&anchors["model"]);
    let c = plan(
        Kind::Edges,
        json!({"op":"constraints","target":"a","fields":[
        {"target":"a","target-attribute":"height","source":"a","source-attribute":"width","multiplier":0.5,"constant":-2,"strength":1000}]}),
    );
    assert_eq!(
        c["model"]["value"]["value"],
        r#""height = self.width * 0.5 - 2 @500""#
    );
    assert!(
        plan(
            Kind::Edges,
            json!({"op":"anchors","fields":{"left":"left"}})
        )["error"]
            .is_string()
    );
}

#[test]
fn zero_depth_and_inactive_scrollbars_skip_irrelevant_measurements() {
    let indent = plan(
        Kind::Geometry,
        json!({"op":"expanderIndent","depth":0,"forIcon":true,"expandable":false,"icon":12}),
    );
    assert_eq!(indent[0]["value"]["value"], 12);
    let bars = plan(
        Kind::Geometry,
        json!({"op":"scrollIndicators","flags":[true,false]}),
    );
    assert_eq!(bars["need"], "overflows");
    let thin = plan(
        Kind::Geometry,
        json!({"op":"scrollIndicators","flags":[true],"mouse":false}),
    );
    assert_eq!(thin[1]["value"]["value"], "thin");
}
