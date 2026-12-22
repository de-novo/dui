//! The coordinate systems the outer and nested `<svg>` elements establish.

use super::{
    geometry::{SvgMatrix, SvgViewport},
    lengths::{
        SvgLengthAxis, parse_svg_length, svg_geometry_from_attribute, svg_length_prop,
        svg_non_negative, svg_numbers, svg_prop_checked,
    },
    transforms::svg_transform_matrix,
};
use dui_core::source_model as sm;

/// The `viewBox` of an SVG viewport. Absent is `Ok(None)`. A list that does not parse, or a
/// non-positive width or height (an error or disabled rendering per SVG 2 §8.6), is unproven
/// rather than silently treated as absent.
pub(super) fn svg_view_box(element: &sm::Element) -> Result<Option<(f64, f64, f64, f64)>, String> {
    let Some(text) = svg_prop_checked(element, "viewBox")? else {
        return Ok(None);
    };
    match svg_numbers(&text).as_deref() {
        Some(&[x, y, width, height]) if width > 0.0 && height > 0.0 => {
            Ok(Some((x, y, width, height)))
        }
        _ => Err("SVG viewBox is not a proven positive rectangle".to_owned()),
    }
}

/// SVG 2 §8.2. The default preserveAspectRatio is xMidYMid meet; `none` uses the
/// independent x/y scales. Only the exact `<align> [meet | slice]` grammar is accepted;
/// anything else stays unproven rather than guessing the browser's error handling.
pub(super) fn svg_viewport_matrix(
    element: &sm::Element,
    width: f64,
    height: f64,
) -> Result<SvgMatrix, String> {
    let Some((vb_x, vb_y, vb_width, vb_height)) = svg_view_box(element)? else {
        return Ok(SvgMatrix::identity());
    };
    if width <= 0.0 || height <= 0.0 {
        return Err("SVG viewport has no positive proven size".to_owned());
    }
    let preserve = svg_prop_checked(element, "preserveAspectRatio")?;
    let (align, meet_or_slice) = match preserve.as_deref() {
        None => ("xMidYMid", "meet"),
        Some(text) => {
            let parts: Vec<&str> = text.split_whitespace().collect();
            match parts.as_slice() {
                [align] => (*align, "meet"),
                [align, meet_or_slice] => (*align, *meet_or_slice),
                _ => {
                    return Err("SVG preserveAspectRatio value is not proven".to_owned());
                }
            }
        }
    };
    let (x_align, y_align) = match align {
        "none" => ("", ""),
        "xMinYMin" => ("min", "min"),
        "xMidYMin" => ("mid", "min"),
        "xMaxYMin" => ("max", "min"),
        "xMinYMid" => ("min", "mid"),
        "xMidYMid" => ("mid", "mid"),
        "xMaxYMid" => ("max", "mid"),
        "xMinYMax" => ("min", "max"),
        "xMidYMax" => ("mid", "max"),
        "xMaxYMax" => ("max", "max"),
        _ => return Err("SVG preserveAspectRatio alignment is not proven".to_owned()),
    };
    if !matches!(meet_or_slice, "meet" | "slice") {
        return Err("SVG preserveAspectRatio meet/slice value is unsupported".to_owned());
    }
    let mut sx = width / vb_width;
    let mut sy = height / vb_height;
    if align != "none" {
        let scale = if meet_or_slice == "meet" {
            sx.min(sy)
        } else {
            sx.max(sy)
        };
        sx = scale;
        sy = scale;
    }
    let mut tx = -vb_x * sx;
    let mut ty = -vb_y * sy;
    match x_align {
        "mid" => tx += (width - vb_width * sx) / 2.0,
        "max" => tx += width - vb_width * sx,
        _ => {}
    }
    match y_align {
        "mid" => ty += (height - vb_height * sy) / 2.0,
        "max" => ty += height - vb_height * sy,
        _ => {}
    }
    let out = SvgMatrix {
        a: sx,
        b: 0.0,
        c: 0.0,
        d: sy,
        e: tx,
        f: ty,
    };
    if !out.finite() {
        return Err("SVG viewport transform is not finite".to_owned());
    }
    Ok(out)
}

/// Nested `<svg>` viewport matrix (from its inner user space to its parent's user space,
/// including its own `transform`, `x`/`y` offset, and `viewBox`/`preserveAspectRatio`) and
/// the inner `SvgViewport` coordinate-system size seen by its descendants.
pub(super) fn nested_svg_viewport(
    element: &sm::Element,
    parent_viewport: Option<SvgViewport>,
) -> Result<(SvgMatrix, SvgViewport), String> {
    for prop in ["x", "y", "width", "height"] {
        svg_geometry_from_attribute(element, prop)?;
    }
    let x = svg_length_prop(
        element,
        "x",
        0.0,
        SvgLengthAxis::Horizontal,
        parent_viewport,
    )?;
    let y = svg_length_prop(element, "y", 0.0, SvgLengthAxis::Vertical, parent_viewport)?;
    let width = match svg_prop_checked(element, "width")? {
        Some(raw) => svg_non_negative(
            parse_svg_length(&raw, "width", SvgLengthAxis::Horizontal, parent_viewport)?,
            "width",
        )?,
        None => {
            let Some(vp) = parent_viewport else {
                return Err(
                    "nested SVG viewport size requires a proven enclosing viewport".to_owned(),
                );
            };
            vp.width
        }
    };
    let height = match svg_prop_checked(element, "height")? {
        Some(raw) => svg_non_negative(
            parse_svg_length(&raw, "height", SvgLengthAxis::Vertical, parent_viewport)?,
            "height",
        )?,
        None => {
            let Some(vp) = parent_viewport else {
                return Err(
                    "nested SVG viewport size requires a proven enclosing viewport".to_owned(),
                );
            };
            vp.height
        }
    };
    if width <= 0.0 || height <= 0.0 {
        return Err("nested SVG viewport has no positive proven size".to_owned());
    }
    let view_matrix = svg_viewport_matrix(element, width, height)?;
    let inner_viewport = match svg_view_box(element)? {
        Some((_, _, vb_width, vb_height)) => SvgViewport {
            width: vb_width,
            height: vb_height,
        },
        None => SvgViewport { width, height },
    };
    let own_transform = svg_transform_matrix(element)?;
    let matrix = own_transform
        .multiply(SvgMatrix::translate(x, y))
        .multiply(view_matrix);
    if !matrix.finite() {
        return Err("nested SVG viewport transform is not finite".to_owned());
    }
    Ok((matrix, inner_viewport))
}

#[cfg(test)]
mod tests {
    use super::svg_viewport_matrix;
    use crate::layout_reads::{
        rects::VisualMatrix,
        svg::tests::{assert_rect_close, el, lit, run_svg_fixture, visual_matrix, with_xpath},
    };
    use dui_core::source_model as sm;

    #[test]
    fn svg_outer_css_transform_and_preserve_aspect_ratio_match_chrome() {
        // Matches Chrome probe 5 `s_rot_default_origin`: outer <svg> 100x60 at (0, 200)
        // rotated 90deg around default 50% 50% (50, 30).
        let rect = with_xpath(
            el(
                "r",
                "rect",
                &[("x", "0"), ("y", "0"), ("width", "20"), ("height", "10")],
                Vec::new(),
            ),
            "/svg[1]/rect[1]",
        );
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "100"),
                ("height", "60"),
                ("viewBox", "0 0 100 60"),
            ],
            vec![sm::Node::Element(rect)],
        );
        // T(0, 200) * T(50, 30) * R(90) * T(-50, -30) = (a=0, b=1, c=-1, d=0, e=80, f=180)
        let vis = visual_matrix(
            20.0,
            180.0,
            60.0,
            100.0,
            VisualMatrix {
                a: 0.0,
                b: 1.0,
                c: -1.0,
                d: 0.0,
                e: 80.0,
                f: 180.0,
            },
        );
        let (boxes, unresolved) = run_svg_fixture(svg, (0.0, 200.0), (100.0, 60.0), Some(vis));
        assert!(unresolved.is_empty(), "{unresolved:?}");
        assert_rect_close(
            &boxes["/svg[1]/rect[1]"],
            (70.0, 180.0, 10.0, 20.0),
            "outer_rot90",
        );

        // preserveAspectRatio="none bogus" stays unproven; "none meet" / "none slice" work.
        let mut par_svg = el("s", "svg", &[("viewBox", "0 0 50 50")], Vec::new());
        par_svg
            .props
            .insert("preserveAspectRatio".to_owned(), lit("none bogus"));
        assert!(svg_viewport_matrix(&par_svg, 200.0, 100.0).is_err());
        par_svg
            .props
            .insert("preserveAspectRatio".to_owned(), lit("none slice"));
        let m = svg_viewport_matrix(&par_svg, 200.0, 100.0).expect("none slice");
        assert_eq!((m.a, m.d, m.e, m.f), (4.0, 2.0, 0.0, 0.0));
    }
}
