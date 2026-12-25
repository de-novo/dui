//! Form controls inside a group.

use super::*;

/// What keeps a group with one field of these declarations from being drawn on the CPU.
fn refusal_of(kind: &str, extra: Value, style: &[(&str, Value)]) -> Option<&'static str> {
    let literal = |value: &str| json!({"kind": "literal", "value": value});
    let style: Vec<_> = (style.iter())
        .map(|(property, value)| {
            json!({"property": property, "value": value,
            "from": {"syntax": "stylesheet"}})
        })
        .collect();
    let mut props = json!({"type": literal(kind), "placeholder": literal("Search")});
    if let (Some(props), Some(extra)) = (props.as_object_mut(), extra.as_object()) {
        props.extend(extra.clone());
    }
    refusal_around(
        json!({"kind":"element","id":"i","tag":"input","props":props,"style":style,
            "children":[]}),
        (90.0, 20.0),
    )
}

/// What keeps a group around the element `i`, of this size, from being drawn on the CPU.
fn refusal_around(element: Value, (width, height): (f64, f64)) -> Option<&'static str> {
    let model = json!({"components":[{"root":{"kind":"element","id":"g","tag":"div",
        "style":[{"property":"opacity","value":{"kind":"number","value":0.5}}],
        "children":[element]}}]});
    let env = crate::RenderEnv::default();
    let context = crate::shared::node_styles::shared_paint_context(&model, &env).expect("context");
    let node: BoxNode = serde_json::from_value(json!({"id":"g","kind":"element",
    "x":0.0,"y":0.0,"width":100.0,"height":20.0,"children":[
        {"id":"i","kind":"element","x":0.0,"y":0.0,"width":width,"height":height,"children":[]}
    ]}))
    .expect("tree");
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let of = Painted {
        node: &node,
        opacity: 0.5,
    };
    refusal(
        &painter,
        &of,
        &crate::paint_order::order_inside(&painter, of),
    )
}

#[test]
fn an_embedded_box_without_a_size_keeps_no_group_from_being_drawn() {
    let canvas = json!({"kind":"element","id":"i","tag":"canvas","props":{},"style":[],
        "children":[]});
    assert_eq!(refusal_around(canvas.clone(), (0.0, 0.0)), None);
    assert_eq!(refusal_around(canvas.clone(), (300.0, 0.0)), None);
    assert!(refusal_around(canvas, (300.0, 150.0)).is_some());
}

#[test]
fn a_canvas_is_drawn_by_its_commands_when_all_of_them_are_known() {
    let canvas = |commands: Value| {
        json!({"kind":"element","id":"i","tag":"canvas","props":{},"style":[],"children":[],
            "drawing":{"width":300.0,"height":150.0,"commands":commands,
                "source":"canvas-2d"}})
    };
    let known = canvas(json!([{"op":"save"},{"op":"restore"}]));
    assert_eq!(refusal_around(known, (300.0, 150.0)), None);
    let open = canvas(json!([{"op":"unsupported","name":"putImageData","reason":"pixels"}]));
    assert!(refusal_around(open, (300.0, 150.0)).is_some());
}

#[test]
fn a_field_with_the_look_of_the_page_is_drawn_and_a_native_one_is_not() {
    let own = [("backgroundColor", color("#ffffff"))];
    assert_eq!(refusal_of("text", json!({}), &own), None);
    assert_eq!(refusal_of("search", json!({}), &own), None);
    assert!(refusal_of("text", json!({}), &[]).is_some(), "native");
    assert!(refusal_of("date", json!({}), &own).is_some(), "parts");
    let focused = json!({"data-dui-control-focused": {"kind": "literal", "value": "true"}});
    assert!(refusal_of("text", focused, &own).is_some(), "a cursor");
}
