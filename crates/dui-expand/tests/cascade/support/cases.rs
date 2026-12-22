//! Models expanded in one call.

use crate::support::model::{
    border_target_style, class, close_static_document, declaration, element, keyframe_var_panel,
    location, model, model_components, nested_target, style_object_custom,
};
use crate::support::rules::{custom_rule, keyframe_var_source, rule, var_value_rule, width_rule};
use crate::support::values::target;
use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn expand_with_execution(
    source: &sm::SourceModel,
    width: Option<f64>,
    settled_execution: bool,
) -> dui_expand::ExpandedModel {
    expand_with_media(
        source,
        width,
        settled_execution,
        MediaEnvironment::default(),
    )
}

pub(crate) fn expand_with_media(
    source: &sm::SourceModel,
    width: Option<f64>,
    settled_execution: bool,
    media: MediaEnvironment,
) -> dui_expand::ExpandedModel {
    expand_model(
        source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: width.map(|width| Viewport {
                width,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media,
            }),
            root_font_size: None,
            settled_execution,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion")
}

pub(crate) fn expand(source: &sm::SourceModel, width: Option<f64>) -> dui_expand::ExpandedModel {
    expand_with_execution(source, width, false)
}

pub(crate) fn expand_with_container_sizes(
    source: &sm::SourceModel,
    width: Option<f64>,
    proven_container_inline_sizes: BTreeMap<String, f64>,
) -> dui_expand::ExpandedModel {
    expand_model(
        source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: width.map(|width| Viewport {
                width,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes,
        },
    )
    .expect("expansion")
}

pub(crate) fn case(ast: Value) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let target_node = element(
        "target@0",
        "div",
        "card w-[700px]",
        vec![],
        vec![target_decl],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule("r1", ast, 1, 42.0)], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

pub(crate) fn border_logical_case(rules: Vec<Value>) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        rules,
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

pub(crate) fn custom_width_case_with_registrations(
    rules: Vec<Value>,
    registrations: Vec<sm::BuiltCssRegisteredProperty>,
) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        rules,
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = registrations;
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

pub(crate) fn custom_width_case(rules: Vec<Value>) -> (dui_expand::ExpandedModel, sm::Element) {
    custom_width_case_with_registrations(rules, vec![])
}

pub(crate) fn border_case(rules: Vec<Value>) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_node = element("target@0", "div", "card", vec![], border_target_style());
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

pub(crate) fn custom_length_substitution_case(
    model_property: &str,
    css_property: &str,
    value_text: &str,
    custom_values: Vec<(&str, &str)>,
) -> sm::Element {
    let target_decl = declaration(model_property, css_property);
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut rules = Vec::new();
    for (index, (name, raw)) in custom_values.iter().enumerate() {
        rules.push(custom_rule(
            &format!("r-custom-{index}"),
            "shell",
            index as u32 + 1,
            false,
            None,
            name,
            json!({"kind":"unresolved","text":raw,"reason":"Cannot determine style value locally from built CSS"}),
        ));
    }
    rules.push(var_value_rule(
        "r-value",
        rules.len() as u32 + 1,
        css_property,
        value_text,
    ));
    let source = model(root, rules, vec![]);
    target(&expand(&source, Some(800.0)).model)
}

pub(crate) fn inline_custom_width_case(
    rules: Vec<Value>,
    inline_value: &str,
) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    style_object_custom(&mut target_node, "--x", inline_value);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, rules, vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

pub(crate) fn container_query_width_clamp_case(
    extra_rules: Vec<Value>,
    query_min_width: f64,
) -> sm::Element {
    container_query_width_clamp_case_with_values(
        extra_rules,
        query_min_width,
        InputValues::default(),
    )
}

pub(crate) fn container_query_width_clamp_case_with_values(
    extra_rules: Vec<Value>,
    query_min_width: f64,
    values: InputValues,
) -> sm::Element {
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        rule(
            "r-type",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 2, false),
            "container-type",
            vec![
                json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
            ],
            json!(null),
        ),
        rule(
            "r-display",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 3, false),
            "display",
            vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
            json!(null),
        ),
    ];
    rules.extend(extra_rules);
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        20,
        42.0,
    );
    queried["containers"] = json!([{
        "query":format!("(min-width: {query_min_width}px)"),
        "minWidth":{"value":query_min_width,"unit":"px"},
    }]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values,
            viewport: Some(Viewport {
                width: 800.0,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    nested_target(&expanded.model, &[0, 0])
}

pub(crate) fn wrap_case(rules: &[(&str, &str, &str, bool)]) -> dui_expand::ExpandedModel {
    let leaf = element("leaf@0", "span", "leaf", vec![], vec![]);
    let heading = element("heading@0", "h1", "title", vec![leaf], vec![]);
    let root = element("root@0", "section", "shell", vec![heading], vec![]);
    let rules = rules
        .iter()
        .enumerate()
        .map(|(i, &(class_name, name, value, important))| {
            let mut r = rule(
                &format!("r{i}"),
                "test",
                json!({"compounds":[class(&[class_name])]}),
                ([0, 1, 0],
                None,
                i as u32,
                important),
                name,
                vec![],
                json!({"kind":"keyword","value":value}),
            );
            r["declarations"][0]["from"]["text"] = json!(format!("{name}:{value}"));
            if name == "text-wrap" {
                if matches!(value, "wrap" | "nowrap") {
                    r["declarations"][0]["longhands"] = json!([
                        {"cssProperty":"text-wrap-mode","value":{"kind":"keyword","value":value}}
                    ]);
                    r["declarations"][0]["omittedLonghandResets"] = json!([
                        {"cssProperty":"text-wrap-style","value":{"kind":"keyword","value":"greedy"}}
                    ]);
                } else if matches!(value, "balance" | "pretty") {
                    r["declarations"][0]["longhands"] = json!([
                        {"cssProperty":"text-wrap-style","value":{"kind":"keyword","value":value}}
                    ]);
                    r["declarations"][0]["omittedLonghandResets"] = json!([
                        {"cssProperty":"text-wrap-mode","value":{"kind":"keyword","value":"wrap"}}
                    ]);
                } else if matches!(value, "initial" | "inherit" | "unset" | "revert" | "revert-layer") {
                    r["declarations"][0]["longhands"] = json!([
                        {"cssProperty":"text-wrap-mode","value":{"kind":"keyword","value":value}},
                        {"cssProperty":"text-wrap-style","value":{"kind":"keyword","value":value}}
                    ]);
                }
            }
            r
        })
        .collect();
    expand(&model(root, rules, vec![]), Some(390.0))
}

pub(crate) fn compiled_variable_case(css: &str, legacy: bool, inline: Vec<Value>) -> sm::Element {
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("compiled CSS");
    let mut cascade = dui_css::parse_file(&sheet).model;
    if legacy {
        cascade.keyframes[0].properties_unknown = true;
    }
    let card = element("card@0", "div", "card", vec![], inline);
    let panel = element("panel@0", "section", "panel", vec![card], vec![]);
    let root = element("root@0", "main", "root", vec![panel], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(cascade);
    nested_target(
        &expand_with_execution(&source, Some(390.0), true).model,
        &[0, 0],
    )
}

pub(crate) fn expand_stylesheet(css: &str, classes: &[&str]) -> Vec<sm::Element> {
    expand_stylesheet_with_media(css, classes, MediaEnvironment::default())
}

pub(crate) fn expand_stylesheet_with_media(
    css: &str,
    classes: &[&str],
    media: MediaEnvironment,
) -> Vec<sm::Element> {
    let sheet =
        dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let children = classes
        .iter()
        .enumerate()
        .map(|(index, class)| element(&format!("case@{index}"), "div", class, vec![], vec![]))
        .collect();
    let root = element("root@0", "main", "", children, vec![]);
    let mut source = model_components(
        vec![json!({"id": "root", "name": "root", "location": location(), "root": root})],
        vec![],
        vec![],
    );
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(cascade);
    let expanded = expand_with_media(&source, Some(1440.0), false, media);
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    root.children
        .iter()
        .map(|child| match child {
            sm::Node::Element(element) => element.clone(),
            _ => panic!("element"),
        })
        .collect()
}

/// The panel with an inline style, as a style object without an order, or as an executed
/// element, which also keeps its style text.
pub(crate) fn inline_panel(css: &str, inline: &str, executed: bool) -> sm::Element {
    let mut source = keyframe_var_source(css);
    let sm::Node::Element(root) = &mut source.components[0].root else {
        panic!("root");
    };
    let sm::Node::Element(panel) = &mut root.children[0] else {
        panic!("panel");
    };
    let properties: serde_json::Map<String, Value> = dui_css::split_declarations(inline)
        .into_iter()
        .filter_map(|piece| piece.split_once(':'))
        .map(|(name, value)| {
            let mut upper = false;
            let mut key = String::new();
            for c in name.trim().chars() {
                match (c, upper) {
                    ('-', _) => upper = true,
                    (c, true) => {
                        key.push(c.to_ascii_uppercase());
                        upper = false;
                    }
                    (c, false) => key.push(c),
                }
            }
            (key, json!({"kind":"literal","value":value.trim()}))
        })
        .collect();
    let style = json!({"kind":"object","properties":properties});
    panel.props.insert(
        "style".into(),
        serde_json::from_value(style).expect("style object"),
    );
    if executed {
        panel.props.insert(
            "data-dui-execution-inline-style".into(),
            serde_json::from_value(json!({"kind":"literal","value":inline})).expect("style text"),
        );
    }
    keyframe_var_panel(&source)
}
