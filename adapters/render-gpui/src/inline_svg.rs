//! What the inline SVG serializer needs beyond one declaration at a time: elements it may
//! leave out, transforms composed from several styles, and outline trims measured on the
//! parsed drawing.

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

use dui_core::source_model as sm;

pub(crate) mod arc_markers;
mod fixed_stroke;
pub(crate) mod linear_light;
pub(crate) mod object_box;
pub(crate) mod offset;
pub(crate) mod page_references;
pub(crate) mod read_styles;
mod stroke_alignment;
pub(crate) mod stroke_apart;
mod stroke_wave;
pub(crate) mod text_anchor;

/// Attributes of text and their values, the font families as installed names.
pub(crate) type RootText = Vec<(&'static str, String)>;

/// State shared by one serialization of an inline SVG drawing.
#[derive(Default)]
pub(crate) struct SvgWalk {
    /// Reasons for failed external copies, resolved against instances after serialization.
    pub failed_copies: BTreeMap<String, String>,
    /// Elements left out of the drawing, with the reason.
    pub dropped: Vec<String>,
    /// Those of them that would have been seen: not definitions that the drawing does not use.
    pub dropped_in_sight: Vec<String>,
    /// The ids of these elements and of what is in them.
    pub dropped_ids: Vec<String>,
    /// Local filters whose unresolved paint would change or hide the source.
    pub omitted_filters: std::collections::BTreeSet<String>,
    /// Styles the drawing cannot show, as (model property, reason).
    pub issues: Vec<(String, String)>,
    /// Elements whose outline trim needs the outline length, by DOM id.
    pub trims: Vec<String>,
    /// Measured outline lengths, by DOM id, for the second pass.
    pub lengths: BTreeMap<String, f64>,
    /// The laid-out content box of the outermost drawing, which sizes its viewport. `None`
    /// while it is not known: a root without a `viewBox` then has no known user space.
    pub root_box: Option<(f64, f64)>,
    /// What `use` elements take from the elements they instantiate.
    pub instances: dui_layout::SvgInstances,
    /// The text styles the outermost drawing inherits from the page.
    pub root_text: RootText,
    /// Elements whose transform is drawn around their own box, by DOM id, for the first
    /// pass to measure.
    pub box_requests: Vec<(String, dui_layout::SvgObjectBox)>,
    /// Measured boxes of elements as `[x, y, width, height]` in their user space, by DOM id.
    pub boxes: BTreeMap<String, [f64; 4]>,
    /// Elements whose stroke is drawn apart from a measured outline, by DOM id, for the
    /// first pass to measure.
    pub outline_requests: Vec<String>,
    /// Measured outlines in their element's user space, with the mapping from that space
    /// to the drawing's root space, by DOM id.
    pub outlines: BTreeMap<String, (usvg::tiny_skia_path::Path, usvg::tiny_skia_path::Transform)>,
    /// The stops of the gradient drawn in linear light that is being written; `None` for a
    /// stop whose color is not known here.
    pub stops: Option<Vec<Option<linear_light::Stop>>>,
}

impl SvgWalk {
    /// Whether the first pass left something to measure on its drawing.
    pub fn needs_measuring(&self) -> bool {
        !(self.trims.is_empty() && self.box_requests.is_empty() && self.outline_requests.is_empty())
    }
}

/// Measures on the first pass's drawing `svg` what the second pass needs: outline lengths,
/// the elements' own boxes and the outlines of fixed strokes.
pub(crate) fn measure(svg: &str, walk: &mut SvgWalk) {
    let trims = std::mem::take(&mut walk.trims);
    let Ok(tree) = usvg::Tree::from_str(svg, &crate::svg_options(svg)) else {
        walk.box_requests.clear();
        walk.outline_requests.clear();
        return;
    };
    outline_lengths(&tree, &trims, walk);
    object_box::measure(&tree, walk);
    stroke_apart::measure(&tree, walk);
}

/// Where an element sits in its drawing.
#[derive(Clone, Copy, Default)]
pub(crate) struct SvgScope<'a> {
    /// Only the missing-part check reads raw declarations against the model token table.
    pub tokens: Option<&'a BTreeMap<String, Value>>,
    /// Whether leaving out this element changes nothing but its own painting. Inside a
    /// resource (clip path, mask, marker, pattern, filter, gradient, symbol), a `switch` or
    /// text, the element shapes what other elements draw, so it is never left out.
    pub droppable: bool,
    /// Whether nothing of the element is seen, whatever it says itself: it is in `defs`, or in
    /// an element with `display: none` or without opacity.
    pub unseen: bool,
    /// Whether the element inherits `visibility: hidden`, which it can end for itself.
    pub invisible: bool,
    /// The user-space size of the nearest viewport.
    pub viewport: Option<(f64, f64)>,
    /// Whether the element is inside the outermost drawing rather than that drawing.
    pub nested: bool,
    /// The text anchor the element inherits.
    pub anchor: text_anchor::Anchor,
    /// Whether the text around the element has an alignment baseline of its own.
    pub aligned: bool,
    /// Whether the element inherits a marker in the middle of its outline.
    pub marked: bool,
    /// Whether the element inherits gradient interpolation in linear light.
    pub linear_light: bool,
}

impl SvgScope<'_> {
    /// The scope with what `node` says about being seen.
    pub fn seen_as(self, node: &Value, declarations: &[&Value], env: &crate::RenderEnv) -> Self {
        let own = |name: &str| match (last(declarations, name), self.tokens) {
            (Some(style), Some(tokens))
                if matches!(name, "opacity" | "visibility")
                    && style["value"]["kind"] == "token" =>
            {
                // The notice walks the original nodes, including box paint that the
                // drawing copy omits. Resolve only the values that affect sight.
                let result = crate::resolve_style_value(
                    &style["value"],
                    name,
                    &BTreeMap::new(),
                    tokens,
                    env,
                    env.root_font_size,
                    env.width,
                    0,
                );
                if let ("opacity", Ok(crate::RValue::Number(value))) = (name, &result) {
                    Value::from(*value)
                } else if let ("visibility", Ok(crate::RValue::Keyword(value))) = (name, result) {
                    Value::String(value)
                } else {
                    Value::Null
                }
            }
            (Some(style), _) => resolved_value(style)
                .map(|value| value["value"].clone())
                .unwrap_or_default(),
            (None, _) => crate::literal_prop(node, name).unwrap_or_default(),
        };
        let opacity = own("opacity");
        let opacity = opacity
            .as_f64()
            .or_else(|| opacity.as_str()?.trim().parse().ok());
        SvgScope {
            unseen: self.unseen || own("display") == "none" || opacity == Some(0.0),
            invisible: match own("visibility").as_str() {
                Some("hidden" | "collapse") => true,
                Some("visible") => false,
                Some(_) | None => self.invisible,
            },
            ..self
        }
    }

    /// The scope of the children of `node`.
    pub fn child(self, node: &Value, tag: &str) -> Self {
        // A clip path, mask or filter on a group can depend on the bounding box of all its
        // children, so none of them may be left out. The outermost drawing's own clip and
        // mask use its CSS box instead.
        let droppable = self.droppable
            && !(self.nested && group_effect(node))
            && matches!(
                tag,
                "svg"
                    | "g"
                    | "a"
                    | "defs"
                    | "path"
                    | "rect"
                    | "circle"
                    | "ellipse"
                    | "line"
                    | "polyline"
                    | "polygon"
                    | "image"
            );
        let view_box = || {
            crate::svg_viewbox(node)
                .map(|(_, _, width, height)| (f64::from(width), f64::from(height)))
        };
        let viewport = match tag {
            "svg" => {
                view_box().or_else(|| number_prop(node, "width").zip(number_prop(node, "height")))
            }
            // A symbol is sized by the `use` that instantiates it; only its view box is known
            // here. Marker and pattern content keeps the outer viewport, as Chrome does.
            "symbol" => view_box(),
            _ => self.viewport,
        };
        SvgScope {
            tokens: self.tokens,
            droppable,
            unseen: self.unseen || tag == "defs",
            invisible: self.invisible,
            viewport,
            nested: true,
            anchor: self.anchor,
            aligned: false,
            marked: self.marked,
            linear_light: self.linear_light,
        }
    }
}

/// The `viewBox` a `vectorViewBox` style without a condition gives the element, as
/// `dui_layout` writes it.
pub(crate) fn styled_view_box(node: &Value) -> Option<String> {
    let declarations: Vec<&Value> = node["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|declaration| declaration.get("when").is_none())
        .collect();
    let value = typed(last(&declarations, "vectorViewBox")?)?;
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    match dui_layout::svg_style(tag, sm::StyleProperty::VectorViewBox, &value, |_| None)? {
        dui_layout::SvgStyle::Attribute(_, text) => Some(text),
        dui_layout::SvgStyle::Inert | dui_layout::SvgStyle::Unsupported(_) => None,
    }
}

/// Whether `node` has a clip path, mask or filter from an attribute, a style object or a
/// typed style.
fn group_effect(node: &Value) -> bool {
    const ATTRIBUTES: &[&str] = &["clip-path", "clipPath", "mask", "filter"];
    let authored = ATTRIBUTES
        .iter()
        .any(|name| crate::literal_prop(node, name).is_some());
    let style_object = matches!(
        crate::literal_prop(node, "style"),
        Some(Value::Object(style)) if ATTRIBUTES.iter().any(|name| style.contains_key(*name))
    );
    let typed = node["style"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|declaration| {
            matches!(
                declaration["property"].as_str(),
                Some("clipShape" | "maskLayers" | "filter")
            )
        });
    authored || style_object || typed
}

fn number_prop(node: &Value, name: &str) -> Option<f64> {
    match crate::literal_prop(node, name)? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text
            .trim()
            .strip_suffix("px")
            .unwrap_or(text.trim())
            .parse()
            .ok(),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
    .filter(|value: &f64| value.is_finite() && *value > 0.0)
}

fn blank_text(child: &Value) -> bool {
    child["kind"] == "text" && crate::text_content(child).is_ok_and(|text| text.trim().is_empty())
}

fn inert_content(child: &Value, env: &crate::RenderEnv) -> bool {
    let tag = child["tag"].as_str().unwrap_or_default();
    blank_text(child) || matches!(tag, "style" | "script") && inert_node(child, tag, env)
}

/// Elements that never paint: metadata, scripts, SMIL animation elements, elements of other
/// namespaces, style sheets that the cascade has read, and a `foreignObject` around nothing
/// else. The page that ran gave the cascade its style sheets, also those inside a drawing. In
/// other models a sheet with rules may style its siblings, so it is not inert.
pub(crate) fn inert_node(node: &Value, tag: &str, env: &crate::RenderEnv) -> bool {
    let children = || node["children"].as_array().into_iter().flatten();
    match tag {
        "metadata" | "script" => true,
        // SMIL's animation elements draw nothing; what they change is an animation of the model
        // (dui-expand's motion/smil.rs), or a note that says why not.
        "animate" | "set" | "animateTransform" | "animateMotion" | "mpath" => true,
        "style" => env.executed || children().all(blank_text),
        "foreignObject" => !paints_a_box(node) && children().all(|child| inert_content(child, env)),
        _ => crate::svg_files::has_foreign_prefix(tag),
    }
}

/// Whether an element without content may still show something of its own box.
fn paints_a_box(node: &Value) -> bool {
    let mut zero_sides = [false; 4];
    let mut zero_width = false;
    let mut border = false;
    let sides = [
        "borderTopWidth",
        "borderRightWidth",
        "borderBottomWidth",
        "borderLeftWidth",
    ];
    for style in node["style"].as_array().into_iter().flatten() {
        let Some(name) = style["property"].as_str() else {
            continue;
        };
        let value = &style["value"];
        if name == "borderSpacing"
            || name == "borderImage" && value["kind"] == "keyword" && value["value"] == "none"
        {
            continue;
        }
        if name.starts_with("border") {
            // A reset can specify a solid border and a colour on every side without
            // giving any side a width. Keep uncertain widths and images visible.
            border = true;
            if name == "borderWidth" || sides.contains(&name) {
                if value["kind"] != "length" || value["value"].as_f64() != Some(0.) {
                    return true;
                }
                if let Some(side) = sides.iter().position(|side| *side == name) {
                    zero_sides[side] = true;
                } else {
                    zero_width = true;
                }
            } else if !name.ends_with("Color") && !name.ends_with("Style") {
                return true;
            }
        } else if ["background", "outline", "boxShadow", "shadow"]
            .iter()
            .any(|part| name.starts_with(part))
        {
            return true;
        }
    }
    border && !zero_width && !zero_sides.iter().all(|zero| *zero)
}

/// Adds the ids of `node` and of what is in it, by which another element could name them.
fn ids_in(node: &Value, ids: &mut Vec<String>) {
    if let Some(id) = crate::literal_prop(node, "id").and_then(|id| Some(id.as_str()?.to_owned())) {
        ids.push(id);
    }
    for child in node["children"].as_array().into_iter().flatten() {
        ids_in(child, ids);
    }
}

/// Whether a child that cannot be serialized may be left out of the drawing. The rest of
/// the drawing is then exactly what it would be with the element, because SVG elements do not
/// move one another, unless something names it: see [`needs_no_dropped`].
pub(crate) fn may_drop(scope: SvgScope, child: &Value) -> bool {
    scope.droppable && child["tag"] != "style"
}

/// An error when the whole drawing `svg` names an element that was left out of it.
pub(crate) fn needs_no_dropped(svg: &str, walk: &SvgWalk) -> Result<(), String> {
    let named = |id: &&String| {
        let name = format!("#{}", crate::svg_files::xml_escape(id));
        let ends = |rest: &str| rest.starts_with(['"', '\'', ')', '&', ' ']);
        svg.match_indices(&name)
            .any(|(at, _)| ends(&svg[at + name.len()..]))
    };
    match walk.dropped_ids.iter().find(named) {
        Some(id) => Err(format!(
            "it needs #{id}, which is left out: {}",
            walk.dropped.join("; ")
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
pub(crate) fn missing(node: &Value, env: &crate::RenderEnv) -> Option<(String, bool)> {
    missing_with_tokens(node, env, &BTreeMap::new(), false)
}

/// Why the drawing or a part of it is missing. The second value is true for a whole drawing.
pub(crate) fn missing_with_tokens(
    node: &Value,
    env: &crate::RenderEnv,
    tokens: &BTreeMap<String, Value>,
    root_hidden: bool,
) -> Option<(String, bool)> {
    let mut walk = SvgWalk::default();
    let mut out = String::new();
    // One pass finds all of them. Another one only measures.
    let scope = SvgScope {
        tokens: Some(tokens),
        // Include visibility inherited from outside the SVG. A descendant can restore it.
        invisible: root_hidden,
        droppable: true,
        ..SvgScope::default()
    };
    let read =
        crate::svg_files::serialize_svg_node(node, &mut out, 0, env, false, None, &mut walk, scope);
    if read.is_ok() && !walk.failed_copies.is_empty() {
        let visible = page_references::visible_references(node, env, scope);
        for (id, reason) in walk.failed_copies {
            if visible.contains(&id) {
                walk.dropped_in_sight.push(reason);
            }
        }
    }
    match read {
        Err(reason) => Some((reason, true)),
        Ok(()) if walk.dropped_in_sight.is_empty() => None,
        Ok(()) => {
            walk.dropped_in_sight.sort();
            walk.dropped_in_sight.dedup();
            Some((walk.dropped_in_sight.join("; "), false))
        }
    }
}

fn resolved_value(declaration: &Value) -> Option<&Value> {
    let mut value = declaration.get("value")?;
    while value["kind"] == "token" {
        value = value.get("resolved")?;
    }
    Some(value)
}

fn typed(declaration: &Value) -> Option<sm::StyleValue> {
    sm::StyleValue::deserialize(resolved_value(declaration)?).ok()
}

fn last<'a>(declarations: &[&'a Value], property: &str) -> Option<&'a Value> {
    declarations
        .iter()
        .rev()
        .find(|declaration| declaration["property"] == property)
        .copied()
}

/// One element of a drawing as the serializer reads it.
#[derive(Clone, Copy)]
pub(crate) struct SvgElement<'a> {
    pub tag: &'a str,
    pub depth: usize,
    pub declarations: &'a [&'a Value],
    pub font_size: f64,
    pub env: &'a crate::RenderEnv,
    pub scope: SvgScope<'a>,
    /// The id the element has in the serialized drawing.
    pub dom_id: Option<&'a str>,
}

/// Write the element's transform into `attrs` from its typed transform, origin and
/// reference box, replacing the authored attribute it won over. An unresolved transform
/// that is exactly the authored attribute keeps that attribute.
pub(crate) fn apply_transform(
    element: SvgElement<'_>,
    walk: &mut SvgWalk,
    attrs: &mut BTreeMap<String, String>,
) {
    let SvgElement {
        tag,
        depth,
        declarations,
        ..
    } = element;
    if depth == 0 {
        // The outermost drawing is a CSS box: the box painter draws its transform around
        // its CSS origin, 50% 50% by default (CSS Transforms 1 §6).
        attrs.remove("transform");
        attrs.remove("transform-origin");
        return;
    }
    let name = match tag {
        "linearGradient" | "radialGradient" => "gradientTransform",
        "pattern" => "patternTransform",
        _ => "transform",
    };
    let authored = attrs.remove(name);
    let authored_origin = attrs.remove("transform-origin");
    let keep_authored = |attrs: &mut BTreeMap<String, String>| {
        if let Some(raw) = &authored {
            attrs.insert(name.to_owned(), raw.clone());
        }
        if let Some(origin) = &authored_origin {
            attrs.insert("transform-origin".to_owned(), origin.clone());
        }
    };
    let value = last(declarations, "transform").map(|transform| (transform, typed(transform)));
    match value {
        // Nothing went through the cascade, so the authored attributes stand.
        None | Some((_, None)) => keep_authored(attrs),
        Some((transform, Some(value @ sm::StyleValue::Unresolved { .. }))) => {
            let from = transform["from"]["text"].as_str().unwrap_or_default();
            if authored
                .as_ref()
                .is_some_and(|raw| from == format!("transform:{raw};"))
            {
                keep_authored(attrs);
                if authored_origin.is_none() && last(declarations, "transformOriginX").is_some() {
                    walk.issues.push((
                        "transformOriginX".into(),
                        "the origin of an untyped transform is not drawn".into(),
                    ));
                }
            } else if let sm::StyleValue::Unresolved { reason, .. } = value {
                walk.issues.push(("transform".into(), reason));
            }
        }
        Some((_, Some(value))) => typed_transform(element, &value, walk, attrs),
    }
}

/// Write a typed transform composed with its origin in user space.
fn typed_transform(
    element: SvgElement<'_>,
    value: &sm::StyleValue,
    walk: &mut SvgWalk,
    attrs: &mut BTreeMap<String, String>,
) {
    let SvgElement {
        tag,
        declarations,
        font_size,
        env,
        scope,
        dom_id,
        ..
    } = element;
    let origin_x = last(declarations, "transformOriginX").and_then(typed);
    let origin_y = last(declarations, "transformOriginY").and_then(typed);
    let reference_box = last(declarations, "transformReferenceBox").and_then(typed);
    let object_box = object_box::lookup(
        walk,
        dom_id,
        dui_layout::svg_object_box(reference_box.as_ref()),
    );
    let style = dui_layout::svg_transform(
        tag,
        dui_layout::SvgTransformInput {
            transform: Some(value),
            origin_x: origin_x.as_ref(),
            origin_y: origin_y.as_ref(),
            reference_box: reference_box.as_ref(),
            viewport: scope.viewport,
            object_box,
        },
        |length| {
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
        },
    );
    match style {
        Some(dui_layout::SvgStyle::Attribute(name, text)) => {
            attrs.insert(name.to_owned(), text);
        }
        Some(dui_layout::SvgStyle::Unsupported(reason)) => {
            walk.issues.push(("transform".into(), reason.into()));
        }
        Some(dui_layout::SvgStyle::Inert) | None => {}
    }
}

/// The group to draw around an element below the outermost `svg` for what the rasterizer
/// cannot draw on it, with the instance transforms of `use` elements.
pub(crate) fn instance_group(
    tag: &str,
    attrs: &mut BTreeMap<String, String>,
    walk: &mut SvgWalk,
) -> Option<dui_layout::SvgGroup> {
    let mut issues = Vec::new();
    let group = walk.instances.element(tag, attrs, &mut issues);
    walk.issues.extend(
        issues
            .into_iter()
            .map(|(property, reason)| (property.to_owned(), reason.to_owned())),
    );
    group
}

/// Whether `tag` is one of the elements that only show something where another one uses them.
/// Markers are drawn even with `display: none`, so they are not among these.
fn is_resource(tag: &str) -> bool {
    matches!(
        tag,
        "clipPath" | "mask" | "linearGradient" | "radialGradient" | "pattern" | "filter" | "symbol"
    )
}

/// Whether the page shows `node` or something in it.
fn is_seen(node: &Value, scope: SvgScope, env: &crate::RenderEnv) -> bool {
    let (declarations, _) = crate::svg_files::svg_declarations(node, env);
    let scope = scope.seen_as(node, &declarations, env);
    if scope.unseen {
        return false;
    }
    // A foreignObject can paint a box of its own. A display:contents wrapper
    // cannot. In either case its children can restore inherited visibility.
    let contents = last(&declarations, "display")
        .and_then(resolved_value)
        .is_some_and(|value| value["value"] == "contents");
    let own = !contents && (node["tag"] != "foreignObject" || paints_a_box(node));
    if own && !scope.invisible {
        return true;
    }
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|child| !inert_content(child, env) && is_seen(child, scope, env))
}

/// Notes that `child` is left out for the reason `error`.
pub(crate) fn drop_child(
    child: &Value,
    error: &str,
    (scope, env): (SvgScope, &crate::RenderEnv),
    walk: &mut SvgWalk,
) {
    let tag = child["tag"].as_str().unwrap_or("text");
    let dropped = format!("{tag}: {error}");
    if !is_resource(tag) && tag != "marker" && is_seen(child, scope, env) {
        walk.dropped_in_sight.push(dropped.clone());
    }
    walk.dropped.push(dropped);
    ids_in(child, &mut walk.dropped_ids);
}

/// Whether `tag` is a resource whose typed `display` is `none`.
pub(crate) fn hidden_resource(tag: &str, declarations: &[&Value]) -> bool {
    is_resource(tag)
        && matches!(
            last(declarations, "display").and_then(typed),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        )
}

/// The `overflow` attribute of a viewport from the typed CSS overflow on both axes. The
/// rasterizer treats `auto` as visible while Chrome clips, so only both axes `visible`
/// show the overflow.
pub(crate) fn overflow_attribute(
    tag: &str,
    declarations: &[&Value],
    attrs: &mut BTreeMap<String, String>,
) {
    if !matches!(tag, "svg" | "symbol" | "marker") {
        return;
    }
    let axis = |property| match last(declarations, property).and_then(typed) {
        Some(sm::StyleValue::Keyword { value }) => Some(value),
        _ => None,
    };
    if let (Some(x), Some(y)) = (axis("overflowX"), axis("overflowY")) {
        let visible = x == "visible" && y == "visible";
        attrs.insert(
            "overflow".into(),
            if visible { "visible" } else { "hidden" }.into(),
        );
    }
}

/// The dash pattern that shows the trimmed part of an outline. Every platform agrees only
/// when nothing fills the outline and no dash pattern is already set: Android trims the filled
/// path too, Core Animation only the stroke.
pub(crate) fn trim_attributes(
    declarations: &[&Value],
    attrs: &mut BTreeMap<String, String>,
    dom_id: Option<&str>,
    walk: &mut SvgWalk,
) {
    let fraction = |property| {
        last(declarations, property)
            .and_then(typed)
            .map(|value| match value {
                sm::StyleValue::Number { value } => Some(value),
                _ => None,
            })
    };
    let (start, end, offset) = (
        fraction("pathTrimStart"),
        fraction("pathTrimEnd"),
        fraction("pathTrimOffset"),
    );
    if start.is_none() && end.is_none() && offset.is_none() {
        return;
    }
    let mut unsupported = |reason: &str| {
        let property = if start.is_some() {
            "pathTrimStart"
        } else if end.is_some() {
            "pathTrimEnd"
        } else {
            "pathTrimOffset"
        };
        walk.issues.push((property.into(), reason.into()));
    };
    let (Some(start), Some(end), Some(offset)) = (
        start.unwrap_or(Some(0.0)),
        end.unwrap_or(Some(1.0)),
        offset.unwrap_or(Some(0.0)),
    ) else {
        unsupported("the outline trim is unresolved");
        return;
    };
    if start <= 0.0 && end >= 1.0 {
        return;
    }
    if attrs.get("fill").is_none_or(|fill| fill != "none") {
        unsupported("platforms trim a filled outline differently");
        return;
    }
    if attrs
        .get("stroke-dasharray")
        .is_some_and(|dashes| dashes != "none")
    {
        unsupported("a trim cannot combine with a dash pattern");
        return;
    }
    let Some(id) = dom_id else {
        unsupported("the outline has no id to measure");
        return;
    };
    let shown = shown_parts(start, end, offset);
    if shown.is_empty() {
        attrs.insert("stroke".into(), "none".into());
        return;
    }
    let Some(length) = walk.lengths.get(id).copied() else {
        if !walk.trims.iter().any(|known| known == id) {
            walk.trims.push(id.to_owned());
        }
        return;
    };
    // One dash covers each part; the gap after the last is longer than the whole outline, so
    // the pattern never repeats inside it.
    let mut dashes = String::new();
    for (index, (from, to)) in shown.iter().enumerate() {
        let gap = match shown.get(index + 1) {
            Some((next, _)) => (next - to) * length,
            None => length * 2.0 + 1.0,
        };
        dashes.push_str(&format!("{} {gap} ", (to - from) * length));
    }
    attrs.insert("stroke-dasharray".into(), dashes.trim_end().into());
    attrs.insert(
        "stroke-dashoffset".into(),
        format!("{}", -shown[0].0 * length),
    );
}

/// The parts of an outline a trim leaves, as shares of its length from its start on. An
/// offset moves both ends around the outline, so that a part may go on from its start:
/// `applyTrim` of Android's `VectorDrawable.cpp`
/// (<https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/libs/hwui/VectorDrawable.cpp>,
/// Apache-2.0) and `PathComponent` of Compose, the platforms that have an offset.
fn shown_parts(start: f64, end: f64, offset: f64) -> Vec<(f64, f64)> {
    let parts = if offset == 0.0 {
        vec![(start, end)]
    } else if start == end {
        Vec::new()
    } else {
        // The remainder keeps the sign, and what lies before the start is not drawn.
        let (start, end) = ((start + offset) % 1.0, (end + offset) % 1.0);
        if start > end {
            vec![(0.0, end), (start, 1.0)]
        } else {
            vec![(start, end)]
        }
    };
    parts
        .into_iter()
        .map(|(from, to)| (from.max(0.0), to.min(1.0)))
        .filter(|(from, to)| from < to)
        .collect()
}

/// The outline lengths of the trimmed elements in a serialized drawing. An element with
/// more than one subpath is left out: SVG restarts a dash pattern on every subpath.
fn outline_lengths(tree: &usvg::Tree, ids: &[String], walk: &mut SvgWalk) {
    for id in ids {
        let Some(usvg::Node::Path(path)) = tree.node_by_id(id) else {
            walk.issues.push((
                "pathTrimEnd".into(),
                "the trimmed element is not one outline".into(),
            ));
            continue;
        };
        match outline_length(path.data()) {
            Some(length) => {
                walk.lengths.insert(id.clone(), length);
            }
            None => walk.issues.push((
                "pathTrimEnd".into(),
                "a trim of several subpaths differs from one dash pattern".into(),
            )),
        }
    }
}

/// The length of a path with one subpath, with curves measured by subdivision.
fn outline_length(path: &usvg::tiny_skia_path::Path) -> Option<f64> {
    use usvg::tiny_skia_path::{PathSegment, Point};
    const STEPS: usize = 64;
    let distance = |a: Point, b: Point| f64::from(a.distance(b));
    let curve = |points: &[Point]| {
        let at = |t: f32| {
            // De Casteljau evaluation of a Bézier curve of any degree.
            let mut level = points.to_vec();
            while level.len() > 1 {
                level = level
                    .windows(2)
                    .map(|pair| {
                        Point::from_xy(
                            pair[0].x + (pair[1].x - pair[0].x) * t,
                            pair[0].y + (pair[1].y - pair[0].y) * t,
                        )
                    })
                    .collect();
            }
            level[0]
        };
        (0..STEPS)
            .map(|step| {
                distance(
                    at(step as f32 / STEPS as f32),
                    at((step + 1) as f32 / STEPS as f32),
                )
            })
            .sum::<f64>()
    };
    let mut total = 0.0;
    let mut start = None;
    let mut current = Point::zero();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) => {
                if start.is_some() {
                    return None;
                }
                start = Some(point);
                current = point;
            }
            PathSegment::LineTo(point) => {
                total += distance(current, point);
                current = point;
            }
            PathSegment::QuadTo(control, point) => {
                total += curve(&[current, control, point]);
                current = point;
            }
            PathSegment::CubicTo(first, second, point) => {
                total += curve(&[current, first, second, point]);
                current = point;
            }
            PathSegment::Close => {
                let first = start?;
                total += distance(current, first);
                current = first;
            }
        }
    }
    (start.is_some() && total.is_finite() && total > 0.0).then_some(total)
}

/// Report issues of an inline SVG drawing that the per-declaration checks do not see.
pub(crate) fn report(node: &Value, env: &crate::RenderEnv, report: &mut crate::RenderReport) {
    let mut walk = SvgWalk::default();
    let mut out = String::new();
    if let Err(error) = crate::serialize_svg_with(node, &mut out, env, None, &mut walk) {
        report.push(crate::unsupported("svg", &error));
        return;
    }
    for dropped in walk.dropped {
        report.push(crate::unsupported(
            "svg",
            &format!("left out of the drawing: {dropped}"),
        ));
    }
    for (property, reason) in walk.issues {
        report.push(crate::unsupported(&property, &reason));
    }
}

/// Whether a declaration of `property` is drawn by the transform composition.
pub(crate) fn transform_property(property: &str) -> bool {
    matches!(
        property,
        "transform" | "transformOriginX" | "transformOriginY" | "transformReferenceBox"
    )
}

#[cfg(test)]
mod tests {
    use super::shown_parts;
    use serde_json::{Value, json};

    fn el(tag: &str, attrs: Value, style: Value, children: Vec<Value>) -> Value {
        let props = attrs
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, value)| (name.clone(), json!({"kind":"literal","value":value})))
            .collect::<serde_json::Map<_, _>>();
        let style = style
            .as_object()
            .into_iter()
            .flatten()
            .map(|(property, value)| json!({"property":property,"value":value}))
            .collect::<Vec<_>>();
        json!({"kind":"element","tag":tag,"props":props,"style":style,"children":children})
    }

    fn words() -> Value {
        el("div", json!({}), json!({}), vec![])
    }

    /// A 32 x 16 drawing at one pixel per user unit.
    fn drawing(children: Vec<Value>) -> Value {
        el(
            "svg",
            json!({"width":32,"height":16,"viewBox":"0 0 32 16"}),
            json!({}),
            children,
        )
    }

    fn pixels(node: &Value) -> resvg::tiny_skia::Pixmap {
        let svg = crate::serialized_inline_svg(node, None, &crate::RenderEnv::default())
            .expect("serialize");
        let tree = usvg::Tree::from_str(&svg, &crate::svg_options(&svg)).expect("parse");
        let mut pixmap = resvg::tiny_skia::Pixmap::new(32, 16).expect("pixmap");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut pixmap.as_mut(),
        );
        pixmap
    }

    fn alpha(pixmap: &resvg::tiny_skia::Pixmap, x: u32, y: u32) -> u8 {
        pixmap.pixel(x, y).map_or(0, |pixel| pixel.alpha())
    }

    fn issues(node: &Value) -> Vec<String> {
        let mut report = crate::RenderReport::default();
        super::report(node, &crate::RenderEnv::default(), &mut report);
        report
            .unrenderable
            .iter()
            .chain(&report.unresolved)
            .map(|issue| format!("{}: {}", issue.property, issue.reason))
            .collect()
    }

    #[test]
    fn unresolved_filter_colors_preserve_the_source_pixels() {
        for tag in ["feDropShadow", "feFlood"] {
            let mut steps = vec![el(
                tag,
                json!({"result":"paint","dx":8,"dy":0,"stdDeviation":0}),
                json!({"filterFloodColor":{"kind":"unresolved","reason":"missing color","text":"var(--missing)"}}),
                vec![],
            )];
            if tag == "feFlood" {
                steps.push(el(
                    "feBlend",
                    json!({"in":"paint","in2":"SourceGraphic"}),
                    json!({}),
                    vec![],
                ));
            }
            let shape = |attrs| el("rect", attrs, json!({}), vec![]);
            let plain = drawing(vec![shape(json!({"width":8,"height":8,"fill":"red"}))]);
            let filtered = drawing(vec![
                el(
                    "filter",
                    json!({"id":"f","x":0,"y":0,"width":3,"height":2}),
                    json!({}),
                    steps,
                ),
                shape(json!({"width":8,"height":8,"fill":"red","filter":"url(#f)"})),
            ]);
            assert_eq!(pixels(&filtered).data(), pixels(&plain).data(), "{tag}");
            assert!(
                issues(&filtered)
                    .iter()
                    .any(|issue| issue.starts_with("filterFloodColor"))
            );
        }
    }

    #[test]
    fn unresolved_filter_colors_are_reported_without_default_paint() {
        for (tag, property) in [
            ("feDropShadow", "filterFloodColor"),
            ("feFlood", "filterFloodColor"),
            ("feDiffuseLighting", "filterLightingColor"),
            ("feSpecularLighting", "filterLightingColor"),
        ] {
            let primitive = el(
                tag,
                json!({}),
                json!({(property): {
                    "kind":"unresolved", "reason":"missing color", "text":"var(--missing)"
                }}),
                vec![],
            );
            let node = drawing(vec![el(
                "filter",
                json!({"id":"f"}),
                json!({}),
                vec![primitive],
            )]);
            let svg = crate::serialized_inline_svg(&node, None, &crate::RenderEnv::default())
                .expect("serialize");
            assert!(!svg.contains(tag), "{svg}");
            assert!(
                issues(&node)
                    .iter()
                    .any(|issue| issue.starts_with(property)),
                "{tag}"
            );
        }
    }

    fn percent(value: f64) -> Value {
        json!({"kind":"length","value":value,"unit":"percent"})
    }

    fn rotate(degrees: f64) -> Value {
        json!({"kind":"transforms","operations":[{"rotate":{"degrees":degrees}}]})
    }

    #[test]
    fn a_css_transform_turns_around_its_origin() {
        // The left half is filled; half a turn around the center moves it to the right.
        let half = |style: Value| {
            drawing(vec![el(
                "g",
                json!({}),
                style,
                vec![el(
                    "rect",
                    json!({"width":16,"height":16}),
                    json!({}),
                    vec![],
                )],
            )])
        };
        let plain = pixels(&half(json!({})));
        assert_eq!((alpha(&plain, 4, 8), alpha(&plain, 28, 8)), (255, 0));
        let turned = half(json!({
            "transform": rotate(180.0),
            "transformOriginX": percent(50.0),
            "transformOriginY": percent(50.0),
        }));
        let turned_pixels = pixels(&turned);
        assert_eq!(
            (alpha(&turned_pixels, 4, 8), alpha(&turned_pixels, 28, 8)),
            (0, 255)
        );
        assert!(issues(&turned).is_empty(), "{:?}", issues(&turned));
        // Around the user-space origin the turn leaves the drawing.
        let corner = pixels(&half(json!({"transform": rotate(180.0)})));
        assert_eq!(alpha(&corner, 28, 8), 0);
        // A fill box is the group's own box, 0,0 16×16, measured on a first pass: half a
        // turn around its center leaves the left half filled.
        let mut fill_box = half(json!({
            "transform": rotate(180.0),
            "transformOriginX": percent(50.0),
            "transformOriginY": percent(50.0),
            "transformReferenceBox": {"kind":"keyword","value":"fillBox"},
        }));
        fill_box["children"][0]["id"] = json!("group");
        let fill_pixels = pixels(&fill_box);
        assert_eq!(
            (alpha(&fill_pixels, 4, 8), alpha(&fill_pixels, 28, 8)),
            (255, 0)
        );
        assert!(issues(&fill_box).is_empty(), "{:?}", issues(&fill_box));
        // An element the drawing cannot name has no measured box.
        fill_box["children"][0]
            .as_object_mut()
            .map(|group| group.remove("id"));
        assert!(
            issues(&fill_box)
                .iter()
                .any(|issue| issue.starts_with("transform: ")),
            "{:?}",
            issues(&fill_box)
        );
    }

    #[test]
    fn an_authored_transform_the_cascade_could_not_type_is_kept() {
        let mut group = el(
            "g",
            json!({"transform":"rotate(180 16 8)"}),
            json!({}),
            vec![el(
                "rect",
                json!({"width":16,"height":16}),
                json!({}),
                vec![],
            )],
        );
        group["style"] = json!([{"property":"transform","value":{"kind":"unresolved",
            "text":"rotate(180 16 8)","reason":"test"},
            "from":{"syntax":"inline","text":"transform:rotate(180 16 8);"}}]);
        let node = drawing(vec![group.clone()]);
        assert_eq!(alpha(&pixels(&node), 28, 8), 255);
        assert!(issues(&node).is_empty(), "{:?}", issues(&node));
        // An unresolved stylesheet transform is reported instead.
        group["style"][0]["from"]["text"] = json!("transform:rotate(var(--turn));");
        assert_eq!(issues(&drawing(vec![group])).len(), 1);
    }

    #[test]
    fn a_fixed_stroke_keeps_its_width_under_the_view_box_scale() {
        // The view box scales the drawing four times; a fixed 1-unit stroke stays one CSS
        // pixel wide instead of four (SVG 2 §13.1).
        let line = |scaling: &str| {
            let mut path = el(
                "path",
                json!({"d":"M0 2 H8"}),
                json!({
                    "fillPaint": {"kind":"keyword","value":"none"},
                    "strokePaint": {"kind":"color","value":"#000000"},
                    "strokeWidth": {"kind":"length","value":1,"unit":"px"},
                    "strokeScaling": {"kind":"keyword","value":scaling},
                }),
                vec![],
            );
            path["id"] = json!("line");
            el(
                "svg",
                json!({"width":32,"height":16,"viewBox":"0 0 8 4"}),
                json!({}),
                vec![path],
            )
        };
        let scaled = pixels(&line("scaled"));
        assert_eq!((alpha(&scaled, 16, 6), alpha(&scaled, 16, 9)), (255, 255));
        let fixed = line("fixed");
        let fixed_pixels = pixels(&fixed);
        // One pixel centred on y = 8 covers half of rows 7 and 8 and nothing beyond.
        assert_eq!(
            (alpha(&fixed_pixels, 16, 7), alpha(&fixed_pixels, 16, 8)),
            (127, 128)
        );
        assert_eq!(
            (alpha(&fixed_pixels, 16, 6), alpha(&fixed_pixels, 16, 9)),
            (0, 0)
        );
        assert!(issues(&fixed).is_empty(), "{:?}", issues(&fixed));
    }

    #[test]
    fn a_stroke_on_one_side_stays_inside_or_outside_the_outline() {
        // A 4-unit stroke on the rectangle 8,4 16×8: centered it covers x 6..10 at the
        // left edge; inside 8..12; outside 4..8.
        let framed = |alignment: f64| {
            let mut rect = el(
                "rect",
                json!({"x":8,"y":4,"width":16,"height":8}),
                json!({
                    "fillPaint": {"kind":"keyword","value":"none"},
                    "strokePaint": {"kind":"color","value":"#000000"},
                    "strokeWidth": {"kind":"length","value":4,"unit":"px"},
                    "strokeAlignment": {"kind":"number","value":alignment},
                }),
                vec![],
            );
            rect["id"] = json!("frame");
            drawing(vec![rect])
        };
        let covered = |alignment: f64| {
            let node = framed(alignment);
            assert!(issues(&node).is_empty(), "{:?}", issues(&node));
            let pixels = pixels(&node);
            [5, 7, 9, 11].map(|x| alpha(&pixels, x, 8) > 128)
        };
        assert_eq!(covered(0.0), [false, true, true, false]);
        assert_eq!(covered(-1.0), [false, false, true, true]);
        assert_eq!(covered(1.0), [true, true, false, false]);
    }

    #[test]
    fn a_wavy_stroke_follows_its_measured_outline() {
        let px = |value: f64| json!({"kind":"length","value":value,"unit":"px"});
        let mut line = el(
            "path",
            json!({"d":"M0 8 H32"}),
            json!({
                "fillPaint": {"kind":"keyword","value":"none"},
                "strokePaint": {"kind":"color","value":"#000000"},
                "strokeWidth": px(1.0),
                "strokeWaveAmplitude": px(4.0),
                "strokeWaveLength": px(16.0),
            }),
            vec![],
        );
        line["id"] = json!("wave");
        let node = drawing(vec![line]);
        let pixels = pixels(&node);
        // A quarter wavelength in, the wave is 4 below the outline; half a wavelength in it
        // crosses it.
        assert!(alpha(&pixels, 4, 12) > 50, "{}", alpha(&pixels, 4, 12));
        assert_eq!(alpha(&pixels, 4, 8), 0);
        assert!(u16::from(alpha(&pixels, 8, 7)) + u16::from(alpha(&pixels, 8, 8)) > 100);
        assert!(issues(&node).is_empty(), "{:?}", issues(&node));
    }

    #[test]
    fn path_data_and_a_view_box_from_styles_shape_the_drawing() {
        let outline = json!({"kind":"clipShape","clips":[{"shape":{"path":{"segments":[
            {"kind":"move","x":0,"y":0},{"kind":"line","x":4,"y":0},
            {"kind":"line","x":4,"y":4},{"kind":"line","x":0,"y":4},{"kind":"close"}]}}}]});
        let view_box = json!({"kind":"clipShape","clips":[{"shape":{"xywh":{
            "x":{"value":0,"unit":"px"},"y":{"value":0,"unit":"px"},
            "width":{"value":8,"unit":"px"},"height":{"value":4,"unit":"px"}}}}]});
        let path = el("path", json!({}), json!({"pathData": outline}), vec![]);
        let node = el(
            "svg",
            json!({"width":32,"height":16}),
            json!({"vectorViewBox": view_box}),
            vec![path],
        );
        let pixels = pixels(&node);
        // The 4×4 square is the left half of the 8×4 view box, scaled four times.
        assert_eq!((alpha(&pixels, 12, 8), alpha(&pixels, 20, 8)), (255, 0));
        assert!(issues(&node).is_empty(), "{:?}", issues(&node));
    }

    #[test]
    fn an_unknown_element_is_left_out_and_reported() {
        let node = drawing(vec![
            el(
                "foreignObject",
                json!({"width":32,"height":16}),
                json!({}),
                vec![words()],
            ),
            el("metadata", json!({}), json!({}), vec![]),
            el("rect", json!({"width":8,"height":8}), json!({}), vec![]),
        ]);
        assert_eq!(alpha(&pixels(&node), 4, 4), 255);
        let found = issues(&node);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("foreignObject"), "{found:?}");
        // A clip path that lacks the element is left out. Then nothing may need it.
        let clipped = |clip: &str| {
            let part = el("foreignObject", json!({}), json!({}), vec![words()]);
            let mut shape = rect(8.0, 8.0);
            shape["props"]["clip-path"] = json!({"kind":"literal","value":clip});
            drawing(vec![
                el("clipPath", json!({"id":"c"}), json!({}), vec![part]),
                shape,
            ])
        };
        assert!(
            crate::serialized_inline_svg(&clipped("url(#c)"), None, &crate::RenderEnv::default())
                .is_err()
        );
        assert_eq!(issues(&clipped("none")).len(), 1);
        assert_eq!(super::missing(&clipped("none"), &page(true)), None);
        // An element that another one needs is not left out either.
        let part = |id: &str| {
            el(
                "g",
                json!({"id": id}),
                json!({}),
                vec![el(
                    "foreignObject",
                    json!({"id":"f"}),
                    json!({}),
                    vec![words()],
                )],
            )
        };
        let free = drawing(vec![part("a"), rect(8.0, 8.0)]);
        assert_eq!(alpha(&pixels(&free), 4, 4), 255);
        assert_eq!(issues(&free).len(), 1);
        let needed = drawing(vec![
            el("foreignObject", json!({"id":"f"}), json!({}), vec![words()]),
            el("use", json!({"href":"#f"}), json!({}), vec![]),
        ]);
        let error = crate::serialized_inline_svg(&needed, None, &crate::RenderEnv::default());
        assert!(error.is_err_and(|error| error.contains("#f")));
    }

    #[test]
    fn typed_markers_are_drawn_and_a_nested_svg_keeps_its_geometry() {
        let marker = el(
            "marker",
            json!({"id":"dot","markerWidth":4,"markerHeight":4,"refX":2,"refY":2,
                "markerUnits":"userSpaceOnUse"}),
            json!({}),
            vec![el("rect", json!({"width":4,"height":4}), json!({}), vec![])],
        );
        let line = el(
            "path",
            json!({"d":"M4 8H28","stroke":"#000","strokeWidth":"1"}),
            json!({"pathMarkerEnd":{"kind":"keyword","value":"#dot"}}),
            vec![],
        );
        let drawn = pixels(&drawing(vec![marker, line]));
        // The marker covers 26..30 around the end point; the stroke is one unit tall.
        assert_eq!(alpha(&drawn, 29, 6), 255);
        assert_eq!(alpha(&drawn, 20, 6), 0);
        let px = |value: f64| json!({"kind":"length","value":value,"unit":"px"});
        let nested = drawing(vec![el(
            "svg",
            json!({"width":4,"height":4}),
            json!({"shapeX":px(16.0),"width":px(16.0),"height":px(16.0)}),
            vec![el(
                "rect",
                json!({"width":"100%","height":"100%"}),
                json!({}),
                vec![],
            )],
        )]);
        // Chrome ignores CSS x, y, width and height on a nested svg and keeps the 4 x 4
        // attributes.
        let nested = pixels(&nested);
        assert_eq!((alpha(&nested, 2, 2), alpha(&nested, 30, 14)), (255, 0));
    }

    fn serialized(node: &Value) -> String {
        crate::serialized_inline_svg(node, None, &crate::RenderEnv::default()).expect("serialize")
    }

    fn px(value: f64) -> Value {
        json!({"kind":"length","value":value,"unit":"px"})
    }

    fn translate(x: f64, y: f64) -> Value {
        let length = |value: f64| json!({"value":value,"unit":"px"});
        json!({"kind":"transforms","operations":[{"translate":{"x":length(x),"y":length(y)}}]})
    }

    fn rect(width: f64, height: f64) -> Value {
        el(
            "rect",
            json!({"width":width,"height":height}),
            json!({}),
            vec![],
        )
    }

    /// Chrome turns `svg{transform:rotate(180deg)}` in place around the box center; the
    /// box painter draws it, so the drawing itself carries no transform.
    #[test]
    fn the_outermost_transform_belongs_to_the_box() {
        let mut node = drawing(vec![rect(16.0, 16.0)]);
        node["props"]["transform"] = json!({"kind":"literal","value":"rotate(180)"});
        node["style"] = json!([{"property":"transform","value":rotate(180.0)}]);
        let svg = serialized(&node);
        assert!(!svg.contains("transform"), "{svg}");
        assert_eq!(alpha(&pixels(&node), 4, 8), 255);
    }

    /// Chrome draws `.a{transform:none}` over `transform="translate(100 20)"` at 0,0.
    /// Expansion keeps that `none` as the identity, which replaces the attribute.
    #[test]
    fn a_cascade_transform_replaces_the_authored_attribute() {
        let mut moved = el(
            "rect",
            json!({"width":8,"height":8,"transform":"translate(16 0)"}),
            json!({"transform": translate(0.0, 0.0)}),
            vec![],
        );
        assert_eq!(alpha(&pixels(&drawing(vec![moved.clone()])), 4, 4), 255);
        // Without a cascade result the authored attribute stands.
        moved["style"] = json!([]);
        assert_eq!(alpha(&pixels(&drawing(vec![moved])), 20, 4), 255);
    }

    /// Chrome turns `transform="rotate(45)" transform-origin="center"` once around the
    /// center; an origin composed into the matrix must not stay as an attribute.
    #[test]
    fn a_composed_origin_is_not_applied_again() {
        let node = drawing(vec![el(
            "g",
            json!({"transform-origin":"center"}),
            json!({
                "transform": rotate(180.0),
                "transformOriginX": percent(50.0),
                "transformOriginY": percent(50.0),
            }),
            vec![rect(16.0, 16.0)],
        )]);
        let svg = serialized(&node);
        assert!(!svg.contains("transform-origin"), "{svg}");
        assert_eq!(alpha(&pixels(&node), 28, 8), 255);
    }

    /// Chrome turns a shape in `<symbol viewBox="0 0 24 24">` with `rotate(90deg)` and
    /// `transform-origin:center` around (12, 12), not around the outer viewport's center.
    #[test]
    fn percentages_inside_a_symbol_use_its_view_box() {
        let node = drawing(vec![el(
            "symbol",
            json!({"id":"s","viewBox":"0 0 24 24"}),
            json!({}),
            vec![el(
                "rect",
                json!({"width":4,"height":4}),
                json!({
                    "transform": rotate(90.0),
                    "transformOriginX": percent(50.0),
                    "transformOriginY": percent(50.0),
                }),
                vec![],
            )],
        )]);
        assert!(
            serialized(&node).contains("transform=\"matrix(0 1 -1 0 24 0)\""),
            "{}",
            serialized(&node)
        );
    }

    /// Chrome draws a nested svg with `translate(50px, 20px)` once at (50, 20); the
    /// rasterizer applies a nested svg's own transform twice, so it moves to a group.
    #[test]
    fn a_nested_svg_transform_is_drawn_once() {
        let node = drawing(vec![el(
            "svg",
            json!({"width":4,"height":4}),
            json!({"transform": translate(8.0, 0.0)}),
            vec![rect(4.0, 4.0)],
        )]);
        let drawn = pixels(&node);
        assert_eq!(
            (
                alpha(&drawn, 10, 2),
                alpha(&drawn, 18, 2),
                alpha(&drawn, 2, 2)
            ),
            (255, 0, 0)
        );
        assert!(issues(&node).is_empty(), "{:?}", issues(&node));
    }

    /// Chrome draws an instance with the transform of the `use`, then its x and y, then
    /// the target's own transform: `.s{transform:scale(2)}` on a symbol used at x=10 y=5
    /// fills 10,5 to 30,25, and a use at x=100 of a nested svg with
    /// `transform:translate(50px,20px)` at x=5 y=5 draws it at 155,25. Here at a quarter
    /// and a fifth of those sizes.
    #[test]
    fn instances_draw_the_transform_of_their_target() {
        let scale = json!({"kind":"transforms","operations":[{"scale":{"x":2,"y":2}}]});
        let node = drawing(vec![
            // The use comes first, so the target's transform is known only after it.
            el("use", json!({"href":"#n","x":16}), json!({}), vec![]),
            el(
                "svg",
                json!({"id":"n","x":1,"y":1,"width":2,"height":2}),
                json!({"transform": translate(4.0, 0.0)}),
                vec![rect(2.0, 2.0)],
            ),
            el(
                "defs",
                json!({}),
                json!({}),
                vec![el(
                    "symbol",
                    json!({"id":"s","viewBox":"0 0 2 2","width":2,"height":2}),
                    json!({"transform": scale}),
                    vec![rect(2.0, 2.0)],
                )],
            ),
            // Without its own size the instance takes the symbol's.
            el("use", json!({"href":"#s","x":2,"y":10}), json!({}), vec![]),
        ]);
        let drawn = pixels(&node);
        // The nested svg at 5..7 x 1..3, its instance at 21..23 x 1..3.
        assert_eq!(alpha(&drawn, 6, 2), 255);
        assert_eq!(alpha(&drawn, 22, 2), 255);
        assert_eq!(alpha(&drawn, 17, 2), 0);
        // The symbol instance at 2..6 x 10..14.
        assert_eq!(alpha(&drawn, 5, 13), 255);
        assert_eq!(alpha(&drawn, 7, 13), 0);
        assert!(issues(&node).is_empty(), "{:?}", issues(&node));
    }

    /// Chrome hides `.h{display:none}` on a group, treats a hidden clip path as missing,
    /// and shows the overflow of a nested svg with CSS `overflow:visible`.
    #[test]
    fn display_and_overflow_from_css_are_drawn() {
        let keyword = |value: &str| json!({"kind":"keyword","value":value});
        let hidden = drawing(vec![el(
            "g",
            json!({}),
            json!({"display": keyword("none")}),
            vec![rect(8.0, 8.0)],
        )]);
        assert_eq!(alpha(&pixels(&hidden), 4, 4), 0);
        let clip = drawing(vec![
            el(
                "clipPath",
                json!({"id":"c"}),
                json!({"display": keyword("none")}),
                vec![rect(1.0, 1.0)],
            ),
            el(
                "rect",
                json!({"width":8,"height":8,"clip-path":"url(#c)"}),
                json!({}),
                vec![],
            ),
        ]);
        assert!(
            !serialized(&clip).contains("<clipPath"),
            "{}",
            serialized(&clip)
        );
        let overflowing = drawing(vec![el(
            "svg",
            json!({"width":4,"height":4}),
            json!({"overflowX": keyword("visible"), "overflowY": keyword("visible")}),
            vec![rect(16.0, 4.0)],
        )]);
        assert_eq!(alpha(&pixels(&overflowing), 12, 2), 255);
    }

    /// Chrome draws a marker set on a `use` on its instance and moves the instance by CSS
    /// `x` and `y`.
    #[test]
    fn a_use_passes_markers_on_and_moves_by_css() {
        let node = drawing(vec![el(
            "use",
            json!({"href":"#q"}),
            json!({
                "pathMarkerEnd": {"kind":"keyword","value":"#m"},
                "shapeX": px(8.0),
            }),
            vec![],
        )]);
        let svg = serialized(&node);
        assert!(
            svg.contains("marker-end=\"url(#m)\"") && svg.contains("x=\"8\""),
            "{svg}"
        );
    }

    /// A drawing with a shape in its corner, as the chart libraries write it (#3398).
    fn chart(mut children: Vec<Value>) -> Value {
        children.push(el(
            "path",
            json!({"d":"M0 0H8V8H0Z","data:pathKey":"p","data:realIndex":0}),
            json!({}),
            vec![el("data:note", json!({}), json!({}), vec![words()])],
        ));
        let mut node = drawing(children);
        node["props"]["xmlns:data"] = json!({"kind":"literal","value":"SomeNS"});
        node
    }

    fn page(executed: bool) -> crate::RenderEnv {
        crate::RenderEnv {
            executed,
            ..crate::RenderEnv::default()
        }
    }

    #[test]
    fn names_of_other_namespaces_change_nothing() {
        let node = chart(vec![]);
        assert_eq!(super::missing(&node, &page(true)), None);
        assert_eq!(alpha(&pixels(&node), 4, 4), 255);
        assert_eq!(issues(&node), Vec::<String>::new());
        // `xlink` and `xml` are of SVG.
        let mut linked = drawing(vec![rect(8.0, 8.0)]);
        linked["props"]["xlink:title"] = json!({"kind":"literal","value":"t"});
        let missing = super::missing(&linked, &page(true)).expect("refused");
        assert!(
            missing.1 && missing.0.contains("xlink:title"),
            "{missing:?}"
        );
    }

    #[test]
    fn a_style_sheet_that_the_cascade_has_read_does_not_refuse_the_drawing() {
        let text = json!({"kind":"text","parts":[{"kind":"literal","value":".a{fill:red}"}]});
        let sheet = || el("style", json!({}), json!({}), vec![text.clone()]);
        let around = el("foreignObject", json!({}), json!({}), vec![sheet()]);
        for sheets in [vec![sheet()], vec![around]] {
            let node = drawing([sheets, vec![rect(8.0, 8.0)]].concat());
            assert_eq!(super::missing(&node, &page(true)), None);
            // Without a run nobody knows whether the cascade has read it.
            assert!(super::missing(&node, &page(false)).is_some());
        }
    }

    #[test]
    fn a_zero_width_border_around_a_sheet_paints_nothing() {
        let sheet = el(
            "style",
            json!({}),
            json!({}),
            vec![json!({"kind":"text","parts":[{"kind":"literal","value":".a{fill:red}"}]})],
        );
        let missing = |style: Value| {
            let wrapper = el("foreignObject", json!({}), style, vec![sheet.clone()]);
            super::missing(&drawing(vec![wrapper, rect(8., 8.)]), &page(true))
        };
        let reset = json!({"borderTopWidth":px(0.),"borderBottomWidth":px(0.),"borderRightWidth":px(0.),"borderLeftWidth":px(0.),"borderColor":{"kind":"color","value":"#e2e8f0"},"borderStyle":{"kind":"keyword","value":"solid"},"borderImage":{"kind":"keyword","value":"none"}});
        assert_eq!(missing(reset.clone()), None);
        let mut partial = reset.clone();
        partial
            .as_object_mut()
            .expect("style")
            .remove("borderLeftWidth");
        assert!(missing(partial).is_some());
        for width in [px(1.), json!({"kind":"token","token":"unknown"})] {
            let mut visible = reset.clone();
            visible["borderWidth"] = px(0.);
            visible["borderTopWidth"] = width;
            assert!(missing(visible).is_some());
        }
    }

    #[test]
    fn a_foreign_object_that_shows_something_is_named() {
        let of = |style: Value, children: Vec<Value>| {
            let object = el("foreignObject", json!({}), style, children);
            super::missing(
                &drawing(vec![object, rect(8.0, 8.0)]),
                &crate::RenderEnv::default(),
            )
        };
        assert_eq!(of(json!({}), vec![]), None);
        let color = json!({"background": {"kind":"color","value":"#ff0000"}});
        for missing in [of(json!({}), vec![words()]), of(color, vec![])] {
            let (reason, all) = missing.expect("named");
            assert!(reason.contains("foreignObject") && !all, "{reason}");
        }
    }

    #[test]
    fn table_tokens_control_foreign_object_notices() {
        let token = |id: &str| json!({"kind":"token","token":id});
        let number = |value: f64| json!({"kind":"number","value":value});
        let word = |value: &str| json!({"kind":"keyword","value":value});
        let mut entries = vec![
            json!({"id":"zero","value":number(0.0)}),
            json!({"id":"solid","value":number(1.0)}),
            json!({"id":"hide","value":word("hidden")}),
            json!({"id":"show","value":word("visible")}),
            json!({"id":"loop","value":token("loop")}),
        ];
        // A token at depth eight can still resolve to a number. One more
        // indirection reaches a token at depth nine, which must be refused.
        let mut chain = token("zero");
        for depth in 2..=10 {
            let id = format!("chain{depth}");
            entries.push(json!({"id":id,"value":chain}));
            chain = token(&id);
        }
        let tokens = crate::collect_tokens(&json!({"tokens":entries}));
        let check =
            |label: &str, group: Value, style: Value, children: Vec<Value>, expected: bool| {
                let object = el(
                    "foreignObject",
                    json!({"width":32,"height":16}),
                    style,
                    children,
                );
                let group = el("g", json!({}), group, vec![object]);
                let svg = drawing(vec![group, rect(8.0, 8.0)]);
                let result = super::missing_with_tokens(&svg, &page(true), &tokens, false);
                if expected {
                    assert!(
                        matches!(&result,Some((reason,false)) if reason.contains("foreignObject")),
                        "{label} {result:?}"
                    );
                } else {
                    assert_eq!(result, None, "{label}");
                }
            };
        let opacity = |id: &str| json!({"opacity":token(id)});
        let visibility = |id: &str| json!({"visibility":token(id)});
        for (label, group, style, expected) in [
            ("group zero", opacity("zero"), json!({}), false),
            ("own zero", json!({}), opacity("zero"), false),
            ("solid", json!({}), opacity("solid"), true),
            ("hidden", json!({}), visibility("hide"), false),
            ("inherited hidden", visibility("hide"), json!({}), false),
            ("restored", visibility("hide"), visibility("show"), true),
            (
                "zero group stays unseen",
                opacity("zero"),
                visibility("show"),
                false,
            ),
            (
                "resolved wins",
                json!({}),
                json!({"opacity":{"kind":"token","token":"zero","resolved":number(1.0)}}),
                true,
            ),
            (
                "resolved token wins",
                json!({}),
                json!({"visibility":{"kind":"token","token":"show","resolved":token("hide")}}),
                false,
            ),
            ("missing", json!({}), opacity("absent"), true),
            ("cycle", json!({}), opacity("loop"), true),
            ("depth eight", json!({}), opacity("chain9"), false),
            ("depth nine", json!({}), opacity("chain10"), true),
        ] {
            check(label, group, style, vec![words()], expected);
        }
        check("empty", json!({}), json!({}), vec![], false);
        for style in [
            json!({"background":{"kind":"color","value":"#ff0000"}}),
            json!({"borderTopWidth":{"kind":"length","unit":"px","value":2},"borderTopStyle":word("solid"),"borderTopColor":{"kind":"color","value":"#ff0000"}}),
        ] {
            check("paint alone", json!({}), style.clone(), vec![], true);
            check("hidden paint", visibility("hide"), style, vec![], false);
        }
    }

    #[test]
    fn resolved_tokens_and_direct_values_agree_on_missing_parts() {
        let word = |value: &str| json!({"kind":"keyword","value":value});
        let token = |value: &Value| json!({"kind":"token","token":"--v","resolved":value});
        let named = |parent: Value, child: Value| {
            let object = el(
                "foreignObject",
                json!({"width":32,"height":16}),
                child,
                vec![words()],
            );
            let group = el("g", json!({}), parent, vec![object]);
            super::missing(&drawing(vec![group, rect(8.0, 8.0)]), &page(true))
        };
        let none = word("none");
        let clear = json!({"kind":"number","value":0.0});
        let visible = word("visible");
        let hidden = json!({"visibility":word("hidden")});
        let cases = [
            ("ordinary", json!({}), json!({}), true),
            ("display", json!({"display":none}), json!({}), false),
            (
                "token display",
                json!({"display":token(&none)}),
                json!({}),
                false,
            ),
            ("opacity", json!({"opacity":clear}), json!({}), false),
            (
                "token opacity",
                json!({"opacity":token(&clear)}),
                json!({}),
                false,
            ),
            ("hidden", hidden.clone(), json!({}), false),
            (
                "restored",
                hidden.clone(),
                json!({"visibility":visible}),
                true,
            ),
            (
                "token restored",
                hidden,
                json!({"visibility":token(&visible)}),
                true,
            ),
        ];
        let mut failures = Vec::new();
        for (label, parent, child, expected) in cases {
            let result = named(parent, child);
            let partial =
                matches!(&result, Some((reason, false)) if reason.contains("foreignObject"));
            if (expected && !partial) || (!expected && result.is_some()) {
                failures.push((label, result));
            }
        }
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn a_foreign_object_with_only_hidden_content_is_not_named() {
        let word = |value: &str| json!({"kind":"keyword","value":value});
        let text = || json!({"kind":"text","parts":[{"kind":"literal","value":"x"}]});
        let div = |style: Value, child: Value| el("div", json!({}), style, vec![child]);
        let missing = |style: Value, children: Vec<Value>| {
            let object = el(
                "foreignObject",
                json!({"width":32,"height":16}),
                style,
                children,
            );
            super::missing(&drawing(vec![rect(8.0, 8.0), object]), &page(true))
        };
        let contents = json!({"display":word("contents")});
        let visible = || div(json!({"visibility":word("visible")}), text());
        let hidden = json!({"visibility":word("hidden")});
        let none = json!({"display":word("none")});
        let clear = json!({"opacity":{"kind":"number","value":0.0}});
        for style in [&none, &hidden, &clear] {
            let child = div(style.clone(), text());
            assert_eq!(missing(json!({}), vec![child.clone()]), None, "{style}");
            assert_eq!(missing(json!({}), vec![div(contents.clone(), child)]), None);
        }
        for style in [none.clone(), clear] {
            assert_eq!(missing(json!({}), vec![div(style, visible())]), None);
        }
        let color = json!({"background":{"kind":"color","value":"#ff0000"}});
        for result in [
            missing(json!({}), vec![div(hidden, visible())]),
            missing(json!({}), vec![div(contents, text())]),
            missing(json!({}), vec![div(none.clone(), text()), visible()]),
            missing(color, vec![div(none, text())]),
        ] {
            let (reason, all) = result.expect("visible foreignObject");
            assert!(reason.contains("foreignObject") && !all, "{reason}");
        }
    }

    #[test]
    fn a_part_that_the_page_hides_is_not_named() {
        let word = |value: &str| json!({"kind":"keyword","value":value});
        let object = |style: Value, inside: Value| {
            let inside = vec![el("div", json!({}), inside, vec![])];
            el("foreignObject", json!({}), style, inside)
        };
        let group = |attrs: Value, style: Value, part: Value| el("g", attrs, style, vec![part]);
        let plain = || object(json!({}), json!({}));
        let named = |part: Value| {
            super::missing(&drawing(vec![part, rect(8.0, 8.0)]), &page(true)).is_some()
        };
        let none = json!({"display": word("none")});
        let hidden = json!({"visibility": word("hidden")});
        let shown = json!({"visibility": word("visible")});
        let clear = json!({"opacity": {"kind":"number","value":0.0}});
        assert!(named(plain()));
        for style in [&none, &hidden, &clear] {
            assert!(!named(object(style.clone(), json!({}))), "{style}");
            assert!(!named(group(json!({}), style.clone(), plain())), "{style}");
        }
        for attrs in [
            json!({"display":"none"}),
            json!({"visibility":"hidden"}),
            json!({"opacity":"0"}),
        ] {
            assert!(!named(group(attrs.clone(), json!({}), plain())), "{attrs}");
        }
        // Only `visibility` can be taken back further inside.
        assert!(named(object(hidden.clone(), shown.clone())));
        assert!(named(group(
            json!({}),
            hidden,
            object(shown.clone(), json!({}))
        )));
        assert!(!named(group(json!({}), none, object(shown, json!({})))));
    }

    /// Chrome clips the rect of an objectBoundingBox clip path against the box of every
    /// child, so a child of the group cannot be left out alone: the group is left out as a
    /// whole and reported.
    #[test]
    fn nothing_is_left_out_under_a_bounding_box_effect() {
        let node = drawing(vec![el(
            "g",
            json!({"clip-path":"url(#c)"}),
            json!({}),
            vec![
                el(
                    "foreignObject",
                    json!({"width":32,"height":16}),
                    json!({}),
                    vec![words()],
                ),
                rect(8.0, 8.0),
            ],
        )]);
        assert_eq!(alpha(&pixels(&node), 4, 4), 0);
        let found = issues(&node);
        assert!(
            found.len() == 1 && found[0].contains("left out of the drawing: g:"),
            "{found:?}"
        );
    }

    /// Chrome fits `viewBox="0 0 16 16"` into a 32 x 16 box with xMidYMid meet: the
    /// drawing spans x = 8 to 24, not the whole box.
    #[test]
    fn the_layout_box_sizes_the_outermost_viewport() {
        let node = el(
            "svg",
            json!({"width":16,"height":16,"viewBox":"0 0 16 16"}),
            json!({}),
            vec![rect(16.0, 16.0)],
        );
        let svg = crate::serialized_inline_svg_in_box(
            &node,
            None,
            &crate::RenderEnv::default(),
            (Some((32.0, 16.0)), Vec::new()),
        )
        .expect("serialize");
        let tree = usvg::Tree::from_str(&svg, &crate::svg_options(&svg)).expect("parse");
        let mut drawn = resvg::tiny_skia::Pixmap::new(32, 16).expect("pixmap");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut drawn.as_mut(),
        );
        assert_eq!(
            (
                alpha(&drawn, 4, 8),
                alpha(&drawn, 16, 8),
                alpha(&drawn, 28, 8)
            ),
            (0, 255, 0)
        );
    }

    /// Chrome fills `.cls-1{fill:#ff0000}` from a `<style>` inside the drawing; a sheet
    /// that reaches the renderer was not read by the cascade, so the drawing is refused.
    #[test]
    fn an_unread_style_sheet_refuses_the_drawing() {
        let sheet = |text: &str| {
            let mut style = el("style", json!({}), json!({}), vec![]);
            style["children"] = json!([{"kind":"text","parts":[{"kind":"literal","value":text}]}]);
            drawing(vec![style, rect(8.0, 8.0)])
        };
        assert!(
            crate::serialized_inline_svg(
                &sheet(".cls-1{fill:#ff0000}"),
                None,
                &crate::RenderEnv::default()
            )
            .is_err()
        );
        assert!(
            crate::serialized_inline_svg(&sheet("  "), None, &crate::RenderEnv::default()).is_ok()
        );
    }

    #[test]
    fn an_offset_moves_a_trim_around_the_outline() {
        let shown = |start, end, offset| {
            let round = |share: f64| (share * 1000.0).round() / 1000.0;
            let parts = shown_parts(start, end, offset).into_iter();
            parts
                .map(|(from, to)| (round(from), round(to)))
                .collect::<Vec<_>>()
        };
        assert_eq!(shown(0.2, 0.6, 0.1), [(0.3, 0.7)]);
        assert_eq!(shown(0.2, 0.6, 0.6), [(0.0, 0.2), (0.8, 1.0)]);
        assert_eq!(shown(0.2, 1.0, 1.0), [(0.2, 1.0)]);
        assert_eq!(shown(0.5, 0.5, 0.3), []);
        assert_eq!(shown(0.6, 0.2, 0.0), []);
        // Before the start of the outline lies nothing.
        assert_eq!(shown(0.2, 0.6, -0.4), [(0.0, 0.2)]);
    }

    #[test]
    fn an_unfilled_outline_trim_becomes_one_dash() {
        let trimmed = |attrs: Value| {
            drawing(vec![el(
                "path",
                attrs,
                json!({
                    "pathTrimStart":{"kind":"number","value":0.25},
                    "pathTrimEnd":{"kind":"number","value":0.75},
                }),
                vec![],
            )])
        };
        let line = json!({"id":"l","d":"M0 8H32","fill":"none","stroke":"#000","strokeWidth":"4"});
        let node = trimmed(line);
        let drawn = pixels(&node);
        assert_eq!(
            (
                alpha(&drawn, 4, 8),
                alpha(&drawn, 16, 8),
                alpha(&drawn, 28, 8)
            ),
            (0, 255, 0)
        );
        assert!(issues(&node).is_empty(), "{:?}", issues(&node));
        // A filled outline is trimmed differently by each platform.
        let filled = trimmed(json!({"d":"M0 8H32","stroke":"#000","strokeWidth":"4"}));
        assert_eq!(alpha(&pixels(&filled), 4, 8), 255);
        assert!(
            issues(&filled)[0].starts_with("pathTrimStart"),
            "{:?}",
            issues(&filled)
        );
    }

    #[test]
    fn a_single_subpath_length_includes_curves_and_the_closing_segment() {
        let mut builder = usvg::tiny_skia_path::PathBuilder::new();
        builder.move_to(0.0, 0.0);
        builder.line_to(10.0, 0.0);
        builder.line_to(10.0, 10.0);
        builder.close();
        let triangle = builder.finish().expect("path");
        let length = super::outline_length(&triangle).expect("length");
        assert!((length - (20.0 + 200f64.sqrt())).abs() < 1e-3, "{length}");
        let mut builder = usvg::tiny_skia_path::PathBuilder::new();
        builder.move_to(0.0, 0.0);
        builder.cubic_to(0.0, 0.0, 10.0, 0.0, 10.0, 0.0);
        builder.move_to(0.0, 5.0);
        builder.line_to(1.0, 5.0);
        let two = builder.finish().expect("path");
        assert_eq!(super::outline_length(&two), None);
    }
}
