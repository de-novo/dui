//! The matrix a shape gets from its `transform` attribute or CSS transform.

use super::{
    geometry::SvgMatrix,
    lengths::{svg_numbers, svg_prop_checked},
};
use dui_core::source_model as sm;

fn skew_tangent(angle_degrees: f64, function: &str) -> Result<f64, String> {
    if !angle_degrees.is_finite() || (angle_degrees.rem_euclid(180.0) - 90.0).abs() < 1e-6 {
        return Err(format!("SVG {function} angle is singular or non-finite"));
    }
    let tangent = angle_degrees.to_radians().tan();
    if tangent.is_finite() {
        Ok(tangent)
    } else {
        Err(format!("SVG {function} angle is not finite"))
    }
}

/// Parse an SVG `transform` presentation attribute list (CSS Transforms 1 §8 / SVG 2 §8.5):
/// `matrix`, `translate`, `scale`, `rotate`, `skewX`, and `skewY`.
pub(super) fn svg_attribute_transform_matrix(text: &str) -> Result<SvgMatrix, String> {
    let mut matrix = SvgMatrix::identity();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let open = rest
            .find('(')
            .ok_or_else(|| "SVG transform is not a proven function list".to_owned())?;
        // SVG transform-list function names are matched exactly; an unknown or differently
        // cased name stays unproven instead of being folded onto a known function.
        let name = rest[..open].trim();
        let close = rest[open..]
            .find(')')
            .map(|index| open + index)
            .ok_or_else(|| "SVG transform is not a proven function list".to_owned())?;
        let values = svg_numbers(&rest[open + 1..close])
            .ok_or_else(|| "SVG transform arguments are not a proven number list".to_owned())?;
        let next = match name {
            "matrix" if values.len() == 6 => SvgMatrix {
                a: values[0],
                b: values[1],
                c: values[2],
                d: values[3],
                e: values[4],
                f: values[5],
            },
            "translate" if !values.is_empty() && values.len() <= 2 => {
                SvgMatrix::translate(values[0], values.get(1).copied().unwrap_or(0.0))
            }
            "scale" if !values.is_empty() && values.len() <= 2 => {
                SvgMatrix::scale(values[0], values.get(1).copied().unwrap_or(values[0]))
            }
            "rotate" if values.len() == 1 || values.len() == 3 => {
                let (sin, cos) = values[0].to_radians().sin_cos();
                let rotate = SvgMatrix {
                    a: cos,
                    b: sin,
                    c: -sin,
                    d: cos,
                    e: 0.0,
                    f: 0.0,
                };
                if values.len() == 3 {
                    let (cx, cy) = (values[1], values[2]);
                    SvgMatrix::translate(cx, cy)
                        .multiply(rotate)
                        .multiply(SvgMatrix::translate(-cx, -cy))
                } else {
                    rotate
                }
            }
            "skewX" if values.len() == 1 => SvgMatrix {
                a: 1.0,
                b: 0.0,
                c: skew_tangent(values[0], "skewX")?,
                d: 1.0,
                e: 0.0,
                f: 0.0,
            },
            "skewY" if values.len() == 1 => SvgMatrix {
                a: 1.0,
                b: skew_tangent(values[0], "skewY")?,
                c: 0.0,
                d: 1.0,
                e: 0.0,
                f: 0.0,
            },
            _ => return Err(format!("SVG transform function {name} is unsupported")),
        };
        if !next.finite() {
            return Err("SVG transform is not finite".to_owned());
        }
        matrix = matrix.multiply(next);
        if !matrix.finite() {
            return Err("SVG transform is not finite".to_owned());
        }
        rest = rest[close + 1..].trim_start();
        if let Some(after_comma) = rest.strip_prefix(',') {
            rest = after_comma.trim_start();
            if rest.is_empty() {
                return Err("SVG transform has a trailing comma".to_owned());
            }
        }
    }
    Ok(matrix)
}

fn transform_length_px(length: &sm::Length) -> Option<f64> {
    if matches!(length.unit, sm::LengthUnit::Px | sm::LengthUnit::Dp) && length.value.is_finite() {
        Some(length.value)
    } else {
        None
    }
}

/// Resolve an SVG element's CSS `transform-origin` in user-space pixels (SVG default is
/// `0 0`; explicit finite pixel lengths are supported when `transform-box` is not altered;
/// percentages, non-pixel units, conditional rules, and unresolved declarations stay
/// unproven).
fn svg_transform_origin(element: &sm::Element) -> Result<(f64, f64), String> {
    if element.unmodeled_style.iter().any(|entry| {
        matches!(
            entry.css_property.as_str(),
            "transform-origin" | "transform-box"
        )
    }) || element.unresolved_style.iter().any(|entry| {
        matches!(
            entry.css_property.as_deref(),
            Some("transform-origin" | "transform-box")
        )
    }) {
        return Err("SVG transform-origin is unproven".to_owned());
    }
    let resolve_axis = |property: sm::StyleProperty| -> Result<f64, String> {
        if element
            .style
            .iter()
            .any(|declaration| declaration.property == property && declaration.when.is_some())
        {
            return Err("SVG transform-origin is conditional".to_owned());
        }
        let Some(declaration) = element
            .style
            .iter()
            .rfind(|declaration| declaration.property == property)
        else {
            return Ok(0.0);
        };
        if let sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px | sm::LengthUnit::Dp,
        } = &declaration.value
            && value.is_finite()
        {
            return Ok(*value);
        }
        if let sm::StyleValue::Number { value } = &declaration.value
            && *value == 0.0
        {
            return Ok(0.0);
        }
        Err("SVG transform-origin is not a proven pixel length".to_owned())
    };
    Ok((
        resolve_axis(sm::StyleProperty::TransformOriginX)?,
        resolve_axis(sm::StyleProperty::TransformOriginY)?,
    ))
}

fn svg_css_zoom_inert(element: &sm::Element) -> Result<(), String> {
    if element
        .unmodeled_style
        .iter()
        .any(|entry| entry.css_property == "zoom")
        || element
            .unresolved_style
            .iter()
            .any(|entry| entry.css_property.as_deref() == Some("zoom"))
    {
        return Err("CSS zoom on SVG content is not proven".to_owned());
    }
    if element.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Zoom && declaration.when.is_some()
    }) {
        return Err("CSS zoom on SVG content is conditional".to_owned());
    }
    if let Some(declaration) = element
        .style
        .iter()
        .rfind(|declaration| declaration.property == sm::StyleProperty::Zoom)
    {
        let is_identity = matches!(
            &declaration.value,
            sm::StyleValue::Number { value } if (*value - 1.0).abs() <= 1e-12
        ) || matches!(
            &declaration.value,
            sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("normal")
        );
        if !is_identity {
            return Err("CSS zoom on SVG content is not proven".to_owned());
        }
    }
    Ok(())
}

/// Model transform operations are stored in paint order (the written order reversed), so each
/// operation pre-multiplies the accumulated matrix.
fn svg_css_transform_operations(
    operations: &[sm::TransformOperation],
) -> Result<SvgMatrix, String> {
    let mut matrix = SvgMatrix::identity();
    for operation in operations {
        let lengths = |length: &sm::Length, _basis: f64| transform_length_px(length);
        let full = dui_layout::transform::operation_matrix(operation, 0.0, 0.0, &lengths)
            .ok_or_else(|| "SVG transform length is not a proven pixel length".to_owned())?;
        let planar =
            full[2] == [0.0, 0.0, 1.0, 0.0] && (0..4).all(|row| row == 2 || full[row][2] == 0.0);
        let [a, b, c, d, e, f] =
            dui_layout::transform::affine(&dui_layout::transform::plane(&full))
                .filter(|_| planar)
                .ok_or_else(|| {
                    "SVG content has no depth; a 3D transform is not proven".to_owned()
                })?;
        let next = SvgMatrix { a, b, c, d, e, f };
        if !next.finite() {
            return Err("SVG transform is not finite".to_owned());
        }
        matrix = next.multiply(matrix);
        if !matrix.finite() {
            return Err("SVG transform is not finite".to_owned());
        }
    }
    Ok(matrix)
}

/// Transform list applying to SVG content. The final cascade winner is authoritative: it may
/// be the presentation attribute itself or an author override. Independent CSS transform
/// properties (`translate`, `rotate`, `scale`), `transform-box`, and CSS `transform-origin`
/// are checked uniformly whether the winning `transform` came from CSS or the SVG attribute.
pub(super) fn svg_transform_matrix(element: &sm::Element) -> Result<SvgMatrix, String> {
    svg_css_zoom_inert(element)?;
    if element.unmodeled_style.iter().any(|unmodeled| {
        matches!(
            unmodeled.css_property.as_str(),
            "transform-box" | "scale" | "rotate" | "translate"
        )
    }) || element.unresolved_style.iter().any(|unresolved| {
        matches!(
            unresolved.css_property.as_deref(),
            Some("transform-box" | "scale" | "rotate" | "translate")
        )
    }) {
        return Err(
            "independent or reference-box SVG transform properties are not proven".to_owned(),
        );
    }
    if element.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Transform && declaration.when.is_some()
    }) {
        return Err("SVG CSS transform is conditional".to_owned());
    }
    let attribute = svg_prop_checked(element, "transform")?;
    let presentation_text = attribute.as_deref().map(|raw| format!("transform:{raw};"));
    let is_presentation = |syntax: sm::StyleSyntax, text: &str| {
        syntax == sm::StyleSyntax::Inline && presentation_text.as_deref() == Some(text)
    };
    let raw_matrix = if let Some(declaration) = element
        .style
        .iter()
        .rfind(|declaration| declaration.property == sm::StyleProperty::Transform)
    {
        if let sm::StyleValue::Transforms { operations } = &declaration.value {
            svg_css_transform_operations(operations)?
        } else if let sm::StyleValue::Keyword { value } = &declaration.value
            && value.eq_ignore_ascii_case("none")
        {
            SvgMatrix::identity()
        } else if let sm::StyleValue::Unresolved { reason, .. } = &declaration.value {
            if let Some(raw) = attribute.as_deref()
                && is_presentation(declaration.from.syntax, &declaration.from.text)
            {
                svg_attribute_transform_matrix(raw)?
            } else {
                return Err(format!("SVG CSS transform is unproven ({reason})"));
            }
        } else {
            return Err("SVG CSS transform value is unsupported".to_owned());
        }
    } else {
        let has_other_transform_evidence = element
            .unmodeled_style
            .iter()
            .filter(|entry| entry.css_property == "transform")
            .any(|entry| !is_presentation(entry.syntax, &entry.text))
            || element
                .unresolved_style
                .iter()
                .filter(|entry| entry.css_property.as_deref() == Some("transform"))
                .any(|entry| !is_presentation(entry.syntax, &entry.text));
        if has_other_transform_evidence {
            return Err("SVG transform CSS evidence is unproven".to_owned());
        }
        attribute
            .as_deref()
            .map_or_else(|| Ok(SvgMatrix::identity()), svg_attribute_transform_matrix)?
    };
    if raw_matrix.is_translation_only() {
        return Ok(raw_matrix);
    }
    let (ox, oy) = svg_transform_origin(element)?;
    let matrix = if ox != 0.0 || oy != 0.0 {
        SvgMatrix::translate(ox, oy)
            .multiply(raw_matrix)
            .multiply(SvgMatrix::translate(-ox, -oy))
    } else {
        raw_matrix
    };
    if !matrix.finite() {
        return Err("SVG transform is not finite".to_owned());
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests {
    use super::svg_attribute_transform_matrix;
    use crate::layout_reads::{
        rects::VisualMatrix,
        svg::tests::{assert_rect_close, el, loc, run_svg_fixture, visual_matrix, with_xpath},
    };
    use dui_core::source_model as sm;

    #[test]
    fn svg_transform_origin_and_skew_singularities() {
        // Matches Chrome probe 5 `attr_rot_with_origin`: rotate(90) with transform-origin: 10px 10px.
        let mut rect = with_xpath(
            el(
                "r",
                "rect",
                &[
                    ("x", "10"),
                    ("y", "10"),
                    ("width", "20"),
                    ("height", "10"),
                    ("transform", "rotate(90)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/rect[1]",
        );
        for (prop, css, value) in [
            (
                sm::StyleProperty::TransformOriginX,
                "transform-origin-x",
                10.0,
            ),
            (
                sm::StyleProperty::TransformOriginY,
                "transform-origin-y",
                10.0,
            ),
        ] {
            rect.style.push(sm::StyleDeclaration {
                important: None,
                property: prop,
                value: sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px,
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Inline,
                    text: format!("{css}:{value}px;"),
                    location: loc(),
                },
            });
        }
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "200"),
                ("height", "100"),
                ("viewBox", "0 0 100 50"),
            ],
            vec![sm::Node::Element(rect)],
        );
        let vis = visual_matrix(
            20.0,
            30.0,
            200.0,
            100.0,
            VisualMatrix {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                e: 20.0,
                f: 30.0,
            },
        );
        let (boxes, unresolved) = run_svg_fixture(svg, (20.0, 30.0), (200.0, 100.0), Some(vis));
        assert!(unresolved.is_empty(), "{unresolved:?}");
        assert_rect_close(
            &boxes["/svg[1]/rect[1]"],
            (20.0, 50.0, 20.0, 40.0),
            "attr_rot_origin",
        );

        // Singular skew angles stay unproven instead of producing 1e16 floating-point artifacts.
        assert!(svg_attribute_transform_matrix("skewX(90)").is_err());
        assert!(svg_attribute_transform_matrix("skewY(-90)").is_err());
        assert!(svg_attribute_transform_matrix("skewX(270)").is_err());
        assert!(svg_attribute_transform_matrix("skewX(30)").is_ok());
        assert!(svg_attribute_transform_matrix("skewY(-15)").is_ok());
    }
}
