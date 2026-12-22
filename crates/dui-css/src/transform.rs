//! CSS Transforms 1 and 2 transform functions, and the SVG 2 `transform` attribute.
//!
//! Every `<transform-function>` maps to one model operation. The model keeps the
//! operations in paint-time order: the first operation is the first one applied to a
//! point, which is the last one written (CSS Transforms 1 §6).

use dui_core::source_model::{self as m, StyleValue as V};

fn px(value: f64) -> m::Length {
    m::Length {
        value,
        unit: m::LengthUnit::Px,
    }
}

/// Split function arguments at top-level commas, or at whitespace when no comma is
/// written. The comma form is the CSS grammar; SVG also allows whitespace.
fn arguments(inner: &str) -> Option<(Vec<&str>, bool)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut comma = false;
    for (index, character) in inner.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                out.push(inner[start..index].trim());
                start = index + 1;
                comma = true;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    if comma {
        out.push(inner[start..].trim());
        if out.iter().any(|part| part.is_empty()) {
            return None;
        }
        return Some((out, true));
    }
    let whole = inner.trim();
    if whole.is_empty() {
        return Some((Vec::new(), false));
    }
    Some((crate::value::css_components(whole)?, false))
}

fn number(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    raw.parse::<f64>()
        .ok()
        .or_else(|| crate::evaluation::numeric_calc(raw))
        .filter(|value| value.is_finite())
}

/// `<number> | <percentage>`, where a percentage is the number divided by 100
/// (CSS Transforms 2 §12 scale functions).
fn number_or_percent(raw: &str, css: bool) -> Option<f64> {
    if css && let Some(percent) = raw.trim().strip_suffix('%') {
        return number(percent).map(|value| value / 100.0);
    }
    number(raw)
}

/// `<angle> | <zero>`. The SVG attribute grammar also takes unitless degrees.
fn angle(raw: &str, css: bool) -> Option<f64> {
    if let Some(degrees) = crate::value::angle_degrees_public(raw) {
        return Some(degrees);
    }
    let value = number(raw)?;
    (!css || value == 0.0).then_some(value)
}

/// A depth length: percentages are not allowed on the z axis.
fn depth(raw: &str, parse_length: &impl Fn(&str) -> Option<m::Length>) -> Option<m::Length> {
    parse_length(raw).filter(|length| length.unit != m::LengthUnit::Percent)
}

fn nonzero_depth(length: m::Length) -> Option<m::Length> {
    (length.value != 0.0).then_some(length)
}

fn translate(x: m::Length, y: m::Length, z: Option<m::Length>) -> m::TransformOperation {
    m::TransformOperation::Translate(m::TranslateOperation {
        translate: m::TranslateAxes {
            x,
            y,
            z: z.and_then(nonzero_depth),
        },
    })
}

fn scale(x: f64, y: f64, z: f64) -> m::TransformOperation {
    m::TransformOperation::Scale(m::ScaleOperation {
        scale: m::ScaleAxes {
            x,
            y,
            z: (z != 1.0).then_some(z),
        },
    })
}

fn rotate(degrees: f64) -> m::TransformOperation {
    m::TransformOperation::Rotate(m::RotateOperation {
        rotate: m::RotateDegrees {
            degrees: if degrees == 0.0 { 0.0 } else { degrees },
        },
    })
}

/// A rotation around `[x, y, z]`. A rotation around the positive or negative z axis is the
/// planar rotation, so it keeps the 2D form.
pub(crate) fn rotate_axis(x: f64, y: f64, z: f64, degrees: f64) -> Option<m::TransformOperation> {
    if x == 0.0 && y == 0.0 {
        // A zero direction vector has no rotation axis; it stays unresolved.
        if z == 0.0 {
            return None;
        }
        return Some(rotate(z.signum() * degrees));
    }
    Some(m::TransformOperation::Rotate3d(m::Rotate3dOperation {
        rotate3d: m::RotateAxisDegrees { x, y, z, degrees },
    }))
}

fn skew(x: f64, y: f64) -> m::TransformOperation {
    m::TransformOperation::Skew(m::SkewOperation {
        skew: m::SkewDegrees { x, y },
    })
}

/// Parse a transform function list. `css` selects the CSS grammar; otherwise the SVG 2
/// attribute grammar applies, with unitless user-space lengths and degrees and the extra
/// center form of `rotate()`. Any function outside the grammar rejects the whole list.
pub(crate) fn parse_list(
    raw: &str,
    parse_length: impl Fn(&str) -> Option<m::Length>,
    css: bool,
) -> Option<V> {
    let raw = raw.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("none") {
        return None;
    }
    let mut written = Vec::new();
    let mut rest = raw;
    while !rest.trim_start().is_empty() {
        rest = rest.trim_start();
        if !css {
            rest = rest.trim_start_matches(',').trim_start();
        }
        let open = rest.find('(')?;
        let name = rest[..open].trim();
        let mut depth = 0usize;
        let mut close = None;
        for (index, character) in rest[open..].char_indices() {
            match character {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + index);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close?;
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        written.extend(function(name, &rest[open + 1..close], &parse_length, css)?);
        rest = &rest[close + 1..];
    }
    written.reverse();
    (!written.is_empty()).then_some(V::Transforms {
        operations: written,
    })
}

/// One transform function as model operations in written order.
fn function(
    name: &str,
    inner: &str,
    parse_length: &impl Fn(&str) -> Option<m::Length>,
    css: bool,
) -> Option<Vec<m::TransformOperation>> {
    let (args, comma) = arguments(inner)?;
    // CSS separates arguments of more than one value with commas.
    if css && args.len() > 1 && !comma {
        return None;
    }
    let name = name.to_ascii_lowercase();
    let length = |raw: &str| parse_length(raw);
    let one = |op: m::TransformOperation| Some(vec![op]);
    match (name.as_str(), args.as_slice()) {
        ("translate", [x]) => one(translate(length(x)?, px(0.0), None)),
        ("translate", [x, y]) => one(translate(length(x)?, length(y)?, None)),
        ("translatex", [x]) => one(translate(length(x)?, px(0.0), None)),
        ("translatey", [y]) => one(translate(px(0.0), length(y)?, None)),
        ("translatez", [z]) if css => {
            one(translate(px(0.0), px(0.0), Some(depth(z, parse_length)?)))
        }
        ("translate3d", [x, y, z]) if css => one(translate(
            length(x)?,
            length(y)?,
            Some(depth(z, parse_length)?),
        )),
        ("scale", [x]) => {
            let x = number_or_percent(x, css)?;
            one(scale(x, x, 1.0))
        }
        ("scale", [x, y]) => one(scale(
            number_or_percent(x, css)?,
            number_or_percent(y, css)?,
            1.0,
        )),
        ("scalex", [x]) => one(scale(number_or_percent(x, css)?, 1.0, 1.0)),
        ("scaley", [y]) => one(scale(1.0, number_or_percent(y, css)?, 1.0)),
        ("scalez", [z]) if css => one(scale(1.0, 1.0, number_or_percent(z, css)?)),
        ("scale3d", [x, y, z]) if css => one(scale(
            number_or_percent(x, css)?,
            number_or_percent(y, css)?,
            number_or_percent(z, css)?,
        )),
        ("rotate" | "rotatez", [a]) => one(rotate(angle(a, css)?)),
        // SVG 2 §8.5: rotate(a cx cy) turns around the given point.
        ("rotate", [a, cx, cy]) if !css => {
            let (cx, cy) = (number(cx)?, number(cy)?);
            Some(vec![
                translate(px(cx), px(cy), None),
                rotate(angle(a, css)?),
                translate(px(-cx), px(-cy), None),
            ])
        }
        ("rotatex", [a]) if css => one(rotate_axis(1.0, 0.0, 0.0, angle(a, css)?)?),
        ("rotatey", [a]) if css => one(rotate_axis(0.0, 1.0, 0.0, angle(a, css)?)?),
        ("rotate3d", [x, y, z, a]) if css => one(rotate_axis(
            number(x)?,
            number(y)?,
            number(z)?,
            angle(a, css)?,
        )?),
        ("skew", [x]) => one(skew(angle(x, css)?, 0.0)),
        ("skew", [x, y]) if css => one(skew(angle(x, css)?, angle(y, css)?)),
        ("skewx", [x]) => one(skew(angle(x, css)?, 0.0)),
        ("skewy", [y]) => one(skew(0.0, angle(y, css)?)),
        ("matrix", [a, b, c, d, e, f]) => one(m::TransformOperation::Matrix(m::MatrixOperation {
            matrix: m::AffineMatrix {
                a: number(a)?,
                b: number(b)?,
                c: number(c)?,
                d: number(d)?,
                e: number(e)?,
                f: number(f)?,
            },
        })),
        ("matrix3d", values) if css && values.len() == 16 => {
            let values = values
                .iter()
                .map(|value| number(value))
                .collect::<Option<Vec<_>>>()?;
            one(m::TransformOperation::Matrix3d(m::Matrix3dOperation {
                matrix3d: values,
            }))
        }
        ("perspective", [distance]) if css => {
            let distance = if distance.eq_ignore_ascii_case("none") {
                None
            } else {
                let length = parse_length(distance)?;
                if length.unit == m::LengthUnit::Percent || length.value < 0.0 {
                    return None;
                }
                Some(length)
            };
            one(m::TransformOperation::Perspective(
                m::PerspectiveOperation {
                    perspective: m::PerspectiveDepth { distance },
                },
            ))
        }
        _ => None,
    }
}

/// Parse the CSS Transforms 2 `rotate` property:
/// `none | <angle> | [ x | y | z | <number>{3} ] && <angle>`. `none` stays unresolved
/// here for the cascade's none handling.
pub(crate) fn rotate_property(raw: &str) -> Option<V> {
    let parts = crate::value::css_components(raw.trim())?;
    let axis = |name: &str| match name.to_ascii_lowercase().as_str() {
        "x" => Some((1.0, 0.0, 0.0)),
        "y" => Some((0.0, 1.0, 0.0)),
        "z" => Some((0.0, 0.0, 1.0)),
        _ => None,
    };
    // The property takes an `<angle>`, which needs a unit even for zero.
    let degrees = |raw: &str| crate::value::angle_degrees_public(raw);
    let ((x, y, z), a) = match parts.as_slice() {
        [a] => ((0.0, 0.0, 1.0), degrees(a)?),
        [first, second] => {
            if let Some(axis) = axis(first) {
                (axis, degrees(second)?)
            } else {
                (axis(second)?, degrees(first)?)
            }
        }
        [a, b, c, d] => {
            if let Some(turn) = degrees(d)
                && let (Some(x), Some(y), Some(z)) = (number(a), number(b), number(c))
            {
                ((x, y, z), turn)
            } else {
                ((number(b)?, number(c)?, number(d)?), degrees(a)?)
            }
        }
        _ => return None,
    };
    Some(V::Transforms {
        operations: vec![rotate_axis(x, y, z, a)?],
    })
}

/// Parse the CSS Transforms 2 `translate` property: `none | <lp> [<lp> <length>?]?`.
pub(crate) fn translate_property(
    raw: &str,
    parse_length: impl Fn(&str) -> Option<m::Length>,
) -> Option<V> {
    let parts = crate::value::css_components(raw.trim())?;
    let operation = match parts.as_slice() {
        [x] => translate(parse_length(x)?, px(0.0), None),
        [x, y] => translate(parse_length(x)?, parse_length(y)?, None),
        [x, y, z] => translate(
            parse_length(x)?,
            parse_length(y)?,
            Some(depth(z, &parse_length)?),
        ),
        _ => return None,
    };
    Some(V::Transforms {
        operations: vec![operation],
    })
}

/// Parse the CSS Transforms 2 `scale` property: `none | [<number> | <percentage>]{1,3}`.
pub(crate) fn scale_property(raw: &str) -> Option<V> {
    let parts = crate::value::css_components(raw.trim())?;
    let values = parts
        .iter()
        .map(|part| {
            number_or_percent(part, true).or_else(|| {
                match crate::evaluation::calc_value(part, &std::collections::BTreeMap::new()) {
                    Some(crate::evaluation::CalcValue::Length(m::Length {
                        value,
                        unit: m::LengthUnit::Percent,
                    })) if value.is_finite() => Some(value / 100.0),
                    _ => None,
                }
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let operation = match values.as_slice() {
        [x] => scale(*x, *x, 1.0),
        [x, y] => scale(*x, *y, 1.0),
        [x, y, z] => scale(*x, *y, *z),
        _ => return None,
    };
    Some(V::Transforms {
        operations: vec![operation],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn css(raw: &str) -> Option<Vec<m::TransformOperation>> {
        match parse_list(raw, crate::value::numeric_length, true) {
            Some(V::Transforms { operations }) => Some(operations),
            _ => None,
        }
    }

    #[test]
    fn every_transform_function_has_an_operation() {
        let ops = css("skew(10deg, 20deg) skewX(1turn) skewY(-5deg)").expect("skews");
        assert_eq!(
            ops,
            vec![skew(0.0, -5.0), skew(360.0, 0.0), skew(10.0, 20.0)]
        );
        let ops = css("matrix(1, 2, 3, 4, 5, 6)").expect("matrix");
        assert!(matches!(&ops[0], m::TransformOperation::Matrix(m) if m.matrix.f == 6.0));
        let ops = css("rotateX(30deg) rotateY(0.5turn) rotate3d(0, 0, -2, 10deg)").expect("3d");
        assert_eq!(ops[0], rotate(-10.0));
        assert!(
            matches!(&ops[1], m::TransformOperation::Rotate3d(r) if r.rotate3d.y == 1.0 && r.rotate3d.degrees == 180.0)
        );
        assert!(matches!(&ops[2], m::TransformOperation::Rotate3d(r) if r.rotate3d.x == 1.0));
        let ops =
            css("perspective(100px) perspective(none) translateZ(10px) scaleZ(2)").expect("depth");
        assert_eq!(ops[0], scale(1.0, 1.0, 2.0));
        assert_eq!(ops[1], translate(px(0.0), px(0.0), Some(px(10.0))));
        assert!(
            matches!(&ops[2], m::TransformOperation::Perspective(p) if p.perspective.distance.is_none())
        );
        assert!(
            matches!(&ops[3], m::TransformOperation::Perspective(p) if p.perspective.distance == Some(px(100.0)))
        );
        let mut values = (1..=16)
            .map(|v| format!("{v}"))
            .collect::<Vec<_>>()
            .join(", ");
        assert!(css(&format!("matrix3d({values})")).is_some());
        values.push_str(", 17");
        assert!(css(&format!("matrix3d({values})")).is_none());
        assert_eq!(css("scale(50%, 200%)"), Some(vec![scale(0.5, 2.0, 1.0)]));
    }

    #[test]
    fn invalid_css_transform_lists_are_rejected_whole() {
        for text in [
            "rotate(45)",
            "translate(1px 2px)",
            "skew(1deg 2deg)",
            "translateZ(5%)",
            "perspective(-1px)",
            "perspective(10%)",
            "rotate(1deg) bogus(2)",
            "scale(1) )",
        ] {
            assert!(css(text).is_none(), "{text}");
        }
        assert_eq!(css("rotate(0)"), Some(vec![rotate(0.0)]));
    }

    #[test]
    fn svg_attribute_grammar_keeps_unitless_values_and_the_rotation_center() {
        let Some(V::Transforms { operations }) = crate::value::svg_transform_attribute_value(
            "rotate(90 10 20) skewX(30) matrix(1 0 0 1 2 3)",
        ) else {
            panic!("svg transform");
        };
        assert_eq!(operations.len(), 5);
        assert_eq!(operations[3], rotate(90.0));
        assert_eq!(operations[1], skew(30.0, 0.0));
    }

    #[test]
    fn individual_properties_take_depth_and_axes() {
        assert_eq!(
            rotate_property("x 90deg"),
            Some(V::Transforms {
                operations: vec![rotate_axis(1.0, 0.0, 0.0, 90.0).expect("axis")]
            })
        );
        assert_eq!(
            rotate_property("0 0 1 45deg"),
            Some(V::Transforms {
                operations: vec![rotate(45.0)]
            })
        );
        assert_eq!(
            rotate_property("45deg 0 0 -1"),
            Some(V::Transforms {
                operations: vec![rotate(-45.0)]
            })
        );
        assert_eq!(
            scale_property("2 3 4"),
            Some(V::Transforms {
                operations: vec![scale(2.0, 3.0, 4.0)]
            })
        );
        assert_eq!(
            translate_property("1px 2px 3px", crate::value::numeric_length),
            Some(V::Transforms {
                operations: vec![translate(px(1.0), px(2.0), Some(px(3.0)))]
            })
        );
        assert!(translate_property("1px 2px 3%", crate::value::numeric_length).is_none());
    }
}
