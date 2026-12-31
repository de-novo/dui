//! Unresolved declarations use the box, text and list examples of src/fixture/scenes.ts.
//! Only the default disc and unresolved markers of src/fixture/list-markers.ts occur here.
use super::fixture::{box_scene, color, decl, keyword, location, model, px, standard_spec, text};
use crate::Result;
use dui_core::source_model::{LengthUnit, StyleValue};
use serde_json::{Value, json};

pub(super) fn handles(cell: &Value) -> bool {
    cell["group"] == "style"
        && (cell["value"]["kind"] == "unresolved"
            || (cell["value"]["unit"] == "percent"
                && matches!(
                    cell["property"].as_str(),
                    Some(
                        "borderWidth"
                            | "borderLeftWidth"
                            | "borderRightWidth"
                            | "borderTopWidth"
                            | "borderBottomWidth"
                            | "backdropBlur"
                            | "shadowX"
                            | "shadowY"
                            | "shadowBlur"
                            | "shadowSpread"
                            | "elevation"
                    )
                )))
}

fn unresolved(property: &str, value: &Value) -> Result<StyleValue> {
    let auto = match property {
        "outlineStyle" => Some(
            "outline-style auto draws the platform-dependent focus ring whose appearance is not proven",
        ),
        "outlineColor" => Some(
            "outline-color auto computes to currentColor unless outline-style is auto; the platform accent color is not proven",
        ),
        _ => None,
    };
    Ok(StyleValue::Unresolved {
        text: value["text"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if auto.is_some() {
                    "auto".into()
                } else {
                    format!("{property}: unresolved fixture")
                }
            }),
        reason: value["reason"]
            .as_str()
            .or(auto)
            .unwrap_or("cell fixture")
            .into(),
        refinement: value
            .get("refinement")
            .cloned()
            .map(serde_json::from_value)
            .transpose()?,
    })
}

fn element(id: &str, tag: &str, style: &[Value], children: &[Value]) -> Value {
    let mut node = json!({"kind":"element","id":id,"tag":tag,"location":location()});
    if !style.is_empty() {
        node["style"] = json!(style);
    }
    node["children"] = json!(children);
    node
}

fn marker(property: &str) -> Value {
    let missing = json!({"kind":"unresolved","reason":"cell fixture"});
    let position = if property == "listStylePosition" {
        missing.clone()
    } else {
        json!({"kind":"outside"})
    };
    let content = if matches!(property, "listStyleType" | "listStyleImage") {
        missing
    } else {
        json!({"kind":"text","text":"• ","counterStyle":"disc"})
    };
    let normal = keyword("normal");
    json!({"position":position,"content":content,"font":{
 "kind":"resolved","family":keyword("serif"),"size":px(20.),"weight":normal,"style":normal,
 "letterSpacing":normal,"lineHeight":normal,"whiteSpace":keyword("pre"),
 "textTransform":keyword("none"),"variantNumeric":keyword("tabular-nums")},"location":location()})
}

fn scene(property: &str, last: Value) -> Value {
    let mut root = vec![
        decl("width", px(160.)),
        decl("height", px(100.)),
        decl("fontSize", px(20.)),
    ];
    let background = decl("background", color("#eeeeee"));
    let child = match property {
        "listStyleType" | "listStylePosition" | "listStyleImage" => {
            root.push(decl("fontFamily", keyword("serif")));
            let mut item = element(
                "target",
                "li",
                &[background, last],
                &[text("target", "Item")],
            );
            item["marker"] = marker(property);
            let mut other = element("other", "li", &[], &[text("other", "Next")]);
            other["marker"] = marker("");
            element(
                "list",
                "ul",
                &[
                    decl("marginTop", px(0.)),
                    decl("marginBottom", px(0.)),
                    decl("paddingStart", px(28.)),
                ],
                &[item, other],
            )
        }
        "textDecorationThickness" => element(
            "target",
            "div",
            &[
                decl("width", px(120.)),
                background,
                decl("fontSize", px(20.)),
                decl("textDecorationLine", keyword("underline")),
                last,
            ],
            &[text("target", "Ag jy\nMoon lines")],
        ),
        _ => return box_scene(vec![last], vec![text("target", "Ag\nMoon")]),
    };
    root.push(decl("color", color("#111111")));
    model(element("root", "div", &root, &[child]))
}

pub(super) fn draw(cell: &Value) -> Result<Value> {
    let id = cell["id"].as_str().ok_or("missing placeholder id")?;
    let property = cell["property"]
        .as_str()
        .ok_or("missing placeholder property")?;
    let (value, mapping) = if cell["value"]["kind"] == "unresolved" {
        (
            unresolved(property, &cell["value"])?,
            "reference page draws an explicit labelled unresolved placeholder",
        )
    } else {
        (
            StyleValue::Length {
                value: 30.,
                unit: LengthUnit::Percent,
            },
            "reference page reports a percentage the property has no base for and draws a labelled placeholder",
        )
    };
    let model = scene(property, decl(property, value));
    let assertions = ["#d97706", "#fff7ed"].map(|color| json!({"type":"rectColor","color":color}));
    let spec = standard_spec(id, "", "", &assertions, &[]);
    Ok(json!({"cell":id,"model":model,"spec":spec,"mapping":mapping}))
}
