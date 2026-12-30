//! The reference page of a scene, written from CSS alone: it takes nothing from the adapter.
use super::{Decl, Node, Val, px, word as keyword};
use std::fmt::Write;

/// The CSS name of a keyword that the model spells in its own way.
pub fn word(value: &str) -> &str {
    match value {
        "start" => "flex-start",
        "end" => "flex-end",
        "spaceBetween" => "space-between",
        "spaceAround" => "space-around",
        "spaceEvenly" => "space-evenly",
        "baseline-middle" => "-webkit-baseline-middle",
        other => other,
    }
}

/// The CSS name of a property that is one CSS property.
fn name(property: &str) -> String {
    match property {
        "background" => "background-color".to_owned(),
        "direction" => "flex-direction".to_owned(),
        "marginEnd" => "margin-inline-end".to_owned(),
        "marginStart" => "margin-inline-start".to_owned(),
        "grow" => "flex-grow".to_owned(),
        "shrink" => "flex-shrink".to_owned(),
        "wrap" => "flex-wrap".to_owned(),
        "strokeDashArray" => "stroke-dasharray".to_owned(),
        "strokeDashOffset" => "stroke-dashoffset".to_owned(),
        _ => {
            let mut name = String::new();
            for sign in property.chars() {
                if sign.is_ascii_uppercase() {
                    name.push('-');
                }
                name.push(sign.to_ascii_lowercase());
            }
            name
        }
    }
}

/// These make one CSS value together.
const JOINED: [&str; 6] = [
    "dotColor",
    "dotRadius",
    "tileWidth",
    "tileHeight",
    "transformOriginX",
    "transformOriginY",
];

/// The value that counts, the last one. CSS has no `inherit` for a part of a value, so that
/// takes the one of the parent.
fn winner<'a>(style: &'a [Decl], parent: &'a [Decl], property: &str) -> Option<&'a Val> {
    let last = |style: &'a [Decl]| style.iter().rev().find(|decl| decl.property == property);
    let own = &last(style)?.value;
    if *own == keyword("inherit") {
        last(parent).map(|decl| &decl.value)
    } else {
        Some(own)
    }
}

fn css(style: &[Decl], parent: &[Decl]) -> String {
    let plain = style.iter().filter(|decl| !JOINED.contains(&decl.property));
    let mut lines: Vec<String> = plain
        .map(|decl| format!("{}: {}", name(decl.property), decl.value.css))
        .collect();
    let of = |property: &str| winner(style, parent, property).map(|value| value.css.as_str());
    if let (Some(color), Some(radius)) = (of("dotColor"), of("dotRadius")) {
        lines.push(format!(
            "background-image: radial-gradient(circle at center, {color} 0, {color} {radius}, \
             transparent {radius}, transparent 100%)"
        ));
    }
    if let (Some(width), Some(height)) = (of("tileWidth"), of("tileHeight")) {
        lines.push(format!("background-size: {width} {height}"));
    }
    if let (Some(x), Some(y)) = (of("transformOriginX"), of("transformOriginY")) {
        lines.push(format!("transform-origin: {x} {y}"));
    }
    lines.join("; ")
}

pub fn html(root: &Node) -> String {
    let mut out = String::new();
    write(root, &[], &mut out);
    out
}

fn write(node: &Node, parent: &[Decl], out: &mut String) {
    if node.tag.is_empty() {
        out.push_str(node.text);
        return;
    }
    let _ = write!(out, "<{}", node.tag);
    for (name, value) in &node.attributes {
        let _ = write!(out, " {name}=\"{value}\"");
    }
    let _ = write!(out, " style=\"{}\">", css(&node.style, parent));
    for child in &node.children {
        write(child, &node.style, out);
    }
    let _ = write!(out, "</{}>", node.tag);
}

/// A dash pattern in px.
pub fn dashes(lengths: &[f64]) -> Val {
    let model: Vec<_> = lengths
        .iter()
        .map(|value| serde_json::json!({ "value": value, "unit": "px" }))
        .collect();
    let css: Vec<_> = lengths.iter().map(|value| px(*value).css).collect();
    Val {
        model: serde_json::json!({ "kind": "dashPattern", "dashes": model }),
        css: css.join(" "),
    }
}

pub fn scale(by: f64) -> Val {
    Val {
        model: serde_json::json!({
            "kind": "transforms", "operations": [{ "scale": { "x": by, "y": by } }],
        }),
        css: format!("scale({by})"),
    }
}
