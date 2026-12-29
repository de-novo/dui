use super::*;
use crate::test_support::*;
use crate::*;
use serde_json::{Value, json};

#[test]
fn unresolved_values_are_reported_without_painting() {
    let unresolved = json!({"kind":"unresolved","text":"var(--x)","reason":"test unresolved"});
    let result = resolve_style_value(
        &unresolved,
        "width",
        &BTreeMap::new(),
        &BTreeMap::new(),
        &env(),
        16.0,
        390.0,
        0,
    );
    let Err(item) = result else {
        panic!("unresolved must not resolve")
    };
    assert!(!item.unrenderable);
    assert!(item.text.contains("var(--x)"));
}

#[test]
fn rem_viewport_and_font_scaled_lengths_resolve_exactly() {
    assert_eq!(
        length_px(&json!({"value":2,"unit":"rem"}), &env(), 10.0, 100.0),
        Some(LengthValue::Px(32.0))
    );
    assert_eq!(
        length_px(&json!({"value":2,"unit":"em"}), &env(), 10.0, 100.0),
        Some(LengthValue::Px(20.0))
    );
    assert_eq!(
        length_px(&json!({"value":50,"unit":"vw"}), &env(), 10.0, 100.0),
        Some(LengthValue::Px(195.0))
    );
    assert_eq!(
        length_px(&json!({"value":24,"unit":"pt"}), &env(), 10.0, 100.0),
        Some(LengthValue::Px(32.0))
    );
    assert_eq!(
        length_px(&json!({"value":2,"unit":"sp"}), &env(), 10.0, 100.0),
        Some(LengthValue::Px(2.0))
    );
}

#[test]
fn per_edge_border_widths_and_uniform_colors_are_native() {
    let mut values = BTreeMap::new();
    for (name, width) in [
        ("borderTopWidth", 1.0),
        ("borderRightWidth", 2.0),
        ("borderBottomWidth", 3.0),
        ("borderLeftWidth", 4.0),
    ] {
        values.insert(name.to_owned(), RValue::Length(LengthValue::Px(width)));
    }
    for name in [
        "borderTopColor",
        "borderRightColor",
        "borderBottomColor",
        "borderLeftColor",
    ] {
        values.insert(name.to_owned(), RValue::Color(0xff0000ff));
    }
    let issues = style_issues::style_issues(&values, &env());
    assert!(issues.is_empty(), "unexpected issues: {issues:?}");
}

#[test]
fn heterogeneous_border_colors_are_unrenderable_not_faked() {
    let mut values = BTreeMap::new();
    values.insert("borderTopColor".to_owned(), RValue::Color(0xff0000ff));
    values.insert("borderRightColor".to_owned(), RValue::Color(0x00ff00ff));
    let issues = style_issues::style_issues(&values, &env());
    assert!(
        issues
            .iter()
            .any(|item| item.unrenderable && item.reason.contains("heterogeneous"))
    );
}

#[test]
fn overflow_radii_and_typography_apply() {
    let mut values = BTreeMap::new();
    values.insert("overflowY".to_owned(), RValue::Keyword("hidden".to_owned()));
    values.insert(
        "borderTopLeftRadius".to_owned(),
        RValue::Length(LengthValue::Px(4.0)),
    );
    values.insert("fontStyle".to_owned(), RValue::Keyword("italic".to_owned()));
    values.insert(
        "whiteSpace".to_owned(),
        RValue::Keyword("nowrap".to_owned()),
    );
    let issues = style_issues::style_issues(&values, &env());
    assert!(issues.is_empty(), "unexpected issues: {issues:?}");
}

#[test]
fn only_an_anchor_with_an_href_gets_link_defaults() {
    let link = |props: Value| {
        let node = json!({"kind": "element", "tag": "a", "props": props, "style": []});
        let mut computed = compute_style(&node, &BTreeMap::new(), &BTreeMap::new(), &env());
        apply_ua_defaults(&node, &mut computed);
        computed.values.contains_key("textDecorationLine")
    };
    assert!(link(json!({"href": {"kind": "literal", "value": "/docs"}})));
    assert!(!link(json!({})));
}

#[test]
fn unresolved_link_color_falls_back_to_ua_link_color() {
    let node = json!({
        "kind":"element",
        "tag":"a",
        "role":"link",
        "style":[{
            "property":"color",
            "value":{"kind":"unresolved","text":"var(--missing)","reason":"test unresolved"}
        }]
    });
    let mut computed = compute_style(&node, &BTreeMap::new(), &BTreeMap::new(), &env());
    apply_ua_defaults(&node, &mut computed);
    assert_eq!(
        computed.values.get("color"),
        Some(&RValue::Color(0x0000eeff))
    );
}

#[test]
fn resolved_inherit_wins_over_link_ua_color() {
    let node = json!({
        "kind":"element",
        "tag":"a",
        "role":"link",
        "style":[{
            "property":"color",
            "value":{"kind":"keyword","value":"inherit"}
        }]
    });
    let mut parent = BTreeMap::new();
    parent.insert("color".to_owned(), RValue::Color(0xff0000ff));
    let mut computed = compute_style(&node, &parent, &BTreeMap::new(), &env());
    apply_ua_defaults(&node, &mut computed);
    assert_eq!(
        computed.values.get("color"),
        Some(&RValue::Color(0xff0000ff))
    );
}

#[test]
fn text_shadows_freeze_declaring_em_before_inheritance_and_handle_clears() {
    let env = RenderEnv::default();
    let tokens = BTreeMap::new();
    let shadow = json!({"property":"textShadow", "value":{"kind":"textShadows","layers":[{
        "x":{"unit":"em","value":-0.25},"y":{"unit":"vh","value":1},
        "blur":{"unit":"rem","value":0.5},"color":"#11223380"
    }]}});
    let parent = compute_style(
        &json!({"style":[shadow,
            {"property":"fontSize","value":{"kind":"length","unit":"px","value":20}}
        ]}),
        &BTreeMap::new(),
        &tokens,
        &env,
    );
    let child = compute_style(
        &json!({"style":[
            {"property":"fontSize","value":{"kind":"length","unit":"px","value":32}}
        ]}),
        &parent.values,
        &tokens,
        &env,
    );
    assert!(parent.issues.is_empty() && child.issues.is_empty());
    for style in [&parent, &child] {
        let Some(RValue::TextShadows(layers)) = style.values.get("textShadow") else {
            panic!("missing inherited shadow");
        };
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].x, -5.);
        assert!((layers[0].y - 8.44).abs() < 0.001);
        assert_eq!(layers[0].blur, 8.);
        assert_eq!(layers[0].color, Some(0x11223380));
    }
    let cleared = compute_style(
        &json!({"style":[
            {"property":"textShadow","value":{"kind":"textShadows","layers":[]}}
        ]}),
        &parent.values,
        &tokens,
        &env,
    );
    assert!(
        matches!(cleared.values.get("textShadow"),Some(RValue::TextShadows(layers)) if layers.is_empty())
    );
    for (key, bad) in [
        ("x", json!({"unit":"percent","value":10})),
        ("y", json!({"unit":"ch","value":1})),
        ("blur", json!({"unit":"px","value":-1})),
        ("color", json!("unknown")),
    ] {
        let mut invalid = shadow.clone();
        invalid["value"]["layers"][0][key] = bad;
        let child = compute_style(&json!({"style":[invalid]}), &parent.values, &tokens, &env);
        assert!(!child.values.contains_key("textShadow"));
        assert!(
            child
                .issues
                .iter()
                .any(|i| i.property == "textShadow" && i.unrenderable)
        );
    }
}

#[test]
fn em_lengths_use_the_own_font_size_and_simple_styles_inherit() {
    let style = |list: Value| json!({"kind":"element","tag":"div","style":list});
    let length = |property: &str, value: f64, unit: &str| json!({"property":property,"value":{"kind":"length","value":value,"unit":unit}});
    let none = BTreeMap::new();
    let parent = compute_style(
        &style(json!([
            length("borderRadius", 0.5, "em"),
            length("fontSize", 2.0, "em"),
            {"property":"textFillColor","value":{"kind":"color","value":"#ff0000"}},
        ])),
        &none,
        &BTreeMap::new(),
        &env(),
    );
    // The font size counts from the parent, and the radius from the result.
    assert_eq!(
        parent.values["borderRadius"],
        RValue::Length(LengthValue::Px(16.0))
    );
    let child = compute_style(
        &style(json!([
            length("fontSize", 0.5, "em"),
            length("width", 1.0, "em")
        ])),
        &parent.values,
        &BTreeMap::new(),
        &env(),
    );
    assert_eq!(
        child.values["fontSize"],
        RValue::Length(LengthValue::Px(16.0))
    );
    assert_eq!(child.values["width"], RValue::Length(LengthValue::Px(16.0)));
    assert_eq!(child.values["textFillColor"], RValue::Color(0xff0000ff));
    assert!(!child.values.contains_key("borderRadius"));
}

#[test]
fn form_controls_use_ua_border_box_sizing() {
    let node = json!({"kind":"element","tag":"input"});
    let mut computed = compute_style(&node, &BTreeMap::new(), &BTreeMap::new(), &env());
    apply_ua_defaults(&node, &mut computed);
    assert_eq!(
        computed.values.get("boxSizing"),
        Some(&RValue::Keyword("border-box".to_owned()))
    );
}

#[test]
fn fill_layers_decode_without_rejecting_newer_models() {
    let value = json!({
        "kind":"fillLayers",
        "layers":[
            {"paint":{"kind":"solid","color":"#ff0000"}},
            {"paint":{"kind":"linearGradient","angle":90,"stops":[
                {"color":"#0000ff80"},
                {"color":"#0000ff00"}
            ]},"repeat":{"x":"noRepeat","y":"noRepeat"}}
        ]
    });
    let resolved = resolve_style_value(
        &value,
        "fillLayers",
        &BTreeMap::new(),
        &BTreeMap::new(),
        &env(),
        16.0,
        390.0,
        0,
    )
    .expect("fillLayers decode");
    assert!(matches!(resolved, RValue::FillLayers(_)));
    assert!(fill_layers::validate(&value, &env()).is_none());
}

#[test]
fn structured_inherit_copies_the_winning_list_only_on_request() {
    let fill = json!({"paint":{"kind":"solid","color":"#abcdef"}});
    let mask = json!({"paint":{"kind":"solid","color":"#000000"},"mode":"alpha"});
    let tracks = json!({"kind":"tracks","tracks":["auto",{"fr":2},"auto"]});
    let inherit = json!({"kind":"keyword","value":"inherit"});
    let unknown = json!({"kind":"unresolved","text":"inherit","reason":"unknown winner"});
    for (property, list) in [
        (
            "transform",
            json!({"kind":"transforms","operations":[
                {"rotate":{"degrees":15}},{"scale":{"x":2,"y":1}},{"rotate":{"degrees":15}}
            ]}),
        ),
        (
            "filter",
            json!({"kind":"filters","operations":[
                {"kind":"invert","amount":0.5},{"kind":"invert","amount":0.5}
            ]}),
        ),
        (
            "fillLayers",
            json!({"kind":"fillLayers","layers":[fill,fill]}),
        ),
        (
            "maskLayers",
            json!({"kind":"fillLayers","layers":[mask,mask]}),
        ),
        ("gridTemplateColumns", tracks.clone()),
        ("gridTemplateRows", tracks.clone()),
        ("gridAutoColumns", tracks.clone()),
        ("gridAutoRows", tracks),
    ] {
        let compute = |parent: &ComputedStyle, declarations: &[&Value]| {
            let style = declarations
                .iter()
                .map(|value| json!({"property":property,"value":value}))
                .collect::<Vec<_>>();
            compute_style(
                &json!({"kind":"element","tag":"div","style":style}),
                &parent.values,
                &BTreeMap::new(),
                &env(),
            )
        };
        let mut first = list.clone();
        let (items, expected) = match property {
            "transform" => ("operations", RValue::Transforms(list.clone())),
            "filter" => ("operations", RValue::FillLayers(list.clone())),
            "fillLayers" | "maskLayers" => ("layers", RValue::FillLayers(list.clone())),
            _ => ("tracks", RValue::Tracks(list.clone())),
        };
        first[items].as_array_mut().expect("list").truncate(1);
        let root = ComputedStyle::default();
        let parent = compute(&root, &[&first, &list]);
        let child = compute(&parent, &[&first, &inherit]);
        assert_eq!(child.values[property], expected);
        assert!(child.issues.is_empty());
        assert_eq!(compute(&child, &[&inherit]).values[property], expected);
        assert!(!compute(&parent, &[]).values.contains_key(property));
        assert_eq!(
            compute(&parent, &[&inherit, &first]).values[property],
            compute(&root, &[&first]).values[property]
        );
        let missing = compute(&root, &[&list, &unknown]);
        assert!(!missing.values.contains_key(property));
        for ancestor in [&root, &missing] {
            let failed = compute(ancestor, &[&first, &inherit]);
            assert!(!failed.values.contains_key(property));
            assert!(!failed.declared.contains(property));
            assert_eq!(failed.issues[0].reason, "no inherited value");
        }
    }
}
