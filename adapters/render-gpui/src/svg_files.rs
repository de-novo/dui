//! Inline SVG serialized to an SVG file for the rasterizer: attributes and declarations, the
//! drawing's viewBox, the fallback font and the rasterizer's options.

use crate::{
    RenderEnv, condition_applies, eval_expr, inline_svg, literal_prop, shared, text_content,
};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeMap;

pub(crate) fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn svg_attr_name(name: &str) -> Option<String> {
    Some(match name {
        "xlinkHref" | "xlink:href" => "href".into(),
        "style" | "xmlns" | "className" | "onClick" | "onPointerDown" | "onMouseDown" => {
            return None;
        }
        // SVG has no attributes in other namespaces, nor any that names them.
        _ if has_foreign_prefix(name) => return None,
        _ => dui_layout::svg_attribute_name(name),
    })
}

/// Whether a name is one of another namespace than SVG's: what stands in front of its colon is
/// neither `xlink` nor `xml`.
pub(crate) fn has_foreign_prefix(name: &str) -> bool {
    name.split_once(':')
        .is_some_and(|(prefix, _)| !matches!(prefix, "xlink" | "xml"))
}

/// The typed vector style of one declaration on an inline SVG element.
pub(crate) fn svg_declaration(
    tag: &str,
    declaration: &Value,
    font_size: f64,
    env: &RenderEnv,
) -> Option<dui_layout::SvgStyle> {
    use serde::Deserialize;
    let property =
        dui_core::source_model::StyleProperty::deserialize(declaration.get("property")?).ok()?;
    let mut value = declaration.get("value")?;
    // A token carries the value it resolved to.
    while value["kind"] == "token" {
        value = value.get("resolved")?;
    }
    // The rasterizer inherits from the elements above, attributes included.
    if value["kind"] == "keyword" && value["value"] == "inherit" {
        return Some(dui_layout::SvgStyle::Inert);
    }
    let value = dui_core::source_model::StyleValue::deserialize(value).ok()?;
    let style = dui_layout::svg_style(tag, property, &value, |length| {
        dui_layout::paint_length_px(
            length,
            dui_layout::Size2 {
                width: env.width.into(),
                height: env.height.into(),
            },
            env.root_font_size.into(),
            env.font_scale.into(),
            Some(font_size),
        )
    })?;
    Some(match style {
        // The names of the fonts that stand for the generic families here.
        dui_layout::SvgStyle::Attribute("font-family", stack) => {
            dui_layout::SvgStyle::Attribute("font-family", shared::svg_font_family(&stack))
        }
        other @ (dui_layout::SvgStyle::Attribute(..)
        | dui_layout::SvgStyle::Inert
        | dui_layout::SvgStyle::Unsupported(_)) => other,
    })
}

/// The SVG attribute a style becomes on this element.
pub(crate) fn svg_attribute_of(node: &Value, property: &str) -> Option<&'static str> {
    use dui_core::source_model::{StyleProperty, StyleValue};
    use serde::Deserialize;
    let property = StyleProperty::deserialize(serde::de::value::StrDeserializer::<
        serde::de::value::Error,
    >::new(property))
    .ok()?;
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    // A paint takes `none`, a length `auto` and the others a number.
    [
        StyleValue::Keyword {
            value: "none".into(),
        },
        StyleValue::Keyword {
            value: "auto".into(),
        },
        StyleValue::Number { value: 0.0 },
    ]
    .iter()
    .find_map(
        |value| match dui_layout::svg_style(tag, property, value, |_| None)? {
            dui_layout::SvgStyle::Attribute(name, _) => Some(name),
            dui_layout::SvgStyle::Inert | dui_layout::SvgStyle::Unsupported(_) => None,
        },
    )
}

fn last_declaration<'a>(node: &'a Value, property: &str) -> Option<&'a Value> {
    let style = node.get("style").and_then(Value::as_array)?;
    style.iter().rfind(|item| item["property"] == property)
}

/// Whether the element has `property` only as the copy of an inherited value, which an
/// executed page writes on every element. The declaring element speaks for it.
pub(crate) fn is_inherited_copy(node: &Value, property: &str) -> bool {
    last_declaration(node, property).is_some_and(|item| item["provenance"] == "inherited")
}

/// A declaration of an element below the root of a drawing, as the rasterizer has to read it.
/// The rasterizer inherits by itself, and an element a `use` instantiates takes the styles and
/// the color of the `use` (SVG 2 §5.6.2): a copy of an inherited value is left out, and a
/// paint with the element's own color says so.
pub(crate) fn inside_drawing(declaration: &Value) -> Option<Cow<'_, Value>> {
    match declaration["provenance"].as_str() {
        Some("inherited") => None,
        Some("current-color") => {
            let mut own = declaration.clone();
            own["value"] = serde_json::json!({"kind": "keyword", "value": "currentColor"});
            Some(Cow::Owned(own))
        }
        Some(_) | None => Some(Cow::Borrowed(declaration)),
    }
}

/// Whether `property` is the untyped copy of the `d` attribute. The rasterizer reads the
/// attribute, whose path data is no CSS value (SVG 2 §9.3).
pub(crate) fn is_outline_attribute(node: &Value, property: &str) -> bool {
    property == "pathData"
        && last_declaration(node, property).is_some_and(|item| {
            let outline = node["props"]["d"]["value"].as_str();
            outline.is_some_and(|outline| item["value"]["text"] == outline.trim())
        })
}

/// Winning declarations of a vector element in this environment, with the font size its
/// own `em` lengths use.
pub(crate) fn svg_declarations<'a>(node: &'a Value, env: &RenderEnv) -> (Vec<&'a Value>, f64) {
    let declarations: Vec<&Value> = node["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|declaration| condition_applies(declaration.get("when"), env))
        .collect();
    let font_size = declarations
        .iter()
        .rev()
        .find(|declaration| {
            declaration["property"] == "fontSize" && declaration["value"]["unit"] == "px"
        })
        .and_then(|declaration| declaration["value"]["value"].as_f64())
        .unwrap_or(env.root_font_size.into());
    (declarations, font_size)
}

pub(crate) fn svg_dom_id(node: &Value) -> Option<String> {
    if let Some(id) = literal_prop(node, "id").and_then(|value| match value {
        Value::String(text) if !text.is_empty() => Some(text),
        Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)
        | Value::Object(_) => None,
    }) {
        return Some(id);
    }
    let id = node.get("id").and_then(Value::as_str)?;
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hasher);
    Some(format!("dui-svg-{:x}", hasher.finish()))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn serialize_svg_node(
    node: &Value,
    out: &mut String,
    depth: usize,
    env: &RenderEnv,
    text_parent: bool,
    color: Option<u32>,
    walk: &mut inline_svg::SvgWalk,
    scope: inline_svg::SvgScope,
) -> Result<(), String> {
    if depth > 32 {
        return Err("inline SVG nesting is deeper than the renderer bound".to_owned());
    }
    if node.get("kind").and_then(Value::as_str) == Some("text") {
        return text_node(node, out, text_parent);
    }
    if node.get("kind").and_then(Value::as_str) != Some("element") {
        return Err("inline SVG contains a non-element node".to_owned());
    }
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    if left_out_element(node, tag, env)? {
        return Ok(());
    }
    let (declarations, font_size) = svg_declarations(node, env);
    // Chrome treats a reference to a resource that is `display: none` as missing, while
    // the rasterizer would still use it, so the resource is left out.
    if depth > 0 && inline_svg::hidden_resource(tag, &declarations) {
        return Ok(());
    }
    // A broken filter can hide its source or leave dangling primitive inputs.
    // Skip it as a unit, including references that precede the definition.
    if tag == "filter" && unresolved_filter(node, env, walk) {
        if let Some(id) = svg_dom_id(node) {
            walk.omitted_filters.insert(id);
        }
        return Ok(());
    }
    let mut attrs = literal_attributes(node)?;
    style_references(node, &mut attrs)?;
    let dom_id = svg_dom_id(node);
    let element = inline_svg::SvgElement {
        tag,
        depth,
        declarations: &declarations,
        font_size,
        env,
        scope,
        dom_id: dom_id.as_deref(),
    };
    inline_svg::apply_transform(element, walk, &mut attrs);
    inline_svg::offset::apply(element, walk, &mut attrs);
    declared_attributes(
        node,
        (tag, depth),
        (&declarations, font_size),
        env,
        &mut attrs,
    );
    if let Some(id) = attrs
        .get("filter")
        .and_then(|text| text.trim().strip_prefix("url("))
        .and_then(|text| text.strip_suffix(')'))
        .and_then(|text| text.trim().trim_matches(['\'', '"']).strip_prefix('#'))
        && walk.omitted_filters.contains(id)
    {
        attrs.remove("filter");
    }
    outermost_attributes(depth, &declarations, (tag, color), walk, &mut attrs);
    let anchor = inline_svg::text_anchor::resolve(tag, &mut attrs, scope.anchor);
    let aligned = inline_svg::text_anchor::align(tag, &mut attrs, scope.aligned);
    inline_svg::trim_attributes(&declarations, &mut attrs, dom_id.as_deref(), walk);
    let wrapper = if depth > 0 {
        inline_svg::instance_group(tag, &mut attrs, walk)
    } else {
        None
    };
    // After the wrapper took what it draws: the sibling shares the element's own attributes.
    let fixed_stroke = inline_svg::stroke_apart::split(tag, &mut attrs, dom_id.as_deref(), walk);
    let marked = inline_svg::arc_markers::marked(&attrs, scope.marked);
    let markers = inline_svg::arc_markers::split(tag, &mut attrs, marked, walk);
    let linear_light = inline_svg::linear_light::inherit(&attrs, scope.linear_light);
    inline_svg::linear_light::record(tag, &attrs, walk);
    if let Some(moved) = &wrapper {
        out.push_str("<g");
        write_attributes(moved.iter().map(|(attr, text)| (attr, text)), out);
        out.push('>');
    }
    write_start_tag(node, (tag, depth), attrs, walk, out)?;
    let children = child_nodes(node);
    let elsewhere = match depth {
        0 => env.page_references.used_by(node),
        _ => &[],
    };
    if children.is_empty() {
        out.push_str("/>");
    } else {
        out.push('>');
        let mut child_scope = scope.child(node, tag).seen_as(node, &declarations, env);
        child_scope.anchor = anchor;
        child_scope.aligned = aligned;
        child_scope.marked = marked;
        child_scope.linear_light = linear_light;
        let stops = inline_svg::linear_light::begin(tag, linear_light, walk, out);
        if depth == 0 && svg_viewbox(node).is_none() {
            child_scope.viewport = walk.root_box;
        }
        copies(elsewhere, (env, color), walk, child_scope, out);
        serialize_children(children, (tag, depth), (env, color), walk, child_scope, out)?;
        inline_svg::linear_light::finish(stops, out, walk);
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
    }
    out.push_str(fixed_stroke.as_deref().unwrap_or_default());
    out.push_str(markers.as_deref().unwrap_or_default());
    if wrapper.is_some() {
        out.push_str("</g>");
    }
    if depth == 0 {
        return inline_svg::needs_no_dropped(out, walk);
    }
    Ok(())
}

fn unresolved_filter(node: &Value, env: &RenderEnv, walk: &mut inline_svg::SvgWalk) -> bool {
    let mut unresolved = false;
    for step in child_nodes(node) {
        let tag = step["tag"].as_str().unwrap_or_default();
        let property = match tag {
            "feFlood" | "feDropShadow" => "filterFloodColor",
            "feDiffuseLighting" | "feSpecularLighting" => "filterLightingColor",
            _ => continue,
        };
        let (declarations, size) = svg_declarations(step, env);
        if let Some(winner) = declarations
            .iter()
            .rev()
            .find(|d| d["property"] == property)
            && let Some(dui_layout::SvgStyle::Unsupported(reason)) =
                svg_declaration(tag, winner, size, env)
        {
            walk.issues.push((property.into(), reason.into()));
            unresolved = true;
        }
    }
    unresolved
}

fn child_nodes(node: &Value) -> &[Value] {
    node["children"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// A text node: its text inside a text element, nothing when it is only white space
/// elsewhere, and an error otherwise.
fn text_node(node: &Value, out: &mut String, text_parent: bool) -> Result<(), String> {
    let text = text_content(node).map_err(|error| error.to_owned())?;
    if text_parent {
        out.push_str(&xml_escape(&text));
        return Ok(());
    }
    if text.trim().is_empty() {
        return Ok(());
    }
    Err("inline SVG text is not supported by the exact serializer".to_owned())
}

/// Whether the element is left out of the drawing (inert, or a gradient whose stop color
/// is an unresolved custom property), or an error for an element that cannot be drawn.
fn left_out_element(node: &Value, tag: &str, env: &RenderEnv) -> Result<bool, String> {
    if inline_svg::inert_node(node, tag, env) {
        return Ok(true);
    }
    if tag == "style" {
        return Err("an SVG style sheet the cascade has not read is not drawn".to_owned());
    }
    if !dui_layout::is_svg_content_tag(tag) {
        return Err(format!(
            "inline SVG element {tag} is not supported by the exact serializer"
        ));
    }
    // usvg would turn an unresolved custom property into a black stop. Leave
    // this paint server unavailable, preserving the reference and other shapes.
    Ok(matches!(tag, "linearGradient" | "radialGradient")
        && node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|child| {
                child["tag"] == "stop"
                    && !svg_declarations(child, env).0.iter().any(|declaration| {
                        declaration["property"] == "gradientStopColor"
                            && declaration["value"]["kind"] == "color"
                    })
                    && ["stop-color", "stopColor"].iter().any(|key| {
                        literal_prop(child, key).is_some_and(|v| {
                            v.as_str()
                                .is_some_and(|s| s.to_ascii_lowercase().contains("var("))
                        })
                    })
            }))
}

/// The element's own attributes, proven and scalar, without event handlers.
fn literal_attributes(node: &Value) -> Result<BTreeMap<String, String>, String> {
    let mut attrs = BTreeMap::new();
    let Some(props) = node.get("props").and_then(Value::as_object) else {
        return Ok(attrs);
    };
    for (name, expr) in props {
        let Some(attr) = svg_attr_name(name) else {
            continue;
        };
        if attr.starts_with("on") {
            continue;
        }
        let Some(value) = eval_expr(expr) else {
            return Err(format!("inline SVG attribute {name} is unproven"));
        };
        let text = match value {
            Value::String(text) => text,
            Value::Number(number) => number.to_string(),
            Value::Bool(value) => value.to_string(),
            Value::Null | Value::Array(_) | Value::Object(_) => {
                return Err(format!("inline SVG attribute {name} is not scalar"));
            }
        };
        if !attr
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || (attr == "href" && !text.starts_with('#'))
        {
            return Err(format!("unsupported inline SVG attribute {name}"));
        }
        // SVG 2 href takes precedence over its legacy xlink alias.
        if name == "href" || !attrs.contains_key(&attr) {
            attrs.insert(attr, text);
        }
    }
    Ok(attrs)
}

/// The executed DOM can set a presentation reference through CSSOM. Keep only literal,
/// local SVG links. Never serialize an arbitrary style sheet or use unresolved
/// declaration text as paint. Typed winners apply after these.
fn style_references(node: &Value, attrs: &mut BTreeMap<String, String>) -> Result<(), String> {
    let Some(Value::Object(style)) = literal_prop(node, "style") else {
        return Ok(());
    };
    for name in REFERENCES {
        let Some(value) = style.get(name).and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = value.trim().strip_prefix("url(") else {
            continue;
        };
        let fragment = url.strip_suffix(')').map(str::trim).unwrap_or_default();
        let id = fragment
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| {
                fragment
                    .strip_prefix('\'')
                    .and_then(|v| v.strip_suffix('\''))
            })
            .unwrap_or(fragment);
        if !id.starts_with('#')
            || id.len() == 1
            || id.contains(['(', ')', '"', '\''])
            || id.contains(char::is_whitespace)
        {
            return Err(format!("inline SVG {name} requires a local fragment"));
        }
        attrs.insert(name.into(), format!("url({id})"));
    }
    Ok(())
}

/// The presentation attributes that may name another element by `url()`.
const REFERENCES: [&str; 8] = [
    "fill",
    "stroke",
    "clip-path",
    "mask",
    "filter",
    "marker-start",
    "marker-mid",
    "marker-end",
];

/// Resource links for failed-copy notices. A refused unrelated attribute must
/// not prevent inspection of a copied subtree. Keep the first spelling of
/// each link, then apply the same local style links and marker winners as SVG.
pub(crate) fn notice_links(
    node: &Value,
    declarations: &[&Value],
    font_size: f64,
    env: &RenderEnv,
) -> BTreeMap<String, String> {
    let mut attrs = BTreeMap::new();
    for (name, expr) in node["props"].as_object().into_iter().flatten() {
        let Some(attr) = svg_attr_name(name) else {
            continue;
        };
        if REFERENCES.contains(&attr.as_str())
            && !attrs.contains_key(&attr)
            && let Some(Value::String(text)) = eval_expr(expr)
        {
            attrs.insert(attr, text);
        }
    }
    // Invalid style links already refuse serialization. Keep only valid links
    // processed before a refusal when examining the failed copy itself.
    let _ = style_references(node, &mut attrs);
    let markers: Vec<_> = declarations
        .iter()
        .copied()
        .filter(|d| {
            matches!(
                d["property"].as_str(),
                Some("pathMarkerStart" | "pathMarkerMid" | "pathMarkerEnd")
            )
        })
        .collect();
    if !markers.is_empty() {
        let tag = node["tag"].as_str().unwrap_or_default();
        declared_attributes(node, (tag, 1), (&markers, font_size), env, &mut attrs);
    }
    attrs.remove("fill");
    attrs.remove("stroke");
    attrs
}

/// The typed declarations as attributes, over the element's own.
fn declared_attributes(
    node: &Value,
    (tag, depth): (&str, usize),
    (declarations, font_size): (&[&Value], f64),
    env: &RenderEnv,
    attrs: &mut BTreeMap<String, String>,
) {
    for declaration in declarations.iter().copied() {
        // The box that holds the drawing already paints the root's opacity, and the
        // layout box places and sizes the outermost drawing.
        if depth == 0 && declaration["property"] == "opacity" {
            attrs.remove("opacity");
            continue;
        }
        if depth == 0
            && [
                "width",
                "height",
                "shapeX",
                "shapeY",
                "display",
                "visibility",
            ]
            .iter()
            .any(|property| declaration["property"] == *property)
        {
            continue;
        }
        if declaration["value"]["value"] == "inherit"
            && let Some(property) = declaration["property"].as_str()
            && let Some(name) = svg_attribute_of(node, property)
        {
            attrs.remove(name);
            continue;
        }
        if let Some(dui_layout::SvgStyle::Attribute(name, text)) =
            svg_declaration(tag, declaration, font_size, env)
        {
            attrs.insert(name.into(), text);
        }
    }
}

/// The outermost drawing's color and size from the page; `overflow` of the ones inside.
fn outermost_attributes(
    depth: usize,
    declarations: &[&Value],
    (tag, color): (&str, Option<u32>),
    walk: &inline_svg::SvgWalk,
    attrs: &mut BTreeMap<String, String>,
) {
    if depth == 0
        && !attrs.contains_key("color")
        && let Some(c) = color
    {
        attrs.insert(
            "color".into(),
            if c & 255 == 255 {
                format!("#{:06x}", c >> 8)
            } else {
                format!("#{c:08x}")
            },
        );
    }
    if depth > 0 {
        inline_svg::overflow_attribute(tag, declarations, attrs);
    } else if let Some((width, height)) = walk.root_box {
        // The layout box sizes the outermost viewport; the drawing is fitted into it with
        // its `preserveAspectRatio`, as Chrome does (SVG 2 §8.2).
        attrs.insert("width".into(), width.to_string());
        attrs.insert("height".into(), height.to_string());
    }
}

fn write_attributes<'a>(
    attrs: impl IntoIterator<Item = (&'a String, &'a String)>,
    out: &mut String,
) {
    for (attr, text) in attrs {
        out.push(' ');
        out.push_str(attr);
        out.push_str("=\"");
        out.push_str(&xml_escape(text));
        out.push('"');
    }
}

/// `<tag` with its attributes, without the end of the start tag. A reference that is not
/// a local fragment is an error.
fn write_start_tag(
    node: &Value,
    (tag, depth): (&str, usize),
    attrs: BTreeMap<String, String>,
    walk: &inline_svg::SvgWalk,
    out: &mut String,
) -> Result<(), String> {
    out.push('<');
    out.push_str(tag);
    if depth == 0 {
        out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
        // SVG text inherits the text styles of the page (SVG 2 §11.2).
        for (name, text) in &walk.root_text {
            if !attrs.contains_key(*name) {
                out.push_str(&format!(" {name}=\"{}\"", xml_escape(text)));
                if *name == "font-size" && !attrs.contains_key("font-variation-settings") {
                    out.push_str(&optical_size(text));
                }
            }
        }
    }
    for (attr, text) in &attrs {
        if REFERENCES.contains(&attr.as_str())
            && text.to_ascii_lowercase().contains("url(")
            && !text
                .trim()
                .strip_prefix("url(")
                .and_then(|s| s.strip_suffix(')'))
                .is_some_and(|s| {
                    let id = s.trim().trim_matches(['\'', '"']);
                    id.starts_with('#') && !id.contains(['(', ')'])
                })
        {
            return Err(format!("inline SVG {attr} requires a local fragment"));
        }
    }
    write_attributes(&attrs, out);
    if let Some(size) = attrs.get("font-size")
        && !attrs.contains_key("font-variation-settings")
    {
        out.push_str(&optical_size(size));
    }
    if literal_prop(node, "id").is_none()
        && let Some(dom_id) = svg_dom_id(node)
    {
        out.push_str(" id=\"");
        out.push_str(&xml_escape(&dom_id));
        out.push('"');
    }
    Ok(())
}

/// The optical size that text of the size `text` asks of its font (`font-optical-sizing: auto`).
/// It stands beside every size, so both are inherited alike and the font can be chosen for it.
fn optical_size(text: &str) -> String {
    let size = text.trim().trim_end_matches("px").parse::<f32>();
    size.map_or_else(
        |_| String::new(),
        |size| format!(" font-variation-settings=\"'opsz' {size}\""),
    )
}

/// Copies of the elements this drawing uses from others, which only show where it names them.
/// One that cannot be written leaves its reference without a target, as a missing element.
fn copies(
    elements: &[Value],
    (env, color): (&RenderEnv, Option<u32>),
    walk: &mut inline_svg::SvgWalk,
    mut scope: inline_svg::SvgScope,
    out: &mut String,
) {
    if elements.is_empty() {
        return;
    }
    scope.droppable = false;
    out.push_str("<defs>");
    for element in elements {
        let mut part = String::new();
        match serialize_svg_node(element, &mut part, 1, env, false, color, walk, scope) {
            Ok(()) => out.push_str(&part),
            Err(error) => {
                let dropped = format!("an element of another drawing: {error}");
                if scope.tokens.is_some()
                    && let Some(id) = svg_dom_id(element)
                {
                    walk.failed_copies.insert(id, dropped.clone());
                } else {
                    walk.dropped_in_sight.push(dropped.clone());
                }
                walk.dropped.push(dropped);
            }
        }
    }
    out.push_str("</defs>");
}

/// The children in order; a child that fails is left out when nothing else depends on it.
fn serialize_children(
    children: &[Value],
    (tag, depth): (&str, usize),
    (env, color): (&RenderEnv, Option<u32>),
    walk: &mut inline_svg::SvgWalk,
    scope: inline_svg::SvgScope,
    out: &mut String,
) -> Result<(), String> {
    for child in children {
        let mut part = String::new();
        match serialize_svg_node(
            child,
            &mut part,
            depth + 1,
            env,
            matches!(tag, "text" | "tspan" | "textPath" | "title" | "desc"),
            color,
            walk,
            scope,
        ) {
            Ok(()) => out.push_str(&part),
            // Leaving the element out changes nothing else in the drawing.
            Err(error) if inline_svg::may_drop(scope, child) => {
                inline_svg::drop_child(child, &error, (scope, env), walk);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// The drawing serialized outside any laid-out box, as the tests read it. The painter's copy of
/// a drawing, which has only the styles that are read, must give the same text.
#[cfg(test)]
pub(crate) fn serialized_inline_svg(
    node: &Value,
    color: Option<u32>,
    env: &RenderEnv,
) -> Result<String, String> {
    let text = |node| serialized_inline_svg_in_box(node, color, env, (None, Vec::new()));
    let whole = text(node);
    assert_eq!(
        text(&inline_svg::read_styles::read_styles_only(node)),
        whole,
        "{node:#}"
    );
    whole
}

/// The drawing serialized for a laid-out content box of `root_box` CSS pixels, inheriting
/// the text styles `root_text` from the page.
pub(crate) fn serialized_inline_svg_in_box(
    node: &Value,
    color: Option<u32>,
    env: &RenderEnv,
    (root_box, root_text): (Option<(f64, f64)>, inline_svg::RootText),
) -> Result<String, String> {
    let mut out = String::new();
    serialize_svg_with(
        node,
        &mut out,
        env,
        color,
        &mut inline_svg::SvgWalk {
            root_box,
            root_text,
            ..inline_svg::SvgWalk::default()
        },
    )?;
    Ok(out)
}

/// Serialize a drawing, measuring trimmed outlines on a first pass when there are any.
pub(crate) fn serialize_svg_with(
    node: &Value,
    out: &mut String,
    env: &RenderEnv,
    color: Option<u32>,
    walk: &mut inline_svg::SvgWalk,
) -> Result<(), String> {
    let scope = inline_svg::SvgScope {
        tokens: None,
        droppable: true,
        unseen: false,
        invisible: false,
        viewport: None,
        nested: false,
        anchor: Default::default(),
        aligned: false,
        marked: false,
        linear_light: false,
    };
    serialize_svg_node(node, out, 0, env, false, color, walk, scope)?;
    // A `use` came before the element it instantiates moved its transform.
    if walk.instances.needs_second_pass() || !walk.omitted_filters.is_empty() {
        out.clear();
        walk.issues.clear();
        walk.dropped.clear();
        walk.dropped_in_sight.clear();
        walk.dropped_ids.clear();
        walk.trims.clear();
        walk.instances.restart();
        serialize_svg_node(node, out, 0, env, false, color, walk, scope)?;
    }
    if !walk.needs_measuring() {
        return Ok(());
    }
    // The second pass finds every issue of the first one again.
    walk.issues.clear();
    walk.dropped.clear();
    walk.dropped_in_sight.clear();
    walk.dropped_ids.clear();
    inline_svg::measure(out, walk);
    let measured = std::mem::take(&mut walk.issues);
    out.clear();
    serialize_svg_node(node, out, 0, env, false, color, walk, scope)?;
    walk.issues.extend(measured);
    walk.trims.clear();
    walk.box_requests.clear();
    walk.outline_requests.clear();
    Ok(())
}

pub(crate) fn svg_viewbox(node: &Value) -> Option<(f32, f32, f32, f32)> {
    // A `vectorViewBox` style replaces the authored attribute.
    let text = match inline_svg::styled_view_box(node) {
        Some(text) => text,
        None => match literal_prop(node, "viewBox")? {
            Value::String(text) => text,
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::Array(_)
            | Value::Object(_) => {
                return None;
            }
        },
    };
    let numbers = text
        .split(|character: char| character.is_whitespace() || character == ',')
        .filter_map(|part| part.parse::<f32>().ok())
        .collect::<Vec<_>>();
    if numbers.len() == 4 && numbers[2] > 0.0 && numbers[3] > 0.0 {
        Some((numbers[0], numbers[1], numbers[2], numbers[3]))
    } else {
        None
    }
}

/// The media type of glyphs the painter draws into the markup of a drawing, as PNG.
pub(crate) const LETTERS: &str = "image/x-dui-letters";

pub(crate) fn svg_options(svg: &str) -> usvg::Options<'static> {
    let mut options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            // A picture that the drawing holds itself is drawn, one behind an address is not
            // (SVG Integration §2.5). The letters are the painter's own.
            resolve_data: Box::new(|kind, data, options| {
                if kind == LETTERS {
                    return Some(usvg::ImageKind::PNG(data));
                }
                let held = usvg::ImageHrefResolver::default_data_resolver();
                match std::str::from_utf8(&data) {
                    // A drawing inside has its own need of fonts.
                    Ok(text) if text.contains("<text") => {
                        held(kind, data.clone(), &svg_options(text))
                    }
                    Ok(_) | Err(_) => held(kind, data, options),
                }
            }),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    if svg.contains("<text") {
        options.fontdb = crate::svg_fonts::fonts();
        options.font_resolver = crate::svg_fonts::resolver();
        options.font_family = shared::generic_family("");
    }
    options
}

#[cfg(test)]
mod tests;
