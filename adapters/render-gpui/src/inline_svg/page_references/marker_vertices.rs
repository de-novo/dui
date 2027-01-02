//! Decide only whether a middle marker can be requested. Unknown geometry
//! keeps the existing notice. This query never alters the serialized drawing.
use serde_json::Value;
use svgtypes::{NumberListParser, PathParser, PathSegment as Segment};

pub(super) fn middle(
    node: &Value,
    declarations: &[&Value],
    font_size: f64,
    env: &crate::RenderEnv,
) -> Option<bool> {
    match node["tag"].as_str()? {
        "line" => Some(false),
        "polygon" | "polyline" => {
            let points = crate::literal_prop(node, "points")?;
            let mut coordinates = 0usize;
            for number in NumberListParser::from(points.as_str()?.trim()) {
                number.ok()?;
                coordinates += 1;
            }
            // A polygon adds a return edge. An incomplete pair is ambiguous.
            if !coordinates.is_multiple_of(2) {
                return None;
            }
            Some(coordinates >= if node["tag"] == "polygon" { 4 } else { 6 })
        }
        "path" => {
            // Use the serializer's typed conversion. A raw copy of the SVG d
            // attribute has no typed conversion and leaves the attribute intact.
            if let Some(winner) = declarations
                .iter()
                .rev()
                .copied()
                .find(|d| d["property"] == "pathData")
            {
                if let Some(dui_layout::SvgStyle::Attribute("d", data)) =
                    crate::svg_files::svg_declaration("path", winner, font_size, env)
                {
                    return path_middle(&data);
                }
                if !crate::svg_files::is_outline_attribute(node, "pathData")
                    || winner["value"]["text"] != node["props"]["d"]["value"].as_str()?.trim()
                {
                    return None;
                }
            }
            path_middle(crate::literal_prop(node, "d")?.as_str()?)
        }
        _ => None,
    }
}

// Count authored edges before rasterization splits an arc into curves. Keep
// zero-length lines (they still have vertices), but an arc back to its exact
// starting point is omitted. Multiple subpaths keep the conservative result.
fn path_middle(data: &str) -> Option<bool> {
    let mut at = (0.0, 0.0);
    let mut moved = false;
    let mut closed = false;
    let mut edges = 0usize;
    for item in PathParser::from(data) {
        let segment = item.ok()?;
        if closed {
            return None;
        }
        let destination =
            |abs: bool, x: f64, y: f64| if abs { (x, y) } else { (at.0 + x, at.1 + y) };
        match segment {
            Segment::MoveTo { abs, x, y } => {
                if moved {
                    return None;
                }
                moved = true;
                at = destination(abs, x, y);
                continue;
            }
            Segment::ClosePath { .. } => {
                closed = true;
            }
            Segment::HorizontalLineTo { abs, x } => at.0 = if abs { x } else { at.0 + x },
            Segment::VerticalLineTo { abs, y } => at.1 = if abs { y } else { at.1 + y },
            Segment::EllipticalArc { abs, x, y, .. } => {
                let end = destination(abs, x, y);
                if end == at {
                    continue;
                }
                at = end;
            }
            Segment::LineTo { abs, x, y }
            | Segment::CurveTo { abs, x, y, .. }
            | Segment::SmoothCurveTo { abs, x, y, .. }
            | Segment::Quadratic { abs, x, y, .. }
            | Segment::SmoothQuadratic { abs, x, y } => at = destination(abs, x, y),
        }
        edges += 1;
    }
    Some(edges >= 2)
}
