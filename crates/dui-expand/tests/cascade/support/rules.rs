//! JSON of stylesheet rules, keyframes and stylesheets.

use crate::support::model::{
    class, close_static_document, element, element_with_props, location, model, model_components,
};
use dui_core::source_model as sm;
use serde_json::{Value, json};

pub(crate) fn rule(
    id: &str,
    selector: &str,
    ast: Value,
    (specificity, layer, order, important): ([u32; 3], Option<&str>, u32, bool),
    css_property: &str,
    longhands: Vec<Value>,
    value: Value,
) -> Value {
    let mut rule = json!({
        "id":id,"selector":selector,"selectorAst":ast,"specificity":specificity,
        "sourceOrder":order,"important":important,
        "declarations":[{"cssProperty":css_property,"important":important,"longhands":longhands,
            "from":{"syntax":"stylesheet","text":format!("{css_property}:x"),"location":location()}}],
    });
    if let Some(layer) = layer {
        rule["layer"] = json!(layer);
    }
    if longhands.is_empty() {
        rule["declarations"][0]["longhands"] = json!([{"cssProperty":css_property,"value":value}]);
    }
    if css_property.starts_with("--") {
        let raw = rule["declarations"][0]["longhands"][0]["value"].clone();
        rule["declarations"][0]["from"]["text"] =
            json!(format!("{css_property}:{}", custom_value_raw_text(&raw)));
    }
    rule
}

pub(crate) fn width_rule(id: &str, ast: Value, order: u32, width: f64) -> Value {
    rule(
        id,
        "test",
        ast,
        ([0, 1, 0], None, order, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})],
        json!(null),
    )
}

pub(crate) fn keyframes(name: &str, properties: &[&str]) -> Value {
    json!({
        "name":name,
        "sourceOrder":1,
        "properties":properties,
        "location":location(),
    })
}

pub(crate) fn grid_rule(id: &str, order: u32, css_property: &str, raw: &str) -> Value {
    let source = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}: {raw};"),
        location: serde_json::from_value(location()).expect("location"),
    };
    let declaration = dui_css::expand_declaration(css_property, raw, false, source);
    let longhands = declaration
        .longhands
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .expect("longhands");
    rule(
        id,
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        css_property,
        longhands,
        json!(null),
    )
}

pub(crate) fn logical_length_rule(
    id: &str,
    css_property: &str,
    order: u32,
    important: bool,
    layer: Option<&str>,
    width: f64,
) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], layer, order, important),
        css_property,
        vec![
            json!({"cssProperty":css_property,"value":{"kind":"length","value":width,"unit":"px"}}),
        ],
        json!(null),
    )
}

pub(crate) fn border_width_value(
    target: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

pub(crate) fn parsed_class_css_rule(
    id: &str,
    order: u32,
    class_name: &str,
    css_property: &str,
    raw: &str,
) -> Value {
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}:{raw};"),
        location: serde_json::from_value(location()).expect("location"),
    };
    let declaration = dui_css::expand_declaration(css_property, raw, false, from);
    let declaration = serde_json::to_value(declaration).expect("declaration json");
    json!({
        "id":id,
        "selector":format!(".{class_name}"),
        "selectorAst":{"compounds":[class(&[class_name])]},
        "specificity":[0,1,0],
        "sourceOrder":order,
        "important":false,
        "declarations":[declaration],
    })
}

pub(crate) fn parsed_css_rule(id: &str, order: u32, css_property: &str, raw: &str) -> Value {
    parsed_class_css_rule(id, order, "card", css_property, raw)
}

pub(crate) fn border_reset_rule() -> Value {
    let zero = || json!({"kind":"length","value":0,"unit":"px"});
    rule(
        "r1-reset",
        "*",
        json!({"compounds":[{"universal":true}]}),
        ([0, 0, 0], Some("base"), 1, false),
        "border",
        vec![
            json!({"cssProperty":"border-top-width","value":zero()}),
            json!({"cssProperty":"border-right-width","value":zero()}),
            json!({"cssProperty":"border-bottom-width","value":zero()}),
            json!({"cssProperty":"border-left-width","value":zero()}),
            json!({"cssProperty":"border-top-style","value":{"kind":"keyword","value":"solid"}}),
            json!({"cssProperty":"border-right-style","value":{"kind":"keyword","value":"solid"}}),
            json!({"cssProperty":"border-bottom-style","value":{"kind":"keyword","value":"solid"}}),
            json!({"cssProperty":"border-left-style","value":{"kind":"keyword","value":"solid"}}),
        ],
        json!(null),
    )
}

fn custom_value_raw_text(value: &Value) -> String {
    match value.get("kind").and_then(Value::as_str) {
        Some("length") => format!(
            "{}{}",
            value
                .get("value")
                .and_then(Value::as_f64)
                .unwrap_or_default(),
            value.get("unit").and_then(Value::as_str).unwrap_or("px")
        ),
        Some("number") | Some("keyword") | Some("color") => value
            .get("value")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                value
                    .get("value")
                    .and_then(Value::as_f64)
                    .map(|v| v.to_string())
            })
            .unwrap_or_default(),
        Some("unresolved") => value
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

pub(crate) fn custom_rule(
    id: &str,
    class_name: &str,
    order: u32,
    important: bool,
    layer: Option<&str>,
    name: &str,
    value: Value,
) -> Value {
    let ast = if class_name == "shell" {
        json!({"compounds":[{"tag":"html"}]})
    } else {
        json!({"compounds":[class(&[class_name])]})
    };
    let mut out = rule(
        id,
        "test",
        ast,
        ([0, 1, 0], layer, order, important),
        name,
        vec![json!({"cssProperty":name,"value":value})],
        json!(null),
    );
    out["declarations"][0]["from"]["text"] =
        json!(format!("{name}:{}", custom_value_raw_text(&value)));
    out
}

pub(crate) fn var_value_rule(id: &str, order: u32, css_property: &str, text: &str) -> Value {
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

pub(crate) fn var_width_rule(id: &str, order: u32, text: &str) -> Value {
    var_value_rule(id, order, "width", text)
}

pub(crate) fn registered_property(
    name: &str,
    syntax: &str,
    inherits: bool,
    initial_value: Option<&str>,
) -> sm::BuiltCssRegisteredProperty {
    sm::BuiltCssRegisteredProperty {
        name: name.into(),
        syntax: syntax.into(),
        inherits,
        initial_value: initial_value.map(str::to_owned),
        location: sm::Location {
            file: "src/test.tsx".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        },
    }
}

pub(crate) fn uncertain_universal_custom_rule(
    id: &str,
    order: u32,
    name: &str,
    value: Value,
) -> Value {
    let mut rule = rule(
        id,
        "test",
        json!({"compounds":[{"universal":true}]}),
        ([0, 0, 0], None, order, false),
        name,
        vec![json!({"cssProperty":name,"value":value})],
        json!(null),
    );
    rule["matchLimits"] = json!(["supports"]);
    rule
}

pub(crate) fn keyframe_var_source(css: &str) -> sm::SourceModel {
    let sheet =
        dui_css::StylesheetFile::parse("styles/compiled.css", css.into()).expect("stylesheet");
    let panel = element_with_props(
        "panel@0",
        "div",
        json!({
            "className":{"kind":"literal","value":"panel"},
            "data-state":{"kind":"literal","value":"closed"},
            "hidden":{"kind":"literal","value":""},
        }),
        vec![],
    );
    let root = element_with_props("root@0", "main", json!({}), vec![panel]);
    let mut source = model_components(
        vec![json!({"id":"root","name":"root","location":location(),"root":root})],
        vec![],
        vec![],
    );
    source.extractor.name = "dui-lang-html".into();
    let mut css_file = source.files[0].clone();
    css_file.path = "styles/compiled.css".into();
    source.files.push(css_file);
    source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
    close_static_document(&mut source);
    source
}

pub(crate) fn pending_border_rule(id: &str, order: u32, text: &str) -> Value {
    let longhands = ["top", "right", "bottom", "left"]
        .into_iter()
        .flat_map(|side| {
            ["width", "style", "color"].map(move |part| {
                json!({"cssProperty":format!("border-{side}-{part}"),"value":{"kind":"unresolved","text":text,"reason":"CSS custom property substitution is required before shorthand decomposition"}})
            })
        })
        .collect::<Vec<_>>();
    let mut rule = rule(
        id,
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        "border",
        longhands,
        json!(null),
    );
    rule["declarations"][0]["from"]["text"] = json!(format!("border:{text};"));
    rule
}

/// One built rule whose declaration is expanded exactly as extraction expands it.
pub(crate) fn built_css_rule(id: &str, order: u32, css_property: &str, text: &str) -> Value {
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}:{text}"),
        location: serde_json::from_value(location()).expect("location"),
    };
    let declaration = dui_css::expand_declaration(css_property, text, false, from);
    let mut rule = width_rule(id, json!({"compounds":[class(&["card"])]}), order, 0.0);
    rule["declarations"] = json!([serde_json::to_value(declaration).expect("declaration")]);
    rule
}

pub(crate) fn with_unknown_sheets(mut source: sm::SourceModel, sheets: Value) -> sm::SourceModel {
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade table")
        .unknown_sheets = serde_json::from_value(sheets).expect("unknown sheets");
    source
}

pub(crate) fn unbounded_unknown_sheet() -> Value {
    json!([{"position":0,"href":"https://styles.example.invalid/remote.css",
        "reason":"stylesheet link does not resolve to a readable local artifact"}])
}

pub(crate) fn container_clamp_rule(order: u32, property: &str, value: Value) -> Value {
    rule(
        &format!("r-{property}"),
        ".container",
        json!({"compounds":[class(&["container"])]}),
        ([0, 1, 0], None, order, false),
        property,
        vec![json!({"cssProperty":property,"value":value})],
        json!(null),
    )
}

pub(crate) fn generated_source(css: &str) -> sm::SourceModel {
    let sheet =
        dui_css::StylesheetFile::parse("styles/compiled.css", css.into()).expect("stylesheet");
    let child = element("glyph", "i", "glyph", vec![], vec![]);
    let mut source = model(
        element("panel", "div", "panel", vec![child], vec![]),
        vec![],
        vec![],
    );
    source.extractor.name = "dui-lang-html".into();
    let mut css_file = source.files[0].clone();
    css_file.path = "styles/compiled.css".into();
    source.files.push(css_file);
    source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
    source
}

pub(crate) fn unused_width_rule() -> Value {
    width_rule(
        "r-0-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    )
}
