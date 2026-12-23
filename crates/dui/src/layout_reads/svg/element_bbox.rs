//! The bounding box of one element in the user space of its parent.

use super::{
    geometry::{SvgRect, SvgViewport},
    rendering::{svg_container, svg_element_display_none, svg_never_rendered},
    shapes::svg_primitive_bbox,
    transforms::svg_transform_matrix,
    viewports::nested_svg_viewport,
};
use dui_core::source_model as sm;

/// Object bounding box (`getBBox()`) of `element` in `element`'s own inner user coordinate
/// system (before `element`'s own `transform`, and for a nested `<svg>`, in its own inner
/// `viewBox` user space). Returns `Ok(None)` when the element renders no geometry (never-
/// rendered sources, `display: none`, zero-sized `rect`/`circle`/`ellipse`, empty `path`/
/// `polyline`/`polygon`, or empty containers), so it does not expand a parent container's
/// union.
pub(super) fn svg_element_local_bbox(
    element: &sm::Element,
    viewport: Option<SvgViewport>,
    depth: usize,
) -> Result<Option<SvgRect>, String> {
    if depth > 64 {
        return Err("SVG element nesting exceeds the bounded proof depth".to_owned());
    }
    if svg_never_rendered(&element.tag) || svg_element_display_none(element)? {
        return Ok(None);
    }
    if svg_container(&element.tag) {
        let mut rect: Option<SvgRect> = None;
        for child in &element.children {
            let sm::Node::Element(child) = child else {
                continue;
            };
            if svg_never_rendered(&child.tag) || svg_element_display_none(child)? {
                continue;
            }
            let (child_matrix, child_local) = if child.tag.eq_ignore_ascii_case("svg") {
                let (nested_matrix, nested_viewport) = nested_svg_viewport(child, viewport)?;
                let local = svg_element_local_bbox(child, Some(nested_viewport), depth + 1)?;
                (nested_matrix, local)
            } else {
                let local = svg_element_local_bbox(child, viewport, depth + 1)?;
                let matrix = svg_transform_matrix(child)?;
                (matrix, local)
            };
            let Some(child_local) = child_local else {
                continue;
            };
            let child_in_parent = child_matrix.transform_rect(child_local)?;
            // Whether a zero-width or zero-height rendered child box widens its parent's
            // union is engine-specific; leave such parents unproven.
            if child_local.width == 0.0
                || child_local.height == 0.0
                || child_in_parent.width == 0.0
                || child_in_parent.height == 0.0
            {
                return Err("a degenerate SVG child box contribution is not proven".to_owned());
            }
            rect = Some(rect.map_or(child_in_parent, |left| left.union(child_in_parent)));
        }
        return Ok(rect);
    }
    let rect = svg_primitive_bbox(element, viewport)?;
    for child in &element.children {
        let sm::Node::Element(child) = child else {
            continue;
        };
        if svg_never_rendered(&child.tag) || svg_element_display_none(child)? {
            continue;
        }
        return Err(format!(
            "rendered child element {} inside SVG primitive {} is unsupported",
            child.tag, element.tag
        ));
    }
    Ok(rect)
}

#[cfg(test)]
pub(super) fn svg_element_bbox(element: &sm::Element, depth: usize) -> Result<SvgRect, String> {
    if svg_never_rendered(&element.tag) || svg_element_display_none(element)? {
        return Ok(SvgRect::empty());
    }
    if element.tag.eq_ignore_ascii_case("svg") && depth > 0 {
        let (nested_matrix, nested_viewport) = nested_svg_viewport(element, None)?;
        let local = svg_element_local_bbox(element, Some(nested_viewport), depth)?
            .unwrap_or_else(SvgRect::empty);
        return nested_matrix.transform_rect(local);
    }
    let local = svg_element_local_bbox(element, None, depth)?.unwrap_or_else(SvgRect::empty);
    svg_transform_matrix(element)?.transform_rect(local)
}

#[cfg(test)]
mod tests {
    use super::svg_element_bbox;
    use crate::layout_reads::svg::tests::{el, loc};
    use dui_core::source_model as sm;

    #[test]
    fn svg_percentage_length_without_viewport_stays_unproven() {
        let rect = el(
            "r",
            "rect",
            &[("width", "50%"), ("height", "10")],
            Vec::new(),
        );
        assert!(svg_element_bbox(&rect, 0).is_err());
    }

    #[test]
    fn svg_non_literal_prop_and_unresolved_geometry_stay_unproven() {
        let mut dyn_rect = el("r", "rect", &[("height", "10")], Vec::new());
        dyn_rect.props.insert(
            "width".to_owned(),
            sm::Expr::Environment {
                fact: sm::EnvironmentFact::Language,
                resource: None,
            },
        );
        assert!(svg_element_bbox(&dyn_rect, 0).is_err());

        let mut var_path = el("p", "path", &[("d", "M0 0 L10 10")], Vec::new());
        var_path.unresolved_style.push(sm::UnresolvedStyle {
            css_property: Some("d".to_owned()),
            syntax: sm::StyleSyntax::Stylesheet,
            text: "d: var(--shape)".to_owned(),
            reason: "unresolved var".to_owned(),
            location: loc(),
        });
        assert!(svg_element_bbox(&var_path, 0).is_err());
    }
}
