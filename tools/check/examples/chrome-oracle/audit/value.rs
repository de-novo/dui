//! What a declaration of the model says a browser must compute.

use super::{
    fill,
    style::{Declarations, FontSize, Screen, length},
};
use crate::js::{self, items, number_or, number_text};
use serde_json::Value;

/// The CSS property that carries a model property, in the spelling of CSSOM.
pub fn css_property(property: &str) -> &str {
    match property {
        "background" => "backgroundColor",
        "direction" => "flexDirection",
        "paddingStart" => "paddingLeft",
        "paddingEnd" => "paddingRight",
        "marginStart" => "marginLeft",
        "marginEnd" => "marginRight",
        same => same,
    }
}

/// Chrome computes the used value of these, not the declared one.
const USED_VALUES: [&str; 19] = [
    "display",
    "width",
    "height",
    "minWidth",
    "minHeight",
    "maxWidth",
    "maxHeight",
    "top",
    "right",
    "bottom",
    "left",
    "marginTop",
    "marginBottom",
    "marginStart",
    "marginEnd",
    "flexBasis",
    "dotRadius",
    "tileWidth",
    "tileHeight",
];

const LONGHANDS: [(&str, &[&str]); 8] = [
    (
        "borderColor",
        &[
            "borderTopColor",
            "borderRightColor",
            "borderBottomColor",
            "borderLeftColor",
        ],
    ),
    (
        "borderStyle",
        &[
            "borderTopStyle",
            "borderRightStyle",
            "borderBottomStyle",
            "borderLeftStyle",
        ],
    ),
    (
        "borderWidth",
        &[
            "borderTopWidth",
            "borderRightWidth",
            "borderBottomWidth",
            "borderLeftWidth",
        ],
    ),
    ("gap", &["rowGap", "columnGap"]),
    ("inset", &["top", "right", "bottom", "left"]),
    (
        "margin",
        &["marginTop", "marginRight", "marginBottom", "marginLeft"],
    ),
    ("overflow", &["overflowX", "overflowY"]),
    (
        "padding",
        &["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"],
    ),
];

/// A shorthand row is redundant when every longhand it decomposes into is active:
/// those longhands are audited independently, so dropping the duplicate unresolved
/// shorthand cannot hide a wrong or missing longhand value. If any longhand is absent,
/// keep the shorthand row because it is the only remaining evidence for that axis.
pub fn is_redundant(declaration: &Value, active: &Declarations<'_>) -> bool {
    declaration["value"]["kind"] == "unresolved"
        && LONGHANDS.iter().any(|(shorthand, longhands)| {
            declaration["property"] == *shorthand
                && longhands.iter().all(|name| active.contains_key(name))
        })
}

#[derive(Debug, PartialEq)]
pub enum Expected {
    Value(String),
    Unresolved,
    NotComparable(&'static str),
}

fn text(value: &Value, root: f64, font: Option<f64>, percent_of_font: bool) -> Option<String> {
    match value["kind"].as_str()? {
        "keyword" | "color" | "number" => Some(js::text(&value["value"])),
        "length" => {
            length(value, root, font, percent_of_font).map(|px| format!("{}px", number_text(px)))
        }
        _ => None,
    }
}

fn is_inherit(value: &Value) -> bool {
    value["kind"] == "keyword" && value["value"] == "inherit"
}

fn is_percent(value: &Value) -> bool {
    value["kind"] == "length" && value["unit"] == "percent"
}

fn specified(size: Option<FontSize>) -> Option<f64> {
    size.map(|size| size.specified)
}

/// The value of an `inherit` at the nearest ancestor that declares the property.
fn inherited(screen: &Screen<'_>, node: usize, property: &str, percent: bool) -> Expected {
    for ancestor in screen.chain(node).skip(1) {
        let declared = items(&screen.nodes[ancestor].value["style"])
            .iter()
            .rfind(|item| item["property"] == property)
            .map(|item| &item["value"])
            .filter(|value| value["kind"] != "unresolved" && !is_inherit(value));
        if let Some(value) = declared {
            let sized = if property == "fontSize" {
                screen.nodes[ancestor].parent
            } else {
                Some(ancestor)
            };
            let font = specified(screen.font_size(sized));
            return text(value, screen.root_font, font, percent).map_or(
                Expected::NotComparable("inherit through parent"),
                Expected::Value,
            );
        }
    }
    Expected::NotComparable("inherit without a proven parent value")
}

pub fn expected(screen: &Screen<'_>, node: usize, declaration: &Value) -> Expected {
    let property = declaration["property"].as_str().unwrap_or_default();
    let value = &declaration["value"];
    let root = screen.root_font;
    if property == "fontSize"
        && let Some(size) = FontSize::recorded(declaration)
    {
        return Expected::Value(format!("{}px", number_text(size.computed)));
    }
    if value["kind"] == "unresolved" {
        return Expected::Unresolved;
    }
    if property == "fillLayers" && value["kind"] == "fillLayers" {
        return fill::text(value, root).map_or(
            Expected::NotComparable("unsupported fill layer"),
            Expected::Value,
        );
    }
    if USED_VALUES.contains(&property) {
        return Expected::NotComparable("used value");
    }
    let percent = matches!(property, "fontSize" | "lineHeight" | "letterSpacing");
    if is_percent(value) && !percent {
        return Expected::NotComparable("percent");
    }
    if is_inherit(value) {
        return inherited(screen, node, property, percent);
    }
    let own = || screen.font_size(Some(node));
    if property == "lineHeight" && value["kind"] == "number" {
        let factor = number_or(&value["value"], f64::NAN);
        return own().map_or(
            Expected::NotComparable("unitless line-height without font size"),
            |size| Expected::Value(format!("{}px", number_text(factor * size.computed))),
        );
    }
    let font = if property == "fontSize" {
        specified(screen.font_size(screen.nodes[node].parent))
    } else if property == "lineHeight" && is_percent(value) {
        own().map(|size| size.computed)
    } else {
        specified(own())
    };
    let radius = property.starts_with("border") && property.ends_with("Radius");
    if radius && length(value, root, font, false).is_some_and(|px| px > 1_000_000.) {
        return Expected::NotComparable("browser-clamped circular radius");
    }
    text(value, root, font, percent).map_or(
        Expected::NotComparable("unsupported model value"),
        Expected::Value,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::collect_model;
    use serde_json::json;

    fn declare(property: &str, value: Value) -> Value {
        json!({"property":property, "value":value})
    }

    fn length(value: f64, unit: &str) -> Value {
        json!({"kind":"length", "value":value, "unit":unit})
    }

    #[test]
    fn values_a_browser_does_not_echo_are_not_compared() {
        let inherit = json!({"kind":"keyword", "value":"inherit"});
        let root = json!({"kind":"element", "tag":"div", "style":[
            declare("color", json!({"kind":"unresolved"})),
            declare("letterSpacing", length(2., "em")),
        ], "children":[{"kind":"element", "tag":"code", "style":[]}]});
        let nodes = collect_model(&root);
        let screen = Screen::new(&Value::Null, &Value::Null, &nodes);
        for (property, value, expected) in [
            ("width", length(1., "px"), Err("used value")),
            ("rowGap", length(1., "percent"), Err("percent")),
            (
                "borderTopLeftRadius",
                length(9e6, "px"),
                Err("browser-clamped circular radius"),
            ),
            ("borderTopLeftRadius", length(0.5, "rem"), Ok("8px")),
            (
                "lineHeight",
                json!({"kind":"number", "value":2}),
                Err("unitless line-height without font size"),
            ),
            ("rowGap", length(1., "em"), Err("unsupported model value")),
            (
                "color",
                inherit.clone(),
                Err("inherit without a proven parent value"),
            ),
            ("letterSpacing", inherit, Ok("32px")),
            (
                "fillLayers",
                json!({"kind":"fillLayers"}),
                Err("unsupported fill layer"),
            ),
            ("opacity", json!({"kind":"number", "value":0.5}), Ok("0.5")),
        ] {
            let expected = match expected {
                Ok(text) => Expected::Value(text.to_owned()),
                Err(reason) => Expected::NotComparable(reason),
            };
            let declaration = declare(property, value);
            assert_eq!(
                super::expected(&screen, 1, &declaration),
                expected,
                "{property}"
            );
        }
    }

    #[test]
    fn an_unresolved_shorthand_counts_only_without_its_longhands() {
        let gap = declare("gap", json!({"kind":"unresolved"}));
        let resolved = declare("gap", length(1., "px"));
        let both = Declarations::from([("rowGap", &gap), ("columnGap", &gap)]);
        assert!(is_redundant(&gap, &both));
        assert!(!is_redundant(&resolved, &both));
        assert!(!is_redundant(&gap, &Declarations::from([("rowGap", &gap)])));
    }
}
