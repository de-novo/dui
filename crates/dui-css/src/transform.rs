//! CSS Transforms 1 and 2 transform functions, and the SVG 2 `transform` attribute.
//!
//! Every `<transform-function>` maps to one model operation. The model keeps the
//! operations in paint-time order: the first operation is the first one applied to a
//! point, which is the last one written (CSS Transforms 1 §6).

use crate::svg_number::SvgNumbers;
use dui_core::source_model::{self as m, StyleValue as V};

mod translation;

fn px(value: f64) -> m::Length {
    m::Length {
        value,
        unit: m::LengthUnit::Px,
    }
}

/// Split function arguments at top-level commas, or at whitespace when no comma is
/// written. The flag tells which one, because CSS needs the commas.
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
fn number_or_percent(raw: &str) -> Option<f64> {
    if let Some(percent) = raw.trim().strip_suffix('%') {
        return number(percent).map(|value| value / 100.0);
    }
    number(raw).or_else(|| {
        match crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new()) {
            Some(crate::evaluation::CalcValue::Length(m::Length {
                value,
                unit: m::LengthUnit::Percent,
            })) if value.is_finite() => Some(value / 100.0),
            Some(_) | None => None,
        }
    })
}

/// `<angle> | <zero>`.
fn angle(raw: &str) -> Option<f64> {
    if let Some(degrees) = crate::value::angle_degrees_public(raw) {
        return Some(degrees);
    }
    number(raw).filter(|value| *value == 0.0)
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
pub(crate) fn rotate_axis(x: f64, y: f64, z: f64, degrees: f64) -> m::TransformOperation {
    if x == 0.0 && y == 0.0 {
        // CSS Transforms 2 §12: a vector without a direction rotates nothing. The operation
        // stays in the list, because any transform forms a stacking context.
        let turn = if z == 0.0 { 0.0 } else { z.signum() * degrees };
        return rotate(turn);
    }
    m::TransformOperation::Rotate3d(m::Rotate3dOperation {
        rotate3d: m::RotateAxisDegrees { x, y, z, degrees },
    })
}

fn skew(x: f64, y: f64) -> m::TransformOperation {
    m::TransformOperation::Skew(m::SkewOperation {
        skew: m::SkewDegrees { x, y },
    })
}

/// Parse a CSS transform function list. Any function outside the grammar rejects the whole
/// list.
pub(crate) fn parse_list(raw: &str, parse_length: impl Fn(&str) -> Option<m::Length>) -> Option<V> {
    let raw = raw.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("none") {
        return None;
    }
    let mut written = Vec::new();
    let mut rest = raw;
    while !rest.trim_start().is_empty() {
        rest = rest.trim_start();
        let open = rest.find('(')?;
        let name = &rest[..open];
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
        let inner = &rest[open + 1..close];
        match function(name, inner, &parse_length) {
            Some(operation) => written.push(operation),
            None => written.extend(translation_of_sums(name, inner, &parse_length)?),
        }
        rest = &rest[close + 1..];
    }
    written.reverse();
    (!written.is_empty()).then_some(V::Transforms {
        operations: written,
    })
}

/// Parse an SVG `transform` attribute (CSS Transforms 1 §8.1). It is not a CSS value: names
/// are case-sensitive, numbers take no unit, percentage or math function, and
/// `rotate()` may name its center. `None` means the attribute is invalid and has no effect.
pub(crate) fn parse_svg_attribute(raw: &str) -> Option<V> {
    let mut reader = SvgNumbers::new(raw);
    let mut written = Vec::new();
    reader.skip_whitespace();
    loop {
        let name = reader.letters();
        reader.skip_whitespace();
        if !reader.eat(b'(') {
            return None;
        }
        reader.skip_whitespace();
        let mut values = Vec::new();
        loop {
            values.push(reader.number()?);
            let comma = reader.separator();
            if reader.peek() == Some(b')') && !comma {
                break;
            }
        }
        reader.eat(b')');
        written.extend(svg_function(name, &values)?);
        let comma = reader.separator();
        if reader.done() {
            if comma {
                return None;
            }
            break;
        }
    }
    written.reverse();
    Some(V::Transforms {
        operations: written,
    })
}

/// One function of the SVG attribute as model operations in written order.
fn svg_function(name: &[u8], values: &[f64]) -> Option<Vec<m::TransformOperation>> {
    Some(match (name, values) {
        (b"translate", [x]) => vec![translate(px(*x), px(0.0), None)],
        (b"translate", [x, y]) => vec![translate(px(*x), px(*y), None)],
        (b"scale", [x]) => vec![scale(*x, *x, 1.0)],
        (b"scale", [x, y]) => vec![scale(*x, *y, 1.0)],
        (b"rotate", [a]) => vec![rotate(*a)],
        (b"rotate", [a, cx, cy]) => vec![
            translate(px(*cx), px(*cy), None),
            rotate(*a),
            translate(px(-cx), px(-cy), None),
        ],
        (b"skewX", [x]) => vec![skew(*x, 0.0)],
        (b"skewY", [y]) => vec![skew(0.0, *y)],
        (b"matrix", [a, b, c, d, e, f]) => {
            vec![m::TransformOperation::Matrix(m::MatrixOperation {
                matrix: m::AffineMatrix {
                    a: *a,
                    b: *b,
                    c: *c,
                    d: *d,
                    e: *e,
                    f: *f,
                },
            })]
        }
        _ => return None,
    })
}

/// A translation whose offsets add two units, as translations in a row.
fn translation_of_sums(
    name: &str,
    inner: &str,
    parse_length: &impl Fn(&str) -> Option<m::Length>,
) -> Option<Vec<m::TransformOperation>> {
    let (args, comma) = arguments(inner)?;
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    (args.len() < 2 || comma)
        .then(|| translation::function(name, &args, parse_length))
        .flatten()
}

/// One transform function as a model operation.
fn function(
    name: &str,
    inner: &str,
    parse_length: &impl Fn(&str) -> Option<m::Length>,
) -> Option<m::TransformOperation> {
    let (args, comma) = arguments(inner)?;
    // CSS separates arguments of more than one value with commas.
    if args.len() > 1 && !comma {
        return None;
    }
    let name = name.to_ascii_lowercase();
    let length = |raw: &str| parse_length(raw);
    match (name.as_str(), args.as_slice()) {
        ("translate", [x]) => Some(translate(length(x)?, px(0.0), None)),
        ("translate", [x, y]) => Some(translate(length(x)?, length(y)?, None)),
        ("translatex", [x]) => Some(translate(length(x)?, px(0.0), None)),
        ("translatey", [y]) => Some(translate(px(0.0), length(y)?, None)),
        ("translatez", [z]) => Some(translate(px(0.0), px(0.0), Some(depth(z, parse_length)?))),
        ("translate3d", [x, y, z]) => Some(translate(
            length(x)?,
            length(y)?,
            Some(depth(z, parse_length)?),
        )),
        ("scale", [x]) => {
            let x = number_or_percent(x)?;
            Some(scale(x, x, 1.0))
        }
        ("scale", [x, y]) => Some(scale(number_or_percent(x)?, number_or_percent(y)?, 1.0)),
        ("scalex", [x]) => Some(scale(number_or_percent(x)?, 1.0, 1.0)),
        ("scaley", [y]) => Some(scale(1.0, number_or_percent(y)?, 1.0)),
        ("scalez", [z]) => Some(scale(1.0, 1.0, number_or_percent(z)?)),
        ("scale3d", [x, y, z]) => Some(scale(
            number_or_percent(x)?,
            number_or_percent(y)?,
            number_or_percent(z)?,
        )),
        ("rotate" | "rotatez", [a]) => Some(rotate(angle(a)?)),
        ("rotatex", [a]) => Some(rotate_axis(1.0, 0.0, 0.0, angle(a)?)),
        ("rotatey", [a]) => Some(rotate_axis(0.0, 1.0, 0.0, angle(a)?)),
        ("rotate3d", [x, y, z, a]) => {
            Some(rotate_axis(number(x)?, number(y)?, number(z)?, angle(a)?))
        }
        ("skew", [x]) => Some(skew(angle(x)?, 0.0)),
        ("skew", [x, y]) => Some(skew(angle(x)?, angle(y)?)),
        ("skewx", [x]) => Some(skew(angle(x)?, 0.0)),
        ("skewy", [y]) => Some(skew(0.0, angle(y)?)),
        ("matrix", [a, b, c, d, e, f]) => Some(m::TransformOperation::Matrix(m::MatrixOperation {
            matrix: m::AffineMatrix {
                a: number(a)?,
                b: number(b)?,
                c: number(c)?,
                d: number(d)?,
                e: number(e)?,
                f: number(f)?,
            },
        })),
        ("matrix3d", values) if values.len() == 16 => {
            let values = values
                .iter()
                .map(|value| number(value))
                .collect::<Option<Vec<_>>>()?;
            Some(m::TransformOperation::Matrix3d(m::Matrix3dOperation {
                matrix3d: values,
            }))
        }
        ("perspective", [distance]) => {
            let distance = if distance.eq_ignore_ascii_case("none") {
                None
            } else {
                let length = parse_length(distance)?;
                if length.unit == m::LengthUnit::Percent || length.value < 0.0 {
                    return None;
                }
                Some(length)
            };
            Some(m::TransformOperation::Perspective(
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
        operations: vec![rotate_axis(x, y, z, a)],
    })
}

/// Parse the CSS Transforms 2 `translate` property: `none | <lp> [<lp> <length>?]?`.
pub(crate) fn translate_property(
    raw: &str,
    parse_length: impl Fn(&str) -> Option<m::Length>,
) -> Option<V> {
    let parts = crate::value::css_components(raw.trim())?;
    let (x, y, z) = match parts.as_slice() {
        [x] => (x, None, None),
        [x, y] => (x, Some(y), None),
        [x, y, z] => (x, Some(y), Some(z)),
        _ => return None,
    };
    let y = y.map_or("0px", AsRef::as_ref);
    let operations = translation::offsets(x, y, z.map(AsRef::as_ref), &parse_length)?;
    Some(V::Transforms { operations })
}

/// Parse the CSS Transforms 2 `scale` property: `none | [<number> | <percentage>]{1,3}`.
pub(crate) fn scale_property(raw: &str) -> Option<V> {
    let parts = crate::value::css_components(raw.trim())?;
    let values = parts
        .iter()
        .map(|part| number_or_percent(part))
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
        match parse_list(raw, crate::value::numeric_length) {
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

    fn svg(raw: &str) -> Option<Vec<m::TransformOperation>> {
        match parse_svg_attribute(raw) {
            Some(V::Transforms { operations }) => Some(operations),
            _ => None,
        }
    }

    // Chromium 161: `transform.baseVal` has these items for each text.
    #[test]
    fn svg_attribute_separators_follow_the_svg_number_grammar() {
        let moved = |x: f64, y: f64| translate(px(x), px(y), None);
        let turned = Some(vec![moved(-10.0, -20.0), rotate(45.0), moved(10.0, 20.0)]);
        assert_eq!(svg("rotate(45 10,20)"), turned);
        assert_eq!(svg("rotate(45, 10 20)"), turned);
        assert_eq!(svg("translate(10-5)"), Some(vec![moved(10.0, -5.0)]));
        assert_eq!(svg("translate(1.5.5)"), Some(vec![moved(1.5, 0.5)]));
        assert_eq!(svg("translate(1e+1-2)"), Some(vec![moved(10.0, -2.0)]));
        assert_eq!(svg("\ntranslate ( 10 , 5 ) "), Some(vec![moved(10.0, 5.0)]));
        assert!(
            matches!(svg("matrix(1 0 0 1 10,20)").as_deref(), Some([m::TransformOperation::Matrix(v)]) if v.matrix.e == 10.0 && v.matrix.f == 20.0)
        );
        for list in [
            "translate(10,5)scale(2)",
            "translate(10,5),scale(2)",
            "translate(10,5) , scale(2)",
        ] {
            assert_eq!(
                svg(list),
                Some(vec![scale(2.0, 2.0, 1.0), moved(10.0, 5.0)]),
                "{list}"
            );
        }
    }

    // Chromium 161: `transform.baseVal` is empty for each text.
    #[test]
    fn css_syntax_and_bad_separators_make_the_svg_attribute_invalid() {
        for text in [
            "",
            "none",
            "inherit",
            "scale(50%)",
            "rotate(45deg)",
            "rotate(calc(45))",
            "translate(10px, 5px)",
            "scaleX(2)",
            "translateX(10)",
            "translate3d(10px,0,0)",
            "rotateX(60deg)",
            "rotateZ(45)",
            "skew(10)",
            "SCALE(2)",
            "skewx(30)",
            "translate(10,,5)",
            "translate(,10 5)",
            "translate(10,5,)",
            ",translate(10,5)",
            "translate(10,5),",
            "translate(10,5),,scale(2)",
            "translate(1.)",
            "translate(1--2)",
            "translate()",
            "translate(1 2 3)",
            "rotate(45 10)",
            "rotate(45",
            "translate(10) bogus(2)",
        ] {
            assert!(svg(text).is_none(), "{text}");
        }
    }

    // Chromium 161 draws `translateX(50px) rotate3d(0, 0, 0, 45deg)` at x=50.
    #[test]
    fn a_rotation_without_an_axis_is_the_identity() {
        assert_eq!(
            css("translateX(50px) rotate3d(0, 0, 0, 45deg)"),
            Some(vec![rotate(0.0), translate(px(50.0), px(0.0), None)])
        );
        assert_eq!(
            rotate_property("0 0 0 45deg"),
            Some(V::Transforms {
                operations: vec![rotate(0.0)]
            })
        );
    }

    #[test]
    fn individual_properties_take_depth_and_axes() {
        assert_eq!(
            rotate_property("x 90deg"),
            Some(V::Transforms {
                operations: vec![rotate_axis(1.0, 0.0, 0.0, 90.0)]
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
