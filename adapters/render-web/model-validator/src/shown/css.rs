//! The reference page of a scene, written from CSS alone: it takes nothing from dui's renderer.
use super::{Decl, Node, Val, font, px, word};
use std::fmt::Write;

/// The CSS value for one that the model spells in its own way.
fn value<'a>(property: &str, value: &'a str) -> &'a str {
    let flex = matches!(
        property,
        "alignContent" | "alignItems" | "alignSelf" | "justifyContent"
    );
    match value {
        "start" if flex => "flex-start",
        "end" if flex => "flex-end",
        "crisp" => "crispEdges",
        "precise" => "geometricPrecision",
        "spaceBetween" => "space-between",
        "spaceAround" => "space-around",
        "spaceEvenly" => "space-evenly",
        "baseline-middle" => "-webkit-baseline-middle",
        "fill" => "100%",
        "fit" => "fit-content",
        "auto" if property.starts_with("max") => "none",
        "auto" if property == "fontOpticalSize" => "normal",
        "greedy" => "auto",
        name if name == font::OPTICAL.family => font::OPTICAL.reference,
        name if name == font::BOXES.family => font::BOXES.reference,
        other => other,
    }
}

fn written(decl: &Decl) -> String {
    let value = value(decl.property, &decl.value.css);
    match decl.property {
        "backdropBlur" if value != "inherit" && decl.value.model["kind"] != "filters" => {
            format!("blur({value})")
        }
        _ => value.to_owned(),
    }
}

/// The CSS name of a property that is one CSS property.
fn name(property: &str) -> String {
    match property {
        "edgeRendering" => "shape-rendering".to_owned(),
        "background" => "background-color".to_owned(),
        "direction" => "flex-direction".to_owned(),
        "marginEnd" => "margin-inline-end".to_owned(),
        "marginStart" => "margin-inline-start".to_owned(),
        "grow" => "flex-grow".to_owned(),
        "shrink" => "flex-shrink".to_owned(),
        "wrap" => "flex-wrap".to_owned(),
        "strokeDashArray" => "stroke-dasharray".to_owned(),
        "strokeDashOffset" => "stroke-dashoffset".to_owned(),
        "strokeLineJoin" => "stroke-linejoin".to_owned(),
        "paddingStart" => "padding-inline-start".to_owned(),
        "paddingEnd" => "padding-inline-end".to_owned(),
        "lineBreakStrategy" => "text-wrap-style".to_owned(),
        "clipShape" => "clip-path".to_owned(),
        "fontOpticalSize" | "fontVariationAxes" => "font-variation-settings".to_owned(),
        "fontFeatures" => "font-feature-settings".to_owned(),
        "gridColumnSpan" => "grid-column-end".to_owned(),
        "gridRowSpan" => "grid-row-end".to_owned(),
        "blendMode" => "mix-blend-mode".to_owned(),
        "backdropBlur" => "backdrop-filter".to_owned(),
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
const JOINED: [&str; 13] = [
    "maxLines",
    "blockEllipsis",
    "shadowX",
    "shadowY",
    "shadowBlur",
    "shadowSpread",
    "shadowColor",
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
    if *own == word("inherit") {
        last(parent).map(|decl| &decl.value)
    } else {
        Some(own)
    }
}

fn css(style: &[Decl], parent: &[Decl]) -> String {
    let plain = style.iter().filter(|decl| !JOINED.contains(&decl.property));
    let mut lines: Vec<String> = plain
        .map(|decl| format!("{}: {}", name(decl.property), written(decl)))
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
    let shadow = [
        "shadowX",
        "shadowY",
        "shadowBlur",
        "shadowSpread",
        "shadowColor",
    ]
    .map(of);
    if shadow.iter().any(Option::is_some) {
        let [x, y, blur, spread] = [0, 1, 2, 3].map(|part| shadow[part].unwrap_or("0px"));
        let color = shadow[4].unwrap_or("#000000");
        lines.push(format!("box-shadow: {x} {y} {blur} {spread} {color}"));
    }
    if let Some(count) = of("maxLines") {
        lines.push(if of("blockEllipsis") == Some("no-ellipsis") {
            format!("overflow-y: clip; max-height: calc({count} * 1lh)")
        } else {
            format!(
                "display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: {count}"
            )
        });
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

/// A blur, and the opacity of what it gives.
pub fn blurred(opacity: Option<f64>) -> Val {
    let radius = serde_json::json!({ "value": 8, "unit": "px" });
    let mut operations = vec![serde_json::json!({ "kind": "blur", "radius": radius })];
    let mut css = "blur(8px)".to_owned();
    if let Some(amount) = opacity {
        operations.push(serde_json::json!({ "kind": "opacity", "amount": amount }));
        let _ = write!(css, " opacity({amount})");
    }
    own(
        "filters",
        serde_json::json!({ "operations": operations }),
        &css,
    )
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

/// A value of its own kind, with the CSS that means the same.
fn own(kind: &str, mut fields: serde_json::Value, css: &str) -> Val {
    let mut model = serde_json::json!({ "kind": kind });
    if let (Some(to), Some(from)) = (model.as_object_mut(), fields.as_object_mut()) {
        to.append(from);
    }
    Val {
        model,
        css: css.to_owned(),
    }
}

/// How many tracks an item of a grid spans.
pub fn span(count: f64) -> Val {
    Val {
        css: format!("span {count}"),
        ..super::number(count)
    }
}

pub fn spacing(by: f64) -> Val {
    let side = serde_json::json!({ "kind": "dimension", "value": by, "unit": "px" });
    let sides = serde_json::json!({ "horizontal": side, "vertical": side });
    own("borderSpacing", sides, &px(by).css)
}

/// A rectangle by the distances of its edges from the top left corner of the box.
pub fn rect(top: f64, right: f64, bottom: f64, left: f64) -> Val {
    let edge = |value: f64| serde_json::json!({ "value": value, "unit": "px" });
    let edges = serde_json::json!({
        "top": edge(top), "right": edge(right), "bottom": edge(bottom), "left": edge(left),
    });
    own(
        "clipShape",
        serde_json::json!({ "clips": [{ "shape": { "rect": edges } }] }),
        &format!("rect({top}px {right}px {bottom}px {left}px)"),
    )
}

/// Columns of a grid in px.
pub fn tracks(widths: &[f64]) -> Val {
    let model: Vec<_> = widths
        .iter()
        .map(|value| serde_json::json!({ "value": value, "unit": "px" }))
        .collect();
    let css: Vec<_> = widths.iter().map(|value| px(*value).css).collect();
    own(
        "tracks",
        serde_json::json!({ "tracks": model }),
        &css.join(" "),
    )
}

/// One row of named areas.
pub fn areas(names: [&str; 3]) -> Val {
    let css = format!("'{}'", names.join(" "));
    own("gridAreas", serde_json::json!({ "rows": [names] }), &css)
}

pub fn line(name: &str) -> Val {
    own("gridLine", serde_json::json!({ "name": name }), name)
}

pub fn feature(tag: &str, value: u32) -> Val {
    own(
        "fontFeatures",
        serde_json::json!({ "settings": [{ "tag": tag, "value": value }] }),
        &format!("'{tag}' {value}"),
    )
}

/// The weight and the optical size of a variable font.
pub fn axes(optical: f64, weight: f64) -> Val {
    let axes = serde_json::json!({ "axes": [
        { "tag": "opsz", "value": optical, "origin": "optical-sizing" },
        { "tag": "wght", "value": weight, "origin": "font-matching" },
    ] });
    own(
        "fontVariationAxes",
        axes,
        &format!("'opsz' {optical}, 'wght' {weight}"),
    )
}

/// The optical size by hand, as CSS writes it.
pub fn optical(size: f64) -> Val {
    Val {
        css: format!("'opsz' {size}"),
        ..px(size)
    }
}

/// A word that CSS lacks, with what places the box there by hand.
pub fn by_hand(model: &str, css: &str) -> Val {
    Val {
        css: css.to_owned(),
        ..word(model)
    }
}

/// The same size in points, which are 4/3 of a px.
pub fn optical_points(size: f64) -> Val {
    Val {
        css: optical(size * 4.0 / 3.0).css,
        ..super::length(size, "pt")
    }
}
