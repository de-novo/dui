//! Fixed strokes (SVG 2 §13.1 `vector-effect: non-scaling-stroke`): the outline is
//! stroked in the host coordinate space, so neither the view box nor a transform scales
//! the stroke width or its dashes. The rasterizer scales every stroke, so the serializer
//! draws the stroke apart: the element keeps its fill, and a sibling strokes the outline,
//! mapped to the drawing's root space on a first pass, under the inverse of that mapping.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::SvgWalk;

const SHAPES: &[&str] = &[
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

/// An outline measured on the first pass: its path data in root space, and the matrix
/// from root space back to the element's parent space.
#[derive(Clone, Debug)]
pub(crate) struct Outline {
    data: String,
    back: [f32; 6],
}

/// Takes a fixed stroke off the element and returns the sibling that draws it, or asks
/// the first pass to measure the outline.
pub(crate) fn split(
    tag: &str,
    attrs: &mut BTreeMap<String, String>,
    dom_id: Option<&str>,
    walk: &mut SvgWalk,
) -> Option<String> {
    let fixed = attrs
        .remove("vector-effect")
        .is_some_and(|value| value.trim() == "non-scaling-stroke");
    let stroked = attrs
        .get("stroke")
        .is_some_and(|paint| paint.trim() != "none");
    if !fixed || !stroked {
        return None;
    }
    let unsupported = |walk: &mut SvgWalk, reason: &str| {
        walk.issues
            .push(("strokeScaling".into(), reason.to_owned()));
        None
    };
    if !SHAPES.contains(&tag) {
        return unsupported(walk, "a fixed stroke is drawn on shapes only");
    }
    // Drawing the stroke apart would change how these combine fill and stroke.
    if [
        "opacity",
        "filter",
        "mask",
        "clip-path",
        "marker-start",
        "marker-mid",
        "marker-end",
    ]
    .iter()
    .any(|name| attrs.contains_key(*name))
        || attrs
            .get("paint-order")
            .is_some_and(|order| order.trim_start().starts_with("stroke"))
    {
        return unsupported(
            walk,
            "a fixed stroke with group effects, markers or the stroke first is not drawn",
        );
    }
    let Some(id) = dom_id else {
        return unsupported(walk, "the element with a fixed stroke cannot be measured");
    };
    let Some(outline) = walk.outlines.get(id).cloned() else {
        if !walk.fixed_strokes.iter().any(|other| other == id) {
            walk.fixed_strokes.push(id.to_owned());
        }
        return None;
    };
    let mut stroke = String::new();
    for name in STROKE {
        if let Some(value) = attrs.remove(*name) {
            let _ = write!(stroke, " {name}=\"{}\"", crate::xml_escape(&value));
        }
    }
    attrs.insert("stroke".into(), "none".into());
    let own = attrs
        .get("transform")
        .map(|transform| format!(" transform=\"{}\"", crate::xml_escape(transform)))
        .unwrap_or_default();
    let [a, b, c, d, e, f] = outline.back;
    Some(format!(
        "<g{own}><g transform=\"matrix({a} {b} {c} {d} {e} {f})\"><path d=\"{}\" fill=\"none\"{stroke}/></g></g>",
        outline.data
    ))
}

/// Measures the outlines `walk.fixed_strokes` names on the first pass's drawing.
pub(crate) fn measure(tree: &usvg::Tree, walk: &mut SvgWalk) {
    for id in std::mem::take(&mut walk.fixed_strokes) {
        let path = match tree.node_by_id(&id) {
            Some(usvg::Node::Path(path)) => Some(path.as_ref().clone()),
            // An element with a transform of its own is a group around its outline.
            Some(usvg::Node::Group(group)) => match group.children() {
                [usvg::Node::Path(path)] => Some(path.as_ref().clone()),
                _ => None,
            },
            Some(usvg::Node::Image(_) | usvg::Node::Text(_)) | None => None,
        };
        let outline = path.and_then(|path| {
            let to_root = path.abs_transform();
            let data = path.data().clone().transform(to_root)?;
            // Under the element's own transform, root space comes back through the
            // inverse of the element's whole mapping to root space.
            let back = to_root.invert()?;
            Some(Outline {
                data: path_data(&data),
                back: [back.sx, back.ky, back.kx, back.sy, back.tx, back.ty],
            })
        });
        match outline {
            Some(outline) => {
                walk.outlines.insert(id, outline);
            }
            None => walk.issues.push((
                "strokeScaling".into(),
                "the outline of the fixed stroke cannot be measured".into(),
            )),
        }
    }
}

fn path_data(path: &usvg::tiny_skia_path::Path) -> String {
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
