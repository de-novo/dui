//! Strokes the serializer draws apart from their fill, for what the rasterizer cannot
//! draw on a stroke itself: a fixed width, a side of the outline, a wave. The element keeps
//! its fill and gives its stroke to a sibling drawn right after it, so the order of fill
//! and stroke stays the default one.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::SvgWalk;

/// Draws the element's stroke apart when one concept asks for it, returning the sibling.
/// One stroke takes one of them; another one on the same element is reported.
pub(crate) fn split(
    tag: &str,
    attrs: &mut BTreeMap<String, String>,
    dom_id: Option<&str>,
    walk: &mut SvgWalk,
) -> Option<String> {
    let sibling = [
        super::fixed_stroke::split,
        super::stroke_alignment::split,
        super::stroke_wave::split,
    ]
    .into_iter()
    .find_map(|split| split(tag, attrs, dom_id, walk));
    for (attribute, property) in [
        ("vector-effect", "strokeScaling"),
        ("stroke-alignment", "strokeAlignment"),
        ("stroke-wave-amplitude", "strokeWaveAmplitude"),
        ("stroke-wave-length", "strokeWaveLength"),
    ] {
        if attrs.remove(attribute).is_some() {
            walk.issues.push((
                property.into(),
                "only one of a fixed, one-sided or wavy stroke is drawn on one element".into(),
            ));
        }
    }
    sibling
}

/// The elements whose stroke can be drawn apart.
pub(super) const SHAPES: &[&str] = &[
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon",
];

/// What strokes the outline: these move from the element to its sibling.
const STROKE: &[&str] = &[
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-opacity",
];

/// What gives a shape its outline in its own user space.
const GEOMETRY: &[&str] = &[
    "d",
    "x",
    "y",
    "width",
    "height",
    "rx",
    "ry",
    "cx",
    "cy",
    "r",
    "x1",
    "y1",
    "x2",
    "y2",
    "points",
    "pathLength",
];

/// Whether the element strokes its outline.
pub(super) fn stroked(attrs: &BTreeMap<String, String>) -> bool {
    attrs
        .get("stroke")
        .is_some_and(|paint| paint.trim() != "none")
}

/// Why the stroke of this element cannot be drawn apart, if it cannot: drawing it apart
/// would change how group effects, markers or a stroke painted first combine.
pub(super) fn refusal(tag: &str, attrs: &BTreeMap<String, String>) -> Option<&'static str> {
    if !SHAPES.contains(&tag) {
        return Some("is drawn on shapes only");
    }
    let effects = [
        "opacity",
        "filter",
        "mask",
        "clip-path",
        "marker-start",
        "marker-mid",
        "marker-end",
    ];
    let stroke_first = attrs
        .get("paint-order")
        .is_some_and(|order| order.trim_start().starts_with("stroke"));
    (effects.iter().any(|name| attrs.contains_key(*name)) || stroke_first)
        .then_some("with group effects, markers or the stroke first is not drawn")
}

/// Takes the stroke off the element and returns it as attributes for the sibling, with
/// the width times `widen`.
pub(super) fn take_stroke(attrs: &mut BTreeMap<String, String>, widen: f64) -> String {
    let mut stroke = String::new();
    for name in STROKE {
        let Some(mut value) = attrs.remove(*name) else {
            continue;
        };
        if *name == "stroke-width"
            && let Ok(width) = value.trim().parse::<f64>()
        {
            value = (width * widen).to_string();
        }
        let _ = write!(stroke, " {name}=\"{}\"", crate::xml_escape(&value));
    }
    if widen != 1.0 && !attrs.contains_key("stroke-width") && !stroke.contains("stroke-width") {
        let _ = write!(stroke, " stroke-width=\"{widen}\"");
    }
    attrs.insert("stroke".into(), "none".into());
    stroke
}

/// The element's outline attributes, to draw the same outline again.
pub(super) fn geometry(attrs: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for (name, value) in attrs {
        if GEOMETRY.contains(&name.as_str()) {
            let _ = write!(out, " {name}=\"{}\"", crate::xml_escape(value));
        }
    }
    out
}

/// The group the sibling is drawn in: the element's own transform.
pub(super) fn own_transform(attrs: &BTreeMap<String, String>) -> String {
    attrs
        .get("transform")
        .map(|transform| format!(" transform=\"{}\"", crate::xml_escape(transform)))
        .unwrap_or_default()
}

/// Asks the first pass to measure the outline of the element `id`.
pub(super) fn request(walk: &mut SvgWalk, id: &str) {
    if !walk.outline_requests.iter().any(|other| other == id) {
        walk.outline_requests.push(id.to_owned());
    }
}

/// The outlines `walk.outline_requests` names on the first pass's drawing: their path in
/// the element's user space and the mapping from that space to the drawing's root space.
pub(super) fn measure(tree: &usvg::Tree, walk: &mut SvgWalk) {
    for id in std::mem::take(&mut walk.outline_requests) {
        let path = match tree.node_by_id(&id) {
            Some(usvg::Node::Path(path)) => Some(path.as_ref().clone()),
            // An element with a transform of its own is a group around its outline.
            Some(usvg::Node::Group(group)) => match group.children() {
                [usvg::Node::Path(path)] => Some(path.as_ref().clone()),
                _ => None,
            },
            Some(usvg::Node::Image(_) | usvg::Node::Text(_)) | None => None,
        };
        if let Some(path) = path {
            walk.outlines
                .insert(id, (path.data().clone(), path.abs_transform()));
        }
    }
}

/// SVG path data of a measured outline.
pub(super) fn path_data(path: &usvg::tiny_skia_path::Path) -> String {
    use usvg::tiny_skia_path::PathSegment as S;
    let mut out = String::new();
    for segment in path.segments() {
        let _ = match segment {
            S::MoveTo(p) => write!(out, "M{} {}", p.x, p.y),
            S::LineTo(p) => write!(out, "L{} {}", p.x, p.y),
            S::QuadTo(c, p) => write!(out, "Q{} {} {} {}", c.x, c.y, p.x, p.y),
            S::CubicTo(c1, c2, p) => {
                write!(out, "C{} {} {} {} {} {}", c1.x, c1.y, c2.x, c2.y, p.x, p.y)
            }
            S::Close => write!(out, "Z"),
        };
    }
    out
}
