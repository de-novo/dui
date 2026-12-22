//! What the inline SVG serializer needs beyond one declaration at a time: elements it may
//! leave out, transforms composed from several styles, and outline trims measured on the
//! parsed drawing.

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

use dui_core::source_model as sm;

/// State shared by one serialization of an inline SVG drawing.
#[derive(Default)]
pub(crate) struct SvgWalk {
    /// Elements left out of the drawing, with the reason.
    pub dropped: Vec<String>,
    /// Styles the drawing cannot show, as (model property, reason).
    pub issues: Vec<(String, String)>,
    /// Elements whose outline trim needs the outline length, by DOM id.
    pub trims: Vec<String>,
    /// Measured outline lengths, by DOM id, for the second pass.
    pub lengths: BTreeMap<String, f64>,
}

/// Where an element sits in its drawing.
#[derive(Clone, Copy, Default)]
pub(crate) struct SvgScope {
    /// Whether leaving out this element changes nothing but its own painting. Inside a
    /// resource (clip path, mask, marker, pattern, filter, gradient, symbol), a `switch` or
    /// text, the element shapes what other elements draw, so it is never left out.
    pub droppable: bool,
    /// The user-space size of the nearest viewport.
    pub viewport: Option<(f64, f64)>,
}

impl SvgScope {
    /// The scope of the children of `node`.
    pub fn child(self, node: &Value, tag: &str) -> SvgScope {
        let droppable = self.droppable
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
        let viewport = if tag == "svg" {
            crate::svg_viewbox(node)
                .map(|(_, _, width, height)| (f64::from(width), f64::from(height)))
                .or_else(|| number_prop(node, "width").zip(number_prop(node, "height")))
        } else {
            self.viewport
        };
        SvgScope {
            droppable,
            viewport,
        }
    }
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

/// Elements that never paint and whose effect, if any, the expanded model already carries:
/// metadata, scripts and style sheets the cascade has read.
pub(crate) fn inert_tag(tag: &str) -> bool {
    matches!(tag, "metadata" | "script" | "style")
}

/// Whether `node` or a descendant has an id another element could reference.
fn has_id(node: &Value) -> bool {
    crate::literal_prop(node, "id").is_some()
        || node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .any(has_id)
}

/// Whether a child that cannot be serialized may be left out of the drawing. The rest of
/// the drawing is then exactly what it would be with the element: SVG elements do not
/// move one another, and nothing can reference an element without an id.
pub(crate) fn may_drop(scope: SvgScope, child: &Value) -> bool {
    scope.droppable && !has_id(child)
}

fn typed(declaration: &Value) -> Option<sm::StyleValue> {
    let mut value = declaration.get("value")?;
    while value["kind"] == "token" {
        value = value.get("resolved")?;
    }
    sm::StyleValue::deserialize(value).ok()
}

fn last<'a>(declarations: &[&'a Value], property: &str) -> Option<&'a Value> {
    declarations
        .iter()
        .rev()
        .find(|declaration| declaration["property"] == property)
        .copied()
}

/// The transform attribute from the element's typed transform, origin and reference box.
/// An unresolved transform that is exactly the authored attribute keeps that attribute.
pub(crate) fn transform_attribute(
    node: &Value,
    tag: &str,
    declarations: &[&Value],
    font_size: f64,
    env: &crate::RenderEnv,
    scope: SvgScope,
    walk: &mut SvgWalk,
) -> Option<(&'static str, String)> {
    let transform = last(declarations, "transform")?;
    let value = typed(transform)?;
    if matches!(value, sm::StyleValue::Unresolved { .. }) {
        let authored = ["transform", "gradientTransform", "patternTransform"]
            .iter()
            .find_map(|name| crate::string_prop(node, name));
        let from = transform["from"]["text"].as_str().unwrap_or_default();
        if authored.is_some_and(|raw| from == format!("transform:{raw};")) {
            return None;
        }
    }
    let origin_x = last(declarations, "transformOriginX").and_then(typed);
    let origin_y = last(declarations, "transformOriginY").and_then(typed);
    let reference_box = last(declarations, "transformReferenceBox").and_then(typed);
    let style = dui_layout::svg_transform(
        tag,
        dui_layout::SvgTransformInput {
            transform: Some(&value),
            origin_x: origin_x.as_ref(),
            origin_y: origin_y.as_ref(),
            reference_box: reference_box.as_ref(),
            viewport: scope.viewport,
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
    )?;
    match style {
        dui_layout::SvgStyle::Attribute(name, text) => Some((name, text)),
        dui_layout::SvgStyle::Unsupported(reason) => {
            walk.issues.push(("transform".into(), reason.into()));
            None
        }
        dui_layout::SvgStyle::Inert => None,
    }
}

/// The dash pattern that shows the trimmed part of an outline. Every platform agrees only
/// when nothing fills the outline, no offset wraps the trim and no dash pattern is already
/// set: Android trims the filled path too, Core Animation only the stroke.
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
    if start <= 0.0 && end >= 1.0 && offset == 0.0 {
        return;
    }
    if offset != 0.0 {
        unsupported("platforms wrap an offset trim differently");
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
    if end <= start {
        attrs.insert("stroke".into(), "none".into());
        return;
    }
    let Some(length) = walk.lengths.get(id).copied() else {
        if !walk.trims.iter().any(|known| known == id) {
            walk.trims.push(id.to_owned());
        }
        return;
    };
    // One dash covers [start, end] of the length; the gap after it is longer than the
    // whole outline, so the pattern never repeats inside it.
    attrs.insert(
        "stroke-dasharray".into(),
        format!("{} {}", (end - start) * length, length * 2.0 + 1.0),
    );
    attrs.insert("stroke-dashoffset".into(), format!("{}", -start * length));
}

/// The outline lengths of the trimmed elements in a serialized drawing. An element with
/// more than one subpath is left out: SVG restarts a dash pattern on every subpath.
pub(crate) fn outline_lengths(svg: &str, ids: &[String], walk: &mut SvgWalk) {
    let Ok(tree) = usvg::Tree::from_str(svg, &crate::svg_options(svg)) else {
        return;
    };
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
        // A fill box needs the bounding box, which the serializer does not know.
        let fill_box = half(json!({
            "transform": rotate(180.0),
            "transformReferenceBox": {"kind":"keyword","value":"fillBox"},
        }));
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
    fn an_unknown_element_is_left_out_and_reported() {
        let node = drawing(vec![
            el(
                "foreignObject",
                json!({"width":32,"height":16}),
                json!({}),
                vec![],
            ),
            el("metadata", json!({}), json!({}), vec![]),
            el("rect", json!({"width":8,"height":8}), json!({}), vec![]),
        ]);
        assert_eq!(alpha(&pixels(&node), 4, 4), 255);
        let found = issues(&node);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("foreignObject"), "{found:?}");
        // Inside a clip path the element shapes another drawing, so nothing is drawn.
        let clipped = drawing(vec![el(
            "clipPath",
            json!({"id":"c"}),
            json!({}),
            vec![el("foreignObject", json!({}), json!({}), vec![])],
        )]);
        assert!(
            crate::serialized_inline_svg(&clipped, None, &crate::RenderEnv::default()).is_err()
        );
        // An element with an id may be referenced, so it is not left out either.
        let referenced = drawing(vec![el(
            "foreignObject",
            json!({"id":"f"}),
            json!({}),
            vec![],
        )]);
        assert!(
            crate::serialized_inline_svg(&referenced, None, &crate::RenderEnv::default()).is_err()
        );
    }

    #[test]
    fn typed_markers_and_nested_geometry_are_drawn() {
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
        let nested = pixels(&nested);
        assert_eq!((alpha(&nested, 2, 2), alpha(&nested, 30, 14)), (0, 255));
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
