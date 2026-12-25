//! The styles that the text of a drawing depends on. An executed page gives every element all of
//! its computed styles; a copy of a drawing needs only these.

use crate::is_inherited;
use dui_core::source_model as sm;
use serde::{
    Deserialize,
    de::value::{Error, StrDeserializer},
};
use std::{cell::RefCell, collections::HashMap};

/// The styles that the writer asks for by their name, beside those that become an attribute of
/// their element.
const READ_BY_NAME: [&str; 24] = [
    "transform",
    "transformOriginX",
    "transformOriginY",
    "transformReferenceBox",
    "offsetPath",
    "offsetDistance",
    "offsetRotateMode",
    "offsetRotateAngle",
    "offsetAnchorX",
    "offsetAnchorY",
    "pathTrimStart",
    "pathTrimEnd",
    "pathTrimOffset",
    "overflowX",
    "overflowY",
    "display",
    "visibility",
    "opacity",
    "fontSize",
    "fontVariationAxes",
    "vectorViewBox",
    "clipShape",
    "maskLayers",
    "filter",
];

/// Whether the text of a drawing depends on a style of its element `tag`.
pub(crate) fn reads_style(tag: &str, property: &str) -> bool {
    thread_local! {
        /// The answers so far, by tag and property: a page asks for each style of each shape.
        static KNOWN: RefCell<HashMap<String, HashMap<String, bool>>> = RefCell::default();
    }
    KNOWN.with_borrow_mut(|known| {
        if let Some(reads) = known.get(tag).and_then(|tag| tag.get(property)) {
            return *reads;
        }
        let reads = is_read(tag, property);
        let of_tag = known.entry(tag.to_owned()).or_default();
        of_tag.insert(property.to_owned(), reads);
        reads
    })
}

/// Whether the text of a drawing depends on a style of its element `tag` or, by inheritance, of
/// what is in it.
pub(crate) fn needs_style(tag: &str, property: &str) -> bool {
    is_inherited(property) || reads_style(tag, property)
}

fn is_read(tag: &str, property: &str) -> bool {
    if READ_BY_NAME.contains(&property) {
        return true;
    }
    // Whether a style becomes an attribute depends on the element and not on the value.
    let zero = sm::StyleValue::Number { value: 0.0 };
    sm::StyleProperty::deserialize(StrDeserializer::<Error>::new(property))
        .is_ok_and(|property| dui_layout::svg_style(tag, property, &zero, |_| None).is_some())
}

/// The drawing without the styles that its text does not depend on.
#[cfg(test)]
pub(crate) fn read_styles_only(node: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    let mut node = node.clone();
    let tag = node["tag"].as_str().unwrap_or_default().to_owned();
    if let Some(style) = node.get_mut("style").and_then(Value::as_array_mut) {
        style.retain(|own| reads_style(&tag, own["property"].as_str().unwrap_or_default()));
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            *child = read_styles_only(child);
        }
    }
    node
}

#[cfg(test)]
mod tests {
    use super::reads_style;
    use serde_json::{Value, json};

    /// The elements of a drawing that differ in the styles they take.
    const TAGS: [&str; 16] = [
        "svg",
        "g",
        "use",
        "path",
        "rect",
        "image",
        "text",
        "tspan",
        "stop",
        "marker",
        "clipPath",
        "mask",
        "linearGradient",
        "pattern",
        "filter",
        "feFlood",
    ];

    fn element(tag: &str, style: &Value, children: Vec<Value>) -> Value {
        let literal = |value: Value| json!({"kind": "literal", "value": value});
        json!({"kind": "element", "tag": tag, "style": style, "children": children, "props": {
            "id": literal(json!("a")), "opacity": literal(json!(0.5)),
            "fill": literal(json!("none")), "stroke": literal(json!("red")),
            "x": literal(json!(1)), "y": literal(json!(2)),
            "width": literal(json!(8)), "height": literal(json!(4)),
            "viewBox": literal(json!("0 0 8 4")), "font-size": literal(json!(7)),
            "overflow": literal(json!("visible"))}})
    }

    #[test]
    fn no_style_that_a_copy_leaves_out_changes_the_text() {
        let schema = include_str!("../../../../schemas/source-model.v1.schema.json");
        let schema: Value = serde_json::from_str(schema).expect("schema");
        let properties = schema["$defs"]["styleProperty"]["enum"].as_array();
        let properties = properties.into_iter().flatten().filter_map(Value::as_str);
        let left_out = |tag: &'static str| {
            let properties = properties.clone();
            properties.filter(move |property| !reads_style(tag, property))
        };
        let values = [
            json!({"kind": "keyword", "value": "none"}),
            json!({"kind": "keyword", "value": "inherit"}),
            json!({"kind": "number", "value": 0.5}),
            json!({"kind": "length", "value": 3, "unit": "px"}),
            json!({"kind": "color", "value": "#ff0000"}),
        ];
        let env = crate::RenderEnv::default();
        let none = json!([]);
        for tag in TAGS {
            let text = |style: &Value, root: &Value| {
                let drawing = element("svg", root, vec![element(tag, style, Vec::new())]);
                let env = (&env, (None, Vec::new()));
                crate::svg_files::serialized_inline_svg_in_box(&drawing, None, env.0, env.1)
            };
            let plain = text(&none, &none);
            for property in left_out(tag) {
                for value in &values {
                    let style = json!([{"property": property, "value": value}]);
                    assert_eq!(text(&style, &none), plain, "{property} on {tag}: {value}");
                }
            }
            for property in left_out("svg") {
                let style = json!([{"property": property, "value": values[2]}]);
                assert_eq!(text(&none, &style), plain, "{property} on the drawing");
            }
        }
        assert!(left_out("path").count() > 300);
        assert!(reads_style("path", "fillPaint") && !reads_style("path", "backgroundColor"));
    }
}
