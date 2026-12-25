//! Backgrounds and their fill layers.

use crate::support::cases::expand;
use crate::support::model::{class, declaration, element, location, model};
use crate::support::rules::{built_css_rule, custom_rule, rule, width_rule};
use crate::support::values::target;
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn decomposed_background_shorthand_resets_color_and_tile_scalars() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("background", "background-color"),
            declaration("tileWidth", "background-size"),
            declaration("tileHeight", "background-size"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut background_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    background_rule["declarations"] = json!([{
        "cssProperty":"background","important":false,
        "longhands":[{"cssProperty":"background-position","value":{"kind":"unresolved","text":"0 0","reason":"Cannot determine style value locally from built CSS"}}],
        "omittedLonghandResets":[
            {"cssProperty":"background-color","value":{"kind":"color","value":"#00000000"}},
            {"cssProperty":"background-image","value":{"kind":"fillLayers","layers":[]}},
            {"cssProperty":"background-size","value":{"kind":"keyword","value":"auto"}}
        ],
        "from":{"syntax":"stylesheet","text":"background:0 0","location":location()}
    }]);
    let expanded = expand(&model(root, vec![background_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(target.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Background
            && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == "#00000000")
    }), "{target:#?}");
    assert!(
        !target.style.iter().any(|declaration| matches!(
            declaration.property,
            sm::StyleProperty::TileWidth | sm::StyleProperty::TileHeight
        )),
        "background-size:auto has no explicit tile scalar: {target:#?}"
    );
}

fn raw_background_rule(id: &str, css_property: &str, order: u32, text: &str) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        css_property,
        vec![
            json!({"cssProperty":css_property,"value":{"kind":"unresolved","text":text,"reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    )
}

fn fill_layers(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
        .map(|declaration| &declaration.value)
}

#[test]
fn built_background_clip_completes_the_background_model_property() {
    let mut clip_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    clip_rule["declarations"] = json!([{
        "cssProperty":"background-clip","important":false,
        "longhands":[{"cssProperty":"background-clip","value":{"kind":"keyword","value":"padding-box"}}],
        "omittedLonghandResets":[],
        "from":{"syntax":"stylesheet","text":"background-clip:padding-box","location":location()}
    }]);
    let target_decl = declaration("backgroundClip", "background-clip");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![clip_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::BackgroundClip
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "padding-box")
        }),
        "background-clip must be representable independently of image fill layers: {target:#?}"
    );
}

#[test]
fn substituted_background_image_parses_as_fill_layers() {
    let dot = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--dot",
        json!({"kind":"color","value":"#ffffff14"}),
    );
    let image = raw_background_rule(
        "r2",
        "background-image",
        2,
        "radial-gradient(var(--dot) 1px, transparent 1px)",
    );
    let target_decl = declaration("fillLayers", "background-image");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![dot, image], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let Some(sm::StyleValue::FillLayers { layers }) = fill_layers(&target) else {
        panic!("fill layers did not resolve: {target:#?}")
    };
    assert_eq!(layers.len(), 1);
    assert!(
        matches!(&layers[0].paint, sm::FillPaint::RadialGradient { stops, .. } if stops.len() == 2),
        "{layers:#?}"
    );
}

#[test]
fn independent_background_size_composes_with_the_winning_image_layers() {
    let color = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--c",
        json!({"kind":"color","value":"#ff0000ff"}),
    );
    let size = custom_rule(
        "r2",
        "shell",
        2,
        false,
        None,
        "--s",
        json!({"kind":"length","value":20.0,"unit":"px"}),
    );
    let image = raw_background_rule(
        "r3",
        "background-image",
        3,
        "linear-gradient(var(--c) 1px, transparent 1px)",
    );
    let size_rule = raw_background_rule("r4", "background-size", 4, "var(--s) var(--s)");
    let target_decl = declaration("fillLayers", "background-image");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![color, size, image, size_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let Some(sm::StyleValue::FillLayers { layers }) = fill_layers(&target) else {
        panic!("fill layers did not resolve: {target:#?}")
    };
    assert_eq!(layers.len(), 1);
    assert!(
        layers[0].size
            == Some(sm::FillSize::Explicit {
                width: Some(sm::LengthSum::px(20.0)),
                height: Some(sm::LengthSum::px(20.0)),
            }),
        "{layers:#?}"
    );
}

#[test]
fn inline_background_longhands_compose_with_the_stylesheet_layers() {
    // css-3: an inline blend mode over stylesheet images, and inline images under a
    // stylesheet blend mode, both blend.
    let inline = |text: &str| {
        let mut input = dui_css::cascade::BackgroundInput::default();
        for piece in text.split(';') {
            if let Some((name, value)) = piece.split_once(':') {
                input.push(name.trim(), value.trim());
            }
        }
        let values = dui_css::cascade::compose_background(&input);
        let value = values
            .into_iter()
            .find(|(property, _)| *property == sm::StyleProperty::FillLayers)
            .map(|(_, value)| value)
            .expect("fill layers");
        json!({
            "property":"fillLayers",
            "value":serde_json::to_value(value).expect("value"),
            "from":{"syntax":"inline","text":text,"location":location()},
        })
    };
    let layers = |rules: Vec<Value>, inline_text: &str| {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![
                declaration("fillLayers", "background-image"),
                inline(inline_text),
            ],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(&model(root, rules, vec![]), Some(800.0));
        let values: Vec<_> = target(&expanded.model)
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::FillLayers)
            .map(|declaration| declaration.value.clone())
            .collect();
        let Some(sm::StyleValue::FillLayers { layers }) = values.last() else {
            panic!("{values:#?}")
        };
        layers.clone()
    };
    let images = "linear-gradient(red, red), linear-gradient(blue, blue)";
    let blended = layers(
        vec![built_css_rule("r1", 1, "background-image", images)],
        "background-blend-mode: screen",
    );
    assert_eq!(blended.len(), 2, "{blended:#?}");
    assert!(
        blended
            .iter()
            .all(|layer| layer.blend_mode == Some(sm::FillBlendMode::Screen)),
        "{blended:#?}"
    );
    let kept = layers(
        vec![built_css_rule("r1", 1, "background-blend-mode", "screen")],
        &format!("background-image: {images}"),
    );
    assert!(
        kept.iter()
            .all(|layer| layer.blend_mode == Some(sm::FillBlendMode::Screen)),
        "{kept:#?}"
    );
    // The shorthand does not reset the blend mode either; an explicit one wins.
    let shorthand = layers(
        vec![built_css_rule("r1", 1, "background-blend-mode", "screen")],
        "background: linear-gradient(red, red)",
    );
    assert_eq!(shorthand[0].blend_mode, Some(sm::FillBlendMode::Screen));
    let explicit = layers(
        vec![built_css_rule("r1", 1, "background-blend-mode", "screen")],
        "background: linear-gradient(red, red); background-blend-mode: normal",
    );
    assert_eq!(explicit[0].blend_mode, Some(sm::FillBlendMode::Normal));
    // An inline image keeps the size, place and repetition of the stylesheet, except what
    // the block declares, and the `background` shorthand resets them (CSS Backgrounds 3 §2.10).
    let placed = || {
        vec![
            built_css_rule("r1", 1, "background-size", "cover"),
            built_css_rule("r2", 2, "background-repeat", "no-repeat"),
            built_css_rule("r3", 3, "background-position", "50% 100%"),
        ]
    };
    let once = Some(sm::FillRepeat {
        x: sm::FillRepeatMode::NoRepeat,
        y: sm::FillRepeatMode::NoRepeat,
    });
    let photo = layers(placed(), "background-image: url(a.png)");
    assert_eq!(photo[0].size, Some(sm::FillSize::Cover), "{photo:#?}");
    assert_eq!(photo[0].repeat, once, "{photo:#?}");
    let place = photo[0].position.as_ref().expect("position");
    assert_eq!((place.x.alignment, place.y.alignment), (0.5, 1.0));
    let sized = layers(
        placed(),
        "background-image: url(a.png); background-size: contain",
    );
    assert_eq!(sized[0].size, Some(sm::FillSize::Contain), "{sized:#?}");
    assert_eq!(sized[0].repeat, once, "{sized:#?}");
    let reset = layers(placed(), "background: url(a.png)");
    assert_eq!(reset[0].size, Some(sm::FillSize::Auto), "{reset:#?}");
    // Without a rule the initial values stand.
    let unrelated = built_css_rule("r1", 1, "background-attachment", "scroll");
    let alone = layers(vec![unrelated], "background-image: url(a.png)");
    assert_eq!(alone[0].size, Some(sm::FillSize::Auto), "{alone:#?}");
    assert_eq!(alone[0].clip, Some(sm::FillBox::BorderBox), "{alone:#?}");
}

#[test]
fn background_blend_mode_reaches_each_fill_layer_and_survives_the_shorthand() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("fillLayers", "background-image")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rules = vec![
        built_css_rule("r1", 1, "background-blend-mode", "multiply, screen"),
        // The background shorthand does not reset background-blend-mode.
        built_css_rule(
            "r2",
            2,
            "background",
            "linear-gradient(red, blue), url(b.png) #808080",
        ),
    ];
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    let value = target(&expanded.model)
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
        .map(|declaration| declaration.value.clone());
    let Some(sm::StyleValue::FillLayers { layers }) = &value else {
        panic!("{value:#?}")
    };
    // Painter order: the url() layer is the bottom one; the first listed mode is the top.
    assert_eq!(
        layers[1].blend_mode,
        Some(sm::FillBlendMode::Multiply),
        "{layers:#?}"
    );
    assert_eq!(
        layers[0].blend_mode,
        Some(sm::FillBlendMode::Screen),
        "{layers:#?}"
    );
    // The value is modeled, so it is neither unmodeled nor unresolved (css-2).
    let node = target(&expanded.model);
    assert!(
        !node
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "background-blend-mode"),
        "{:#?}",
        node.unmodeled_style
    );
    assert!(
        !node
            .unresolved_style
            .iter()
            .any(|entry| entry.css_property.as_deref() == Some("background-blend-mode")),
        "{:#?}",
        node.unresolved_style
    );
}

#[test]
fn one_substituted_keyword_reaches_the_layer_aligned_longhands() {
    // css-1: `background-blend-mode: var(--b)` with one keyword, and the same for
    // `background-repeat`.
    let layers = |rules: Vec<Value>| {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("fillLayers", "background-image")],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(&model(root, rules, vec![]), Some(800.0));
        match target(&expanded.model)
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
            .map(|declaration| declaration.value.clone())
        {
            Some(sm::StyleValue::FillLayers { layers }) => layers,
            other => panic!("{other:#?}"),
        }
    };
    let image = || {
        built_css_rule(
            "r0",
            0,
            "background-image",
            "linear-gradient(red, red), linear-gradient(blue, blue)",
        )
    };
    let blended = layers(vec![
        image(),
        built_css_rule("r1", 1, "--b", "screen"),
        built_css_rule("r2", 2, "background-blend-mode", "var(--b)"),
    ]);
    assert!(
        blended
            .iter()
            .all(|layer| layer.blend_mode == Some(sm::FillBlendMode::Screen)),
        "{blended:#?}"
    );
    let repeated = layers(vec![
        image(),
        built_css_rule("r1", 1, "--r", "no-repeat"),
        built_css_rule("r2", 2, "background-repeat", "var(--r)"),
    ]);
    let plain = layers(vec![
        image(),
        built_css_rule("r2", 2, "background-repeat", "no-repeat"),
    ]);
    assert_eq!(repeated, plain);
}

#[test]
fn background_size_keywords_compose_into_layer_sizes_without_axis_scalars() {
    for (raw, expected) in [("contain", "contain"), ("cover", "cover")] {
        let color = custom_rule(
            "r0",
            "shell",
            1,
            false,
            None,
            "--c",
            json!({"kind":"color","value":"#ff0000ff"}),
        );
        let image = raw_background_rule(
            "r1",
            "background-image",
            2,
            "linear-gradient(var(--c) 1px, transparent 1px)",
        );
        // Production built CSS types `background-size: contain` into a bare keyword
        // declaration, so the rule carries the typed form rather than unresolved text.
        let mut size_rule = raw_background_rule("r2", "background-size", 3, raw);
        size_rule["declarations"][0]["longhands"] = json!([
            {"cssProperty":"background-size","value":{"kind":"keyword","value":raw}}
        ]);
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![
                declaration("fillLayers", "background-image"),
                declaration("tileWidth", "background-size"),
                declaration("tileHeight", "background-size"),
            ],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = model(root, vec![color, image, size_rule], vec![]);
        let expanded = expand(&source, Some(800.0));
        let target = target(&expanded.model);
        let Some(sm::StyleValue::FillLayers { layers }) = fill_layers(&target) else {
            panic!("fill layers did not resolve: {target:#?}")
        };
        assert_eq!(layers.len(), 1);
        let kind = match &layers[0].size {
            Some(sm::FillSize::Contain) => "contain",
            Some(sm::FillSize::Cover) => "cover",
            other => panic!("expected {expected} layer size, got {other:#?}"),
        };
        assert_eq!(kind, expected);
        // CSS Backgrounds 3 §3.9 scales both axes jointly for the keywords, so no
        // per-axis tile scalar may survive as an unmodeled keyword.
        for scalar in [sm::StyleProperty::TileWidth, sm::StyleProperty::TileHeight] {
            assert!(
                !target.style.iter().any(|declaration| {
                    declaration.property == scalar
                        && matches!(&declaration.value, sm::StyleValue::Keyword { .. })
                }),
                "{raw} must not leave a keyword tile scalar: {target:#?}"
            );
        }
        for unresolved in &target.unresolved_style {
            assert!(
                !unresolved.text.contains("background-size"),
                "{raw} must not stay unresolved: {unresolved:#?}"
            );
        }
        for unmodeled in &target.unmodeled_style {
            assert!(
                !unmodeled.text.contains("background-size"),
                "{raw} must not stay unmodeled: {unmodeled:#?}"
            );
        }
    }
}
