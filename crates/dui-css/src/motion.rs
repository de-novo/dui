//! CSS Motion Path 1 values as model values: `offset-path`, `offset-rotate`,
//! `offset-anchor` and `offset-position`. `offset-distance` is a simple style.

use crate::svg_number::SvgNumbers;
use dui_core::source_model as m;
use m::{StyleProperty as P, StyleValue as V};

/// The CSS longhands this module turns into model styles.
pub const CSS_PROPERTIES: &[&str] = &[
    "offset-path",
    "offset-rotate",
    "offset-anchor",
    "offset-position",
];

/// Records an inline declaration of one motion path property, which has no model property of
/// its own yet. A later declaration replaces an earlier one unless only the earlier one is
/// important (CSS Cascade 5 §6.1).
pub fn record_inline(
    unmodeled: &mut Vec<m::UnmodeledStyle>,
    unresolved: &mut Vec<m::UnresolvedStyle>,
    css_property: &str,
    text: &str,
    location: &m::Location,
) {
    let important = |text: &str| {
        crate::syntax::split_declaration_importance(text.trim().trim_end_matches(';')).1
            == Some(true)
    };
    let inline = |syntax| syntax == m::StyleSyntax::Inline;
    if unmodeled.iter().any(|entry| {
        inline(entry.syntax)
            && entry.css_property == css_property
            && important(&entry.text)
            && !important(text)
    }) {
        return;
    }
    let reason = format!("unmodeled property {css_property}");
    unmodeled.retain(|entry| !inline(entry.syntax) || entry.css_property != css_property);
    unresolved.retain(|item| {
        !inline(item.syntax)
            || item.css_property.as_deref() != Some(css_property)
            || item.reason != reason
    });
    let effect = crate::property_effects::classify(css_property);
    unmodeled.push(m::UnmodeledStyle {
        substituted_value: None,
        css_property: css_property.to_owned(),
        syntax: m::StyleSyntax::Inline,
        text: text.to_owned(),
        affects_paint: effect.affects_paint,
        affects_layout: effect.affects_layout,
        location: location.clone(),
    });
    if effect.degrades() {
        unresolved.push(m::UnresolvedStyle {
            css_property: Some(css_property.to_owned()),
            syntax: m::StyleSyntax::Inline,
            text: text.to_owned(),
            reason,
            location: location.clone(),
        });
    }
}

const URL_REASON: &str = "offset-path url() references an SVG element, which is not modeled";
const SHAPE_REASON: &str = "offset-path shape() is not modeled";

/// The model styles of one motion path declaration. `None` when the value is outside the
/// model or inherits, so that nothing is guessed.
pub fn split(css_property: &str, raw: &str) -> Option<Vec<(P, V)>> {
    if !CSS_PROPERTIES.contains(&css_property) {
        return None;
    }
    let raw = raw.trim();
    let raw = match crate::cascade::css_wide_keyword(raw) {
        // None of these properties inherits, so `unset` is `initial`.
        Some("initial" | "unset") => crate::property_values::facts(css_property)?
            .initial
            .as_str(),
        Some(_) => return None,
        None => raw,
    };
    let parts = match css_property {
        "offset-path" => vec![(P::OffsetPath, offset_path(raw)?)],
        "offset-rotate" => {
            let (mode, angle) = offset_rotate(raw)?;
            vec![
                (P::OffsetRotateMode, keyword(mode)),
                (P::OffsetRotateAngle, V::Number { value: angle }),
            ]
        }
        "offset-anchor" => {
            let (x, y) = point_or_keywords(raw, &["auto"])?;
            vec![(P::OffsetAnchorX, x), (P::OffsetAnchorY, y)]
        }
        "offset-position" => {
            let (x, y) = point_or_keywords(raw, &["normal", "auto"])?;
            vec![(P::OffsetPositionX, x), (P::OffsetPositionY, y)]
        }
        _ => return None,
    };
    parts
        .iter()
        .all(|(property, value)| m::accepts_style_value(*property, value))
        .then_some(parts)
}

fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.to_owned(),
    }
}

/// `none | path(<string>)`: the SVG 2 `d` property (SVG 2 §9.2), a path in user units.
pub fn path_property(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Some(keyword("none"));
    }
    let open = raw.find('(')?;
    if !raw[..open].trim().eq_ignore_ascii_case("path") {
        return None;
    }
    let inner = raw.strip_suffix(')')?.get(open + 1..)?;
    Some(V::ClipShape {
        clips: vec![m::ClipShapeClip {
            shape: path_function(inner)?,
            reference_box: None,
        }],
    })
}

/// `none | <offset-path> || <coord-box>` (CSS Motion Path 1 §2.1).
pub fn offset_path(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Some(keyword("none"));
    }
    let mut shape = None;
    let mut reference_box = None;
    for token in crate::value::css_components(raw)? {
        if let Some(open) = token.find('(') {
            let inner = token.strip_suffix(')')?.get(open + 1..)?;
            let name = token[..open].to_ascii_lowercase();
            let parsed = match name.as_str() {
                "url" => return Some(unresolved(raw, URL_REASON)),
                "shape" => return Some(unresolved(raw, SHAPE_REASON)),
                "ray" => ray(&inner.to_ascii_lowercase())?,
                "path" => path_function(inner)?,
                other => crate::clip::basic_shape(other, &inner.to_ascii_lowercase())?,
            };
            if shape.replace(parsed).is_some() {
                return None;
            }
        } else {
            let coord_box = coord_box(&token.to_ascii_lowercase())?;
            if reference_box.replace(coord_box).is_some() {
                return None;
            }
        }
    }
    let shape = match (shape, reference_box) {
        (Some(shape), _) => shape,
        // CSS Motion Path 1 §2.1: a box alone is `inset(0 round X)` with the border radius
        // of the element that establishes the containing block.
        (None, Some(shaped_box)) => m::ClipShape::Box(m::ClipShapeBox { shaped_box }),
        (None, None) => return None,
    };
    Some(V::ClipShape {
        clips: vec![m::ClipShapeClip {
            shape,
            reference_box,
        }],
    })
}

fn unresolved(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

/// `<coord-box> = <paint-box> | view-box` (CSS Box 4 §3).
fn coord_box(word: &str) -> Option<m::ClipShapeReferenceBox> {
    Some(match word {
        "content-box" => m::ClipShapeReferenceBox::ContentBox,
        "padding-box" => m::ClipShapeReferenceBox::PaddingBox,
        "border-box" => m::ClipShapeReferenceBox::BorderBox,
        "fill-box" => m::ClipShapeReferenceBox::FillBox,
        "stroke-box" => m::ClipShapeReferenceBox::StrokeBox,
        "view-box" => m::ClipShapeReferenceBox::ViewBox,
        _ => return None,
    })
}

/// `ray( <angle> && <ray-size>? && contain? && [at <position>]? )`.
fn ray(inner: &str) -> Option<m::ClipShape> {
    let words = crate::value::css_components(inner)?;
    let mut angle = None;
    let mut size = None;
    let mut contain = false;
    let mut center = None;
    let mut index = 0;
    while let Some(word) = words.get(index) {
        index += 1;
        let ray_size = match *word {
            "closest-side" => Some(m::ClipShapeRaySize::ClosestSide),
            "closest-corner" => Some(m::ClipShapeRaySize::ClosestCorner),
            "farthest-side" => Some(m::ClipShapeRaySize::FarthestSide),
            "farthest-corner" => Some(m::ClipShapeRaySize::FarthestCorner),
            "sides" => Some(m::ClipShapeRaySize::Sides),
            _ => None,
        };
        if let Some(ray_size) = ray_size {
            if size.replace(ray_size).is_some() {
                return None;
            }
        } else if *word == "contain" {
            if contain {
                return None;
            }
            contain = true;
        } else if *word == "at" {
            if center.is_some() {
                return None;
            }
            // The position runs up to the next ray argument.
            let rest: Vec<&str> = words[index..]
                .iter()
                .take_while(|word| !is_ray_word(word))
                .copied()
                .collect();
            index += rest.len();
            center = Some(crate::clip::position_center(&rest.join(" "))?);
        } else {
            let degrees = crate::value::angle_degrees_public(word)?;
            if angle.replace(degrees).is_some() {
                return None;
            }
        }
    }
    Some(m::ClipShape::Ray(m::ClipShapeRay {
        ray: m::ClipShapeRayShape {
            angle: angle.filter(|angle| angle.is_finite())?,
            size,
            contain,
            center,
        },
    }))
}

fn is_ray_word(word: &str) -> bool {
    matches!(
        word,
        "closest-side" | "closest-corner" | "farthest-side" | "farthest-corner" | "sides"
    ) || word == "contain"
        || crate::value::angle_degrees_public(word).is_some()
}

/// `path( <string> )`. Chromium 161 rejects the fill rule of CSS Shapes 1 here.
pub(crate) fn path_function(inner: &str) -> Option<m::ClipShape> {
    path_shape(inner, None)
}

/// The shape of a quoted path.
pub(crate) fn path_shape(
    inner: &str,
    fill_rule: Option<m::ClipShapeFillRule>,
) -> Option<m::ClipShape> {
    let inner = inner.trim();
    let quote = inner.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let data = inner.strip_prefix(quote)?.strip_suffix(quote)?;
    Some(m::ClipShape::Path(m::ClipShapePath {
        path: m::ClipShapePathShape {
            segments: path_data(&crate::syntax::unescape_css(data))?,
            fill_rule,
        },
    }))
}

/// SVG 2 path data (SVG 2 §9.3.9) as absolute segments. Invalid and empty data is `None`:
/// CSS Shapes 1 §3.1 makes the whole function invalid then.
pub fn path_data(data: &str) -> Option<Vec<m::PathSegment>> {
    let mut reader = SvgNumbers::new(data);
    let mut segments = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    let (mut start_x, mut start_y) = (0.0, 0.0);
    // The control point a smooth curve reflects, with whether it was cubic.
    let mut last_control: Option<(f64, f64, bool)> = None;
    let mut command = None;
    loop {
        // The separator after a number is already read; none may follow a close command.
        reader.skip_whitespace();
        if reader.done() {
            break;
        }
        let letter = match reader.peek() {
            Some(byte) if byte.is_ascii_alphabetic() => {
                reader.eat(byte);
                byte
            }
            // A number repeats the previous command; after a move it is a line.
            Some(_) => match command {
                Some(b'M') => b'L',
                Some(b'm') => b'l',
                Some(b'Z' | b'z') | None => return None,
                Some(previous) => previous,
            },
            None => break,
        };
        if command.is_none() && !matches!(letter, b'M' | b'm') {
            return None;
        }
        let relative = letter.is_ascii_lowercase();
        let (base_x, base_y) = if relative { (x, y) } else { (0.0, 0.0) };
        let mut control = None;
        match letter.to_ascii_uppercase() {
            b'M' => {
                let (nx, ny) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                segments.push(m::PathSegment::Move { x: nx, y: ny });
                (x, y, start_x, start_y) = (nx, ny, nx, ny);
            }
            b'L' => {
                (x, y) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                segments.push(m::PathSegment::Line { x, y });
            }
            b'H' => {
                x = base_x + path_number(&mut reader)?;
                segments.push(m::PathSegment::Line { x, y });
            }
            b'V' => {
                y = base_y + path_number(&mut reader)?;
                segments.push(m::PathSegment::Line { x, y });
            }
            b'C' | b'S' => {
                let (x1, y1) = if letter.eq_ignore_ascii_case(&b'C') {
                    (
                        base_x + path_number(&mut reader)?,
                        base_y + path_number(&mut reader)?,
                    )
                } else {
                    match last_control {
                        Some((cx, cy, true)) => (2.0 * x - cx, 2.0 * y - cy),
                        Some((_, _, false)) | None => (x, y),
                    }
                };
                let (x2, y2) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                (x, y) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                segments.push(m::PathSegment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                });
                control = Some((x2, y2, true));
            }
            b'Q' | b'T' => {
                let (x1, y1) = if letter.eq_ignore_ascii_case(&b'Q') {
                    (
                        base_x + path_number(&mut reader)?,
                        base_y + path_number(&mut reader)?,
                    )
                } else {
                    match last_control {
                        Some((cx, cy, false)) => (2.0 * x - cx, 2.0 * y - cy),
                        Some((_, _, true)) | None => (x, y),
                    }
                };
                (x, y) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                segments.push(m::PathSegment::Quadratic { x1, y1, x, y });
                control = Some((x1, y1, false));
            }
            b'A' => {
                let rx = path_number(&mut reader)?.abs();
                let ry = path_number(&mut reader)?.abs();
                let rotation = path_number(&mut reader)?;
                let large_arc = path_flag(&mut reader)?;
                let sweep = path_flag(&mut reader)?;
                let (nx, ny) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                // SVG 2 §9.5.1: an arc to its own start point is omitted, and one with a
                // zero radius is a straight line.
                if (nx, ny) != (x, y) {
                    segments.push(if rx == 0.0 || ry == 0.0 {
                        m::PathSegment::Line { x: nx, y: ny }
                    } else {
                        m::PathSegment::Arc {
                            rx,
                            ry,
                            rotation,
                            large_arc,
                            sweep,
                            x: nx,
                            y: ny,
                        }
                    });
                }
                (x, y) = (nx, ny);
            }
            b'Z' => {
                segments.push(m::PathSegment::Close);
                (x, y) = (start_x, start_y);
            }
            _ => return None,
        }
        last_control = control;
        command = Some(letter);
    }
    if segments.is_empty() {
        return None;
    }
    segments
        .iter()
        .all(|segment| {
            m::path_segment_numbers(segment)
                .iter()
                .all(|(_, value)| value.is_finite())
        })
        .then_some(segments)
}

/// One path number and the separator after it: whitespace with at most one comma.
fn path_number(reader: &mut SvgNumbers<'_>) -> Option<f64> {
    reader.skip_whitespace();
    let number = reader.number()?;
    reader.separator();
    Some(number)
}

/// One arc flag, which needs no separator after it.
fn path_flag(reader: &mut SvgNumbers<'_>) -> Option<bool> {
    reader.skip_whitespace();
    let flag = if reader.eat(b'0') {
        false
    } else if reader.eat(b'1') {
        true
    } else {
        return None;
    };
    reader.separator();
    Some(flag)
}

/// `[ auto | reverse ] || <angle>` as the model mode and angle.
fn offset_rotate(raw: &str) -> Option<(&'static str, f64)> {
    let mut mode = None;
    let mut angle = None;
    for word in crate::value::css_components(raw)? {
        let lower = word.to_ascii_lowercase();
        match lower.as_str() {
            "auto" | "reverse" => {
                let found = if lower == "auto" { "auto" } else { "reverse" };
                if mode.replace(found).is_some() {
                    return None;
                }
            }
            _ => {
                let degrees = crate::value::angle_degrees_public(&lower)?;
                if angle.replace(degrees).is_some() {
                    return None;
                }
            }
        }
    }
    if mode.is_none() && angle.is_none() {
        return None;
    }
    let angle = angle.unwrap_or(0.0);
    angle
        .is_finite()
        .then_some((mode.unwrap_or("fixed"), angle))
}

/// A keyword for both axes, or a `<position>` as one length per axis.
fn point_or_keywords(raw: &str, keywords: &[&str]) -> Option<(V, V)> {
    let lower = raw.trim().to_ascii_lowercase();
    if keywords.contains(&lower.as_str()) {
        return Some((keyword(&lower), keyword(&lower)));
    }
    let position = crate::fill::parse_position(&lower)?;
    Some((axis_length(&position.x), axis_length(&position.y)))
}

/// The point `alignment × size + offset` of one position axis as a length.
fn axis_length(axis: &m::FillAxisPosition) -> V {
    let percent = m::LengthExpressionNode::Dimension {
        value: axis.alignment * 100.0,
        unit: m::LengthUnit::Percent,
    };
    match &axis.offset {
        None => V::Length {
            value: axis.alignment * 100.0,
            unit: m::LengthUnit::Percent,
        },
        Some(offset) if axis.alignment == 0.0 => V::Length {
            value: offset.value,
            unit: offset.unit,
        },
        Some(offset) => V::LengthExpression {
            expression: m::LengthExpressionNode::Sum {
                terms: vec![
                    percent,
                    m::LengthExpressionNode::Dimension {
                        value: offset.value,
                        unit: offset.unit,
                    },
                ],
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(value: V) -> (m::ClipShape, Option<m::ClipShapeReferenceBox>) {
        let V::ClipShape { mut clips } = value else {
            panic!("expected a shape: {value:?}");
        };
        let clip = clips.remove(0);
        (clip.shape, clip.reference_box)
    }

    #[test]
    fn path_data_becomes_absolute_segments() {
        let segments = path_data("m 10 20 h 30 v 40 l -5 5 z M0,0 L1e1-2").expect("path");
        assert_eq!(
            segments,
            vec![
                m::PathSegment::Move { x: 10.0, y: 20.0 },
                m::PathSegment::Line { x: 40.0, y: 20.0 },
                m::PathSegment::Line { x: 40.0, y: 60.0 },
                m::PathSegment::Line { x: 35.0, y: 65.0 },
                m::PathSegment::Close,
                m::PathSegment::Move { x: 0.0, y: 0.0 },
                m::PathSegment::Line { x: 10.0, y: -2.0 },
            ]
        );
    }

    #[test]
    fn smooth_curves_reflect_their_control_point() {
        let segments = path_data("M0 0 C 0 10 10 10 10 0 S 20 -10 20 0 T 30 0").expect("path");
        assert_eq!(
            segments[2],
            m::PathSegment::Cubic {
                x1: 10.0,
                y1: -10.0,
                x2: 20.0,
                y2: -10.0,
                x: 20.0,
                y: 0.0
            }
        );
        // T after a cubic has no quadratic control to reflect: the control is the point.
        assert_eq!(
            segments[3],
            m::PathSegment::Quadratic {
                x1: 20.0,
                y1: 0.0,
                x: 30.0,
                y: 0.0
            }
        );
    }

    #[test]
    fn arc_flags_need_no_separator() {
        let segments = path_data("M0 0a10 10 0 1110 0").expect("path");
        assert_eq!(
            segments[1],
            m::PathSegment::Arc {
                rx: 10.0,
                ry: 10.0,
                rotation: 0.0,
                large_arc: true,
                sweep: true,
                x: 10.0,
                y: 0.0
            }
        );
        assert_eq!(
            path_data("M0 0 A 0 5 0 0 1 10 0").expect("path")[1],
            m::PathSegment::Line { x: 10.0, y: 0.0 }
        );
    }

    #[test]
    fn invalid_path_data_is_rejected() {
        for data in [
            "L 10 10",
            "M 0 0 L 10",
            "M 0 0 X 1 1",
            "M 0 0 A 1 1 0 2 0 1 1",
        ] {
            assert!(path_data(data).is_none(), "{data}");
        }
    }

    #[test]
    fn offset_path_forms() {
        let (path, reference) =
            shape(offset_path("path('M 0 0 L 100 0') padding-box").expect("path"));
        assert_eq!(reference, Some(m::ClipShapeReferenceBox::PaddingBox));
        let m::ClipShape::Path(path) = path else {
            panic!("path");
        };
        assert_eq!(path.path.fill_rule, None);
        assert_eq!(path.path.segments.len(), 2);

        let (ray_shape, _) =
            shape(offset_path("ray(45deg farthest-corner contain at 10px 20%)").expect("ray"));
        let m::ClipShape::Ray(ray) = ray_shape else {
            panic!("ray");
        };
        assert_eq!(ray.ray.angle, 45.0);
        assert_eq!(ray.ray.size, Some(m::ClipShapeRaySize::FarthestCorner));
        assert!(ray.ray.contain);
        let center = ray.ray.center.expect("center");
        assert_eq!(center.y.alignment, 0.2);

        let (circle, _) = shape(offset_path("circle(50px)").expect("circle"));
        assert!(matches!(circle, m::ClipShape::Circle(_)));
        let (bare, reference) = shape(offset_path("content-box").expect("box"));
        assert!(matches!(bare, m::ClipShape::Box(_)));
        assert_eq!(reference, Some(m::ClipShapeReferenceBox::ContentBox));
        assert_eq!(offset_path("none"), Some(keyword("none")));
        assert!(matches!(
            offset_path("url(#track)"),
            Some(V::Unresolved { .. })
        ));
        for invalid in [
            "margin-box",
            "ray(closest-side)",
            "ray(1deg 2deg)",
            "circle(1px) path('M0 0')",
            "path(evenodd, 'M 0 0 L 200 0')",
            "path('')",
            "ray(0)",
        ] {
            assert!(offset_path(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn offset_rotate_modes() {
        assert_eq!(offset_rotate("auto"), Some(("auto", 0.0)));
        assert_eq!(offset_rotate("reverse 45deg"), Some(("reverse", 45.0)));
        assert_eq!(offset_rotate("0.25turn"), Some(("fixed", 90.0)));
        assert_eq!(offset_rotate("-90deg auto"), Some(("auto", -90.0)));
        assert!(offset_rotate("auto reverse").is_none());
    }

    #[test]
    fn positions_split_into_axis_lengths() {
        let parts = split("offset-anchor", "right 10px top 5px").expect("anchor");
        assert_eq!(parts[0].0, P::OffsetAnchorX);
        assert!(matches!(parts[0].1, V::LengthExpression { .. }));
        assert_eq!(
            parts[1].1,
            V::Length {
                value: 5.0,
                unit: m::LengthUnit::Px
            }
        );
        let parts = split("offset-anchor", "left bottom").expect("keywords");
        assert_eq!(
            parts[1].1,
            V::Length {
                value: 100.0,
                unit: m::LengthUnit::Percent
            }
        );
        let parts = split("offset-position", "normal").expect("normal");
        assert_eq!(parts[0].1, keyword("normal"));
        let parts = split("offset-position", "initial").expect("initial");
        assert_eq!(parts[1].1, keyword("normal"));
        assert!(split("offset-anchor", "normal").is_none());
        assert!(split("offset-anchor", "inherit").is_none());
    }
}
