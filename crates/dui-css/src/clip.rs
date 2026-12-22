//! CSS Masking 1 clip-path basic shapes and the CSS 2 §11.1.2 legacy clip property,
//! parsed into the platform-neutral clip-shape value.
//!
//! The parser is deliberately bounded: `url()` references, and `shape()` commands other
//! than the absolute ones [`crate::box_path`] reads, are valid CSS the model does not
//! represent, so they stay unresolved with a precise reason instead of dropping the clip
//! or guessing it.

use dui_core::source_model::{self as m, StyleValue as V};

pub(crate) fn length(raw: &str) -> Option<m::Length> {
    crate::value::numeric_length(raw)
        .or_else(|| crate::evaluation::calc_length(raw, &std::collections::BTreeMap::new()))
}

pub(crate) fn geometry_box(raw: &str) -> Option<m::ClipShapeReferenceBox> {
    Some(match raw {
        "margin-box" => m::ClipShapeReferenceBox::MarginBox,
        "border-box" => m::ClipShapeReferenceBox::BorderBox,
        "padding-box" => m::ClipShapeReferenceBox::PaddingBox,
        "content-box" => m::ClipShapeReferenceBox::ContentBox,
        "fill-box" => m::ClipShapeReferenceBox::FillBox,
        "stroke-box" => m::ClipShapeReferenceBox::StrokeBox,
        "view-box" => m::ClipShapeReferenceBox::ViewBox,
        _ => return None,
    })
}

fn split_top_level_commas(text: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth == 0 {
        out.push(text[start..].trim());
        Some(out)
    } else {
        None
    }
}

// Circular margin-style expansion of one to four values into top/right/bottom/left
// or, for corner radii, into top-left/top-right/bottom-right/bottom-left order.
fn expand4<T: Clone>(values: &[T]) -> Option<[T; 4]> {
    Some(match values {
        [one] => [one.clone(), one.clone(), one.clone(), one.clone()],
        [first, second] => [first.clone(), second.clone(), first.clone(), second.clone()],
        [first, second, third] => [first.clone(), second.clone(), third.clone(), second.clone()],
        [first, second, third, fourth] => {
            [first.clone(), second.clone(), third.clone(), fourth.clone()]
        }
        _ => return None,
    })
}

// Split one token on slashes that sit outside parentheses, so the border-radius
// slash separator parses in both the spaced and the unspaced serialization.
fn split_slash_token(token: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in token.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '/' if depth == 0 => {
                if start < index {
                    out.push(&token[start..index]);
                }
                out.push("/");
                start = index + 1;
            }
            _ => {}
        }
    }
    if start < token.len() {
        out.push(&token[start..]);
    }
    out
}

// The border-radius shorthand grammar inside `round`: `<length-percentage>{1,4}`
// with an optional slash-separated vertical list.
fn corner_radii(tokens: &[&str]) -> Option<m::ClipShapeCorners> {
    let split: Vec<&str> = tokens
        .iter()
        .flat_map(|token| split_slash_token(token))
        .collect();
    let tokens = split.as_slice();
    let slash = tokens.iter().position(|token| *token == "/");
    let (horizontal_tokens, vertical_tokens) = match slash {
        Some(at) => (&tokens[..at], &tokens[at + 1..]),
        None => (tokens, tokens),
    };
    if horizontal_tokens.is_empty() || vertical_tokens.is_empty() {
        return None;
    }
    let mut horizontal = Vec::new();
    for token in horizontal_tokens {
        horizontal.push(length(token)?);
    }
    let mut vertical = Vec::new();
    for token in vertical_tokens {
        vertical.push(length(token)?);
    }
    let [tl, tr, br, bl] = expand4(&horizontal)?;
    let [vtl, vtr, vbr, vbl] = expand4(&vertical)?;
    let corner = |x: m::Length, y: m::Length| m::ClipShapeCornerRadius { x, y };
    Some(m::ClipShapeCorners {
        top_left: corner(tl, vtl),
        top_right: corner(tr, vtr),
        bottom_right: corner(br, vbr),
        bottom_left: corner(bl, vbl),
    })
}

// Split shape-function arguments on whitespace, then peel off a trailing
// `round <border-radius>` clause shared by the rectangle shapes.
fn split_round_clause(inner: &str) -> Option<(Vec<&str>, Option<m::ClipShapeCorners>)> {
    let tokens = crate::value::css_components(inner)?;
    if tokens.is_empty() {
        return Some((tokens, None));
    }
    if let Some(at) = tokens
        .iter()
        .position(|token| token.eq_ignore_ascii_case("round"))
    {
        let round = corner_radii(&tokens[at + 1..])?;
        if tokens[..at].is_empty() {
            return None;
        }
        return Some((tokens[..at].to_vec(), Some(round)));
    }
    Some((tokens, None))
}

pub(crate) fn position_center(raw: &str) -> Option<m::ClipShapeCenter> {
    let position = crate::fill::parse_position(raw)?;
    let axis = |axis: m::FillAxisPosition| m::ClipShapeCenterAxis {
        alignment: axis.alignment,
        offset: axis.offset,
    };
    Some(m::ClipShapeCenter {
        x: axis(position.x),
        y: axis(position.y),
    })
}

fn radial_size(token: &str) -> Option<m::ClipShapeRadius> {
    match token {
        "closest-side" => Some(m::ClipShapeRadius::Extent(
            m::ClipShapeRadialExtent::ClosestSide,
        )),
        "farthest-side" => Some(m::ClipShapeRadius::Extent(
            m::ClipShapeRadialExtent::FarthestSide,
        )),
        _ => length(token).map(m::ClipShapeRadius::Length),
    }
}

// `<radial-size>? [at <position>]?` shared by circle() and ellipse(). Returns the
// radius tokens in order plus the optional center.
fn split_radius_at(inner: &str) -> Option<(Vec<&str>, Option<m::ClipShapeCenter>)> {
    let tokens = crate::value::css_components(inner)?;
    if let Some(at) = tokens.iter().position(|token| *token == "at") {
        if at == tokens.len() - 1 {
            return None;
        }
        let center = position_center(&tokens[at + 1..].join(" "))?;
        Some((tokens[..at].to_vec(), Some(center)))
    } else {
        Some((tokens, None))
    }
}

fn rect_edge(token: &str, percentage: bool) -> Option<m::ClipShapeRectEdge> {
    if token == "auto" {
        return Some(m::ClipShapeRectEdge::Auto(m::ClipShapeRectAuto::Auto));
    }
    let parsed = length(token)?;
    if !percentage && parsed.unit == m::LengthUnit::Percent {
        return None;
    }
    Some(m::ClipShapeRectEdge::Length(parsed))
}

fn inset_shape(inner: &str) -> Option<m::ClipShape> {
    let (tokens, round) = split_round_clause(inner)?;
    let mut insets = Vec::new();
    for token in &tokens {
        insets.push(length(token)?);
    }
    let [top, right, bottom, left] = expand4(&insets)?;
    Some(m::ClipShape::Inset(m::ClipShapeInset {
        inset: m::ClipShapeInsets {
            top,
            right,
            bottom,
            left,
            round,
        },
    }))
}

fn xywh_shape(inner: &str) -> Option<m::ClipShape> {
    let (tokens, round) = split_round_clause(inner)?;
    let [x, y, width, height] = tokens.as_slice() else {
        return None;
    };
    let width = length(width)?;
    let height = length(height)?;
    if width.value < 0.0 || height.value < 0.0 {
        return None;
    }
    Some(m::ClipShape::Xywh(m::ClipShapeXywh {
        xywh: m::ClipShapeXywhRect {
            x: length(x)?,
            y: length(y)?,
            width,
            height,
            round,
        },
    }))
}

fn rect_shape(inner: &str, legacy: bool) -> Option<m::ClipShape> {
    // The css-shapes rect() is whitespace-separated; the legacy clip rect() also
    // allows the comma-separated CSS 2 serialization.
    let (edges, round) = if legacy && inner.contains(',') {
        let parts = split_top_level_commas(inner)?;
        let mut edge_tokens = Vec::new();
        let mut round_tokens = Vec::new();
        let mut in_round = false;
        for part in parts {
            for token in crate::value::css_components(part)? {
                if token.eq_ignore_ascii_case("round") {
                    in_round = true;
                } else if in_round {
                    round_tokens.push(token);
                } else {
                    edge_tokens.push(token);
                }
            }
        }
        let round = if in_round {
            Some(corner_radii(&round_tokens)?)
        } else {
            None
        };
        (edge_tokens, round)
    } else {
        split_round_clause(inner)?
    };
    let [top, right, bottom, left] = edges.as_slice() else {
        return None;
    };
    Some(m::ClipShape::Rect(m::ClipShapeRect {
        rect: m::ClipShapeRectEdges {
            top: rect_edge(top, !legacy)?,
            right: rect_edge(right, !legacy)?,
            bottom: rect_edge(bottom, !legacy)?,
            left: rect_edge(left, !legacy)?,
            round,
        },
    }))
}

fn circle_shape(inner: &str) -> Option<m::ClipShape> {
    let (tokens, center) = split_radius_at(inner)?;
    let radius = match tokens.as_slice() {
        [] => None,
        [one] => Some(radial_size(one)?),
        // css-shapes: two <length-percentage> values are invalid for circle().
        _ => return None,
    };
    Some(m::ClipShape::Circle(m::ClipShapeCircle {
        circle: m::ClipShapeCircleShape { radius, center },
    }))
}

fn ellipse_shape(inner: &str) -> Option<m::ClipShape> {
    let (tokens, center) = split_radius_at(inner)?;
    let (radius_x, radius_y) = match tokens.as_slice() {
        [] => (None, None),
        // A keyword sizes both axes; a single length is invalid for ellipse().
        [one]
            if radial_size(one)
                .is_some_and(|radius| matches!(radius, m::ClipShapeRadius::Extent(_))) =>
        {
            let radius = radial_size(one)?;
            (Some(radius.clone()), Some(radius))
        }
        [x, y] => {
            let radius_x = radial_size(x)?;
            let radius_y = radial_size(y)?;
            if !matches!(radius_x, m::ClipShapeRadius::Length(_))
                || !matches!(radius_y, m::ClipShapeRadius::Length(_))
            {
                return None;
            }
            (Some(radius_x), Some(radius_y))
        }
        _ => return None,
    };
    Some(m::ClipShape::Ellipse(m::ClipShapeEllipse {
        ellipse: m::ClipShapeEllipseShape {
            radius_x,
            radius_y,
            center,
        },
    }))
}

fn point(tokens: &[&str]) -> Option<m::ClipShapePoint> {
    let [x, y] = tokens else {
        return None;
    };
    Some(m::ClipShapePoint {
        x: length(x)?,
        y: length(y)?,
    })
}

fn polygon_shape(inner: &str) -> Option<m::ClipShape> {
    let parts = split_top_level_commas(inner)?;
    if parts.is_empty() {
        return None;
    }
    let mut fill_rule = None;
    let mut round = None;
    let mut points = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        let mut tokens = crate::value::css_components(part)?;
        if index == 0 {
            let mut prefix = false;
            if tokens
                .first()
                .is_some_and(|token| matches!(*token, "nonzero" | "evenodd"))
            {
                fill_rule = Some(match tokens.remove(0) {
                    "nonzero" => m::ClipShapeFillRule::Nonzero,
                    _ => m::ClipShapeFillRule::Evenodd,
                });
                prefix = true;
            }
            if tokens
                .first()
                .is_some_and(|token| token.eq_ignore_ascii_case("round"))
            {
                if tokens.len() < 2 {
                    return None;
                }
                round = Some(length(tokens[1])?);
                tokens.drain(..2);
                prefix = true;
            }
            // The fill-rule/round prefix is its own comma-separated group: once it
            // appears, the first point starts in the next segment.
            if prefix {
                if !tokens.is_empty() {
                    return None;
                }
                continue;
            }
        }
        points.push(point(&tokens)?);
    }
    if points.is_empty() {
        return None;
    }
    Some(m::ClipShape::Polygon(m::ClipShapePolygon {
        polygon: m::ClipShapePolygonShape {
            points,
            fill_rule,
            round,
        },
    }))
}

pub(crate) fn basic_shape(name: &str, inner: &str) -> Option<m::ClipShape> {
    match name {
        "inset" => inset_shape(inner),
        "xywh" => xywh_shape(inner),
        "rect" => rect_shape(inner, false),
        "circle" => circle_shape(inner),
        "ellipse" => ellipse_shape(inner),
        "polygon" => polygon_shape(inner),
        _ => None,
    }
}

/// `path( <fill-rule>?, <string> )` (CSS Shapes 1 §3.1).
fn path(inner: &str) -> Option<m::ClipShape> {
    let args = crate::evaluation::split_top_level(inner, ',')?;
    // A comma inside the quoted data does not split it.
    let (rule, data) = match args.as_slice() {
        [data] => (None, *data),
        [rule, data] => {
            let rule = match rule.trim().to_ascii_lowercase().as_str() {
                "nonzero" => m::ClipShapeFillRule::Nonzero,
                "evenodd" => m::ClipShapeFillRule::Evenodd,
                _ => return None,
            };
            (Some(rule), *data)
        }
        _ => return None,
    };
    crate::motion::path_shape(data, rule)
}

const UNMODELED_URL_REASON: &str =
    "clip-path url() references an SVG clipPath element, which the model does not represent";
const UNMODELED_SHAPE_REASON: &str =
    "clip-path shape() with relative, keyword or smooth commands is not modeled";

fn unmodeled(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

/// Parse a clip-path value (CSS Masking 1 §5.1). `none` and invalid values return
/// `None`, so the caller's generic handling applies; `url()` and `shape()`
/// are valid CSS the model cannot represent and stay unresolved with a precise reason.
pub fn clip_path_value(raw: &str) -> Option<V> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let tokens = crate::value::css_components(&lower)?;
    // The letters of path data have a meaning in either case.
    let written = crate::value::css_components(trimmed)?;
    let mut shape = None;
    let mut reference_box = None;
    for (token, written) in tokens.iter().zip(written) {
        if let Some(open) = token.find('(') {
            if !token.ends_with(')') {
                return None;
            }
            let name = &token[..open];
            let inner = &token[open + 1..token.len() - 1];
            if name == "url" {
                return Some(unmodeled(trimmed, UNMODELED_URL_REASON));
            }
            if shape.is_some() {
                return None;
            }
            shape = Some(match name {
                "shape" => match crate::box_path::box_path(inner) {
                    Some(shape) => shape,
                    None => return Some(unmodeled(trimmed, UNMODELED_SHAPE_REASON)),
                },
                "path" => path(&written[open + 1..written.len() - 1])?,
                _ => basic_shape(name, inner)?,
            });
        } else {
            let reference = geometry_box(token)?;
            if reference_box.is_some() {
                return None;
            }
            reference_box = Some(reference);
        }
    }
    let shape = match (shape, reference_box) {
        // A bare geometry box clips to the box edges, including any corner shaping
        // the element's own border radius gives that box (CSS Masking 1 §5.1).
        (None, Some(reference)) => m::ClipShape::Box(m::ClipShapeBox {
            shaped_box: reference,
        }),
        (Some(shape), _) => shape,
        (None, None) => return None,
    };
    Some(V::ClipShape {
        clips: vec![m::ClipShapeClip {
            shape,
            reference_box,
        }],
    })
}

/// Parse the legacy clip value (CSS 2 §11.1.2). `auto` and invalid values return
/// `None`; only the comma-or-space rect() form is valid. Percentages are not lengths
/// and are rejected per the CSS 2 grammar.
pub fn legacy_clip_value(raw: &str) -> Option<V> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let inner = lower.strip_prefix("rect(")?.strip_suffix(')')?;
    Some(V::ClipShape {
        clips: vec![m::ClipShapeClip {
            shape: rect_shape(inner, true)?,
            reference_box: None,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clips(value: V) -> Vec<m::ClipShapeClip> {
        let V::ClipShape { clips } = value else {
            panic!("expected clip shapes");
        };
        clips
    }

    #[test]
    fn parses_inset_with_expanded_edges() {
        let clips = clips(clip_path_value("inset(50%)").expect("inset"));
        let m::ClipShape::Inset(inset) = &clips[0].shape else {
            panic!("expected inset");
        };
        assert_eq!(inset.inset.top.value, 50.0);
        assert_eq!(inset.inset.top.unit, m::LengthUnit::Percent);
        assert_eq!(inset.inset.left.value, 50.0);
        assert!(inset.inset.round.is_none());
        assert!(clips[0].reference_box.is_none());
    }

    #[test]
    fn parses_inset_round_and_box_in_any_order() {
        let clips = clips(clip_path_value("padding-box inset(2px 4px round 3px)").expect("inset"));
        assert_eq!(
            clips[0].reference_box,
            Some(m::ClipShapeReferenceBox::PaddingBox)
        );
        let m::ClipShape::Inset(inset) = &clips[0].shape else {
            panic!("expected inset");
        };
        assert_eq!(inset.inset.right.value, 4.0);
        let round = inset.inset.round.as_ref().expect("round");
        assert_eq!(round.top_left.x.value, 3.0);
        assert_eq!(round.bottom_right.y.value, 3.0);
    }

    #[test]
    fn parses_slash_radii() {
        let clips = clips(clip_path_value("inset(0 round 10px 20px / 5px)").expect("inset"));
        let m::ClipShape::Inset(inset) = &clips[0].shape else {
            panic!("expected inset");
        };
        let round = inset.inset.round.as_ref().expect("round");
        assert_eq!(round.top_left.x.value, 10.0);
        assert_eq!(round.top_right.x.value, 20.0);
        assert_eq!(round.bottom_left.x.value, 20.0);
        assert_eq!(round.top_right.y.value, 5.0);
    }

    #[test]
    fn parses_circle_with_center_and_extent() {
        let clips = clips(clip_path_value("circle(closest-side at 25% 40%)").expect("circle"));
        let m::ClipShape::Circle(circle) = &clips[0].shape else {
            panic!("expected circle");
        };
        assert!(matches!(
            circle.circle.radius,
            Some(m::ClipShapeRadius::Extent(
                m::ClipShapeRadialExtent::ClosestSide
            ))
        ));
        let center = circle.circle.center.as_ref().expect("center");
        assert_eq!(center.x.alignment, 0.25);
        assert_eq!(center.y.alignment, 0.4);
    }

    #[test]
    fn circle_rejects_two_lengths() {
        assert!(clip_path_value("circle(10px 20px)").is_none());
    }

    #[test]
    fn parses_ellipse_two_radii() {
        let clips = clips(clip_path_value("ellipse(10px 20% at center)").expect("ellipse"));
        let m::ClipShape::Ellipse(ellipse) = &clips[0].shape else {
            panic!("expected ellipse");
        };
        let Some(m::ClipShapeRadius::Length(x)) = &ellipse.ellipse.radius_x else {
            panic!("expected length radius");
        };
        assert_eq!(x.value, 10.0);
        let Some(m::ClipShapeRadius::Length(y)) = &ellipse.ellipse.radius_y else {
            panic!("expected length radius");
        };
        assert_eq!(y.unit, m::LengthUnit::Percent);
    }

    #[test]
    fn parses_polygon_with_fill_rule_and_round() {
        let clips = clips(
            clip_path_value("polygon(evenodd round 2px, 0 0, 100% 0, 50% 100%)").expect("polygon"),
        );
        let m::ClipShape::Polygon(polygon) = &clips[0].shape else {
            panic!("expected polygon");
        };
        assert_eq!(polygon.polygon.points.len(), 3);
        assert_eq!(
            polygon.polygon.fill_rule,
            Some(m::ClipShapeFillRule::Evenodd)
        );
        assert_eq!(
            polygon.polygon.round.as_ref().map(|length| length.value),
            Some(2.0)
        );
    }

    #[test]
    fn parses_xywh_and_rejects_negative_size() {
        let clips = clips(clip_path_value("xywh(1px 2px 3px 4px)").expect("xywh"));
        let m::ClipShape::Xywh(xywh) = &clips[0].shape else {
            panic!("expected xywh");
        };
        assert_eq!(xywh.xywh.width.value, 3.0);
        assert!(clip_path_value("xywh(1px 2px -3px 4px)").is_none());
    }

    #[test]
    fn parses_rect_edges_with_auto() {
        let clips = clips(clip_path_value("rect(auto 10px 20% 0)").expect("rect"));
        let m::ClipShape::Rect(rect) = &clips[0].shape else {
            panic!("expected rect");
        };
        assert!(matches!(rect.rect.top, m::ClipShapeRectEdge::Auto(_)));
        let m::ClipShapeRectEdge::Length(bottom) = &rect.rect.bottom else {
            panic!("expected length");
        };
        assert_eq!(bottom.unit, m::LengthUnit::Percent);
    }

    #[test]
    fn bare_geometry_box_is_the_box_shape() {
        let clips = clips(clip_path_value("content-box").expect("box"));
        assert_eq!(
            clips[0].shape,
            m::ClipShape::Box(m::ClipShapeBox {
                shaped_box: m::ClipShapeReferenceBox::ContentBox
            })
        );
    }

    #[test]
    fn none_returns_to_generic_handling() {
        assert!(clip_path_value("none").is_none());
    }

    #[test]
    fn a_path_keeps_its_letters_and_its_fill_rule() {
        let raw = "path(evenodd, 'M10,10 l20 0 V40 Z') padding-box";
        let clips = clips(clip_path_value(raw).expect("path"));
        let m::ClipShape::Path(shape) = &clips[0].shape else {
            panic!("expected a path");
        };
        assert_eq!(shape.path.fill_rule, Some(m::ClipShapeFillRule::Evenodd));
        assert_eq!(
            shape.path.segments,
            crate::motion::path_data("M10 10 L30 10 V40 Z").expect("segments")
        );
        assert_eq!(
            clips[0].reference_box,
            Some(m::ClipShapeReferenceBox::PaddingBox)
        );
        assert!(clip_path_value("path('nonsense')").is_none());
        assert!(clip_path_value("path(winding, 'M0 0 L1 1')").is_none());
    }

    #[test]
    fn url_and_relative_shapes_stay_unresolved_with_precise_reasons() {
        assert!(matches!(
            clip_path_value("shape(from 0 0, line to 10px 0, close)"),
            Some(V::ClipShape { .. })
        ));
        for (raw, reason) in [
            ("url(#clip)", "SVG clipPath element"),
            (
                "shape(from 0 0, line by 10px 0)",
                "relative, keyword or smooth commands is not modeled",
            ),
        ] {
            let V::Unresolved { reason: text, .. } = clip_path_value(raw).expect("unresolved")
            else {
                panic!("expected unresolved for {raw}");
            };
            assert!(text.contains(reason), "{text}");
        }
    }

    #[test]
    fn legacy_clip_parses_commas_and_spaces() {
        for raw in ["rect(0, 10px, 20px, 0)", "rect(0 10px 20px 0)"] {
            let clips = clips(legacy_clip_value(raw).expect("legacy rect"));
            let m::ClipShape::Rect(rect) = &clips[0].shape else {
                panic!("expected rect");
            };
            let m::ClipShapeRectEdge::Length(right) = &rect.rect.right else {
                panic!("expected length");
            };
            assert_eq!(right.value, 10.0);
        }
        assert!(legacy_clip_value("auto").is_none());
        assert!(legacy_clip_value("rect(0 10% 20px 0)").is_none());
    }

    #[test]
    fn legacy_clip_allows_negative_lengths() {
        let clips = clips(legacy_clip_value("rect(-10px, 10px, 20px, 0)").expect("negative"));
        let m::ClipShape::Rect(rect) = &clips[0].shape else {
            panic!("expected rect");
        };
        let m::ClipShapeRectEdge::Length(top) = &rect.rect.top else {
            panic!("expected length");
        };
        assert_eq!(top.value, -10.0);
    }
}
