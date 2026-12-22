//! Conservative, spec-grounded `getBoundingClientRect()` proofs for SVG graphics content
//! during browserless execution (#980).
//!
//! Geometry follows SVG 2 (§5.4, §8.2, §8.3, §8.5, §9.3, §10, §15.5) and CSSOM View §7:
//! - Never-rendered SVG elements (`defs`, `title`, `desc`, `metadata`, `symbol`, `marker`,
//!   `pattern`, `clipPath`, `mask`, gradients, `filter` / `fe*`, `script`, `style`, `view`,
//!   animation elements, and all their descendants) and elements hidden by `display: none`
//!   answer an empty zero-sized rectangle `(0, 0, 0, 0)`.
//! - Rendered SVG shapes (`rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`),
//!   explicitly sized `image`, and containers (`g`, `a`, nested `svg`) compute their exact
//!   object bounding box (fill box, excluding stroke) in their own inner user space, then
//!   transform its four corners through the single composed 2D affine CTM from the proven
//!   outer `<svg>` CSS content box.
//! - Anything that cannot be proven exactly (`text`, `tspan`, `textPath`, `use`,
//!   `foreignObject`, `switch`, auto-sized `image`, unresolved CSS overrides of geometry or
//!   transform properties, malformed paths/number lists, non-finite values, or degenerate
//!   child contributions to a container union) returns `Err` with a specific reason instead
//!   of guessing.

use super::{
    answers::hidden_box_json,
    context::Context,
    elements::literal_text,
    proof::Proof,
    rects::{VisualMatrix, VisualRect},
};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SvgRect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

impl SvgRect {
    pub(super) fn empty() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        }
    }

    fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);
        Self {
            x,
            y,
            width: right - x,
            height: bottom - y,
        }
    }

    fn finite(self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|value| value.is_finite())
    }
}

/// The proven nearest SVG viewport coordinate-system dimensions, used to resolve SVG
/// percentage lengths (SVG 2 §8.3) and default `width`/`height` (`100%`) on nested `<svg>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SvgViewport {
    pub(super) width: f64,
    pub(super) height: f64,
}

impl SvgViewport {
    fn normalized_diagonal(self) -> f64 {
        ((self.width * self.width + self.height * self.height) / 2.0).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SvgMatrix {
    pub(super) a: f64,
    pub(super) b: f64,
    pub(super) c: f64,
    pub(super) d: f64,
    pub(super) e: f64,
    pub(super) f: f64,
}

impl From<VisualMatrix> for SvgMatrix {
    fn from(value: VisualMatrix) -> Self {
        Self {
            a: value.a,
            b: value.b,
            c: value.c,
            d: value.d,
            e: value.e,
            f: value.f,
        }
    }
}

impl SvgMatrix {
    fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    fn translate(x: f64, y: f64) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: x,
            f: y,
        }
    }

    fn scale(sx: f64, sy: f64) -> Self {
        Self {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            e: 0.0,
            f: 0.0,
        }
    }

    fn multiply(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            e: self.a * rhs.e + self.c * rhs.f + self.e,
            f: self.b * rhs.e + self.d * rhs.f + self.f,
        }
    }

    fn is_translation_only(self) -> bool {
        (self.a - 1.0).abs() <= 1e-12
            && self.b.abs() <= 1e-12
            && self.c.abs() <= 1e-12
            && (self.d - 1.0).abs() <= 1e-12
    }

    fn point(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    /// Transform the four corners of an object bounding box through this 2D affine matrix
    /// and return their axis-aligned bounding box (SVG 2 §15.5, CSSOM View §7).
    fn transform_rect(self, rect: SvgRect) -> Result<SvgRect, String> {
        if !self.finite() || !rect.finite() {
            return Err("SVG bounding box is not finite".to_owned());
        }
        let points = [
            self.point(rect.x, rect.y),
            self.point(rect.x + rect.width, rect.y),
            self.point(rect.x, rect.y + rect.height),
            self.point(rect.x + rect.width, rect.y + rect.height),
        ];
        if points
            .iter()
            .any(|(px, py)| !px.is_finite() || !py.is_finite())
        {
            return Err("transformed SVG bounding box is not finite".to_owned());
        }
        let min_x = points
            .iter()
            .map(|point| point.0)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let max_x = points
            .iter()
            .map(|point| point.0)
            .reduce(f64::max)
            .unwrap_or(0.0);
        let min_y = points
            .iter()
            .map(|point| point.1)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let max_y = points
            .iter()
            .map(|point| point.1)
            .reduce(f64::max)
            .unwrap_or(0.0);
        let out = SvgRect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        };
        if !out.finite() {
            return Err("transformed SVG bounding box is not finite".to_owned());
        }
        Ok(out)
    }

    fn finite(self) -> bool {
        [self.a, self.b, self.c, self.d, self.e, self.f]
            .iter()
            .all(|value| value.is_finite())
    }
}

#[derive(Clone, Copy, Debug)]
enum SvgLengthAxis {
    Horizontal,
    Vertical,
    Diagonal,
}

fn svg_prop_checked(element: &sm::Element, name: &str) -> Result<Option<String>, String> {
    let expr = element.props.get(name).or_else(|| {
        let kebab = name.replace('_', "-");
        (kebab != name).then(|| element.props.get(&kebab)).flatten()
    });
    let Some(expr) = expr else {
        return Ok(None);
    };
    literal_text(std::slice::from_ref(expr))
        .map(Some)
        .ok_or_else(|| format!("SVG attribute {name} is not a literal value"))
}

fn parse_finite_decimal(text: &str) -> Option<f64> {
    if text.is_empty()
        || !text
            .chars()
            .all(|ch| ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.' | 'e' | 'E'))
    {
        return None;
    }
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// Parse an SVG `<length-percentage>` attribute value (SVG 2 §8.3, CSS Values 4 §5.2).
/// Supports unitless numbers, CSS absolute length units (`px`, `pt`, `pc`, `in`, `cm`, `mm`,
/// `q`), and percentages when a proven nearest SVG viewport is available.
fn parse_svg_length(
    raw: &str,
    name: &str,
    axis: SvgLengthAxis,
    viewport: Option<SvgViewport>,
) -> Result<f64, String> {
    let text = raw.trim();
    if let Some(prefix) = text.strip_suffix('%') {
        let percent = parse_finite_decimal(prefix)
            .ok_or_else(|| format!("SVG attribute {name} is not a proven percentage length"))?;
        let Some(vp) = viewport else {
            return Err(format!(
                "SVG attribute {name} percentage length has no proven viewport"
            ));
        };
        let basis = match axis {
            SvgLengthAxis::Horizontal => vp.width,
            SvgLengthAxis::Vertical => vp.height,
            SvgLengthAxis::Diagonal => vp.normalized_diagonal(),
        };
        let resolved = (percent / 100.0) * basis;
        if resolved.is_finite() {
            return Ok(resolved);
        }
        return Err(format!("SVG attribute {name} length is not finite"));
    }
    let unit_start = text
        .char_indices()
        .rev()
        .take_while(|(_, ch)| ch.is_ascii_alphabetic())
        .last()
        .map_or(text.len(), |(index, _)| index);
    let (number_part, unit_part) = text.split_at(unit_start);
    let factor = match unit_part.to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "q" => 96.0 / 101.6,
        _ => {
            return Err(format!(
                "SVG attribute {name} is not a proven absolute length"
            ));
        }
    };
    let value = parse_finite_decimal(number_part)
        .ok_or_else(|| format!("SVG attribute {name} is not a proven absolute length"))?;
    let resolved = value * factor;
    if resolved.is_finite() {
        Ok(resolved)
    } else {
        Err(format!("SVG attribute {name} length is not finite"))
    }
}

fn svg_length_prop(
    element: &sm::Element,
    name: &str,
    fallback: f64,
    axis: SvgLengthAxis,
    viewport: Option<SvgViewport>,
) -> Result<f64, String> {
    let Some(raw) = svg_prop_checked(element, name)? else {
        return Ok(fallback);
    };
    parse_svg_length(&raw, name, axis, viewport)
}

/// A whitespace/comma separated SVG number list. Any other character, or a token that is
/// not a finite number, makes the whole list unproven (`None`) instead of being skipped:
/// a browser treats such a value as an error, never as the numbers around the error.
pub(super) fn svg_numbers(text: &str) -> Option<Vec<f64>> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_whitespace() || ch == ',' {
            continue;
        }
        if !(ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.')) {
            return None;
        }
        let mut token = String::from(ch);
        while let Some(&next) = chars.peek() {
            if next.is_ascii_digit()
                || next == '.'
                || ((next == '-' || next == '+') && matches!(token.chars().last(), Some('e' | 'E')))
                || ((next == 'e' || next == 'E') && !token.contains(['e', 'E']))
            {
                token.push(next);
                chars.next();
            } else {
                break;
            }
        }
        let value = token
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())?;
        out.push(value);
    }
    Some(out)
}

/// The `viewBox` of an SVG viewport. Absent is `Ok(None)`. A list that does not parse, or a
/// non-positive width or height (an error or disabled rendering per SVG 2 §8.6), is unproven
/// rather than silently treated as absent.
fn svg_view_box(element: &sm::Element) -> Result<Option<(f64, f64, f64, f64)>, String> {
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
fn svg_transform_matrix(element: &sm::Element) -> Result<SvgMatrix, String> {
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

fn cubic_at(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let mt = 1.0 - t;
    mt * mt * mt * p0 + 3.0 * mt * mt * t * p1 + 3.0 * mt * t * t * p2 + t * t * t * p3
}

fn quad_at(p0: f64, p1: f64, p2: f64, t: f64) -> f64 {
    let mt = 1.0 - t;
    mt * mt * p0 + 2.0 * mt * t * p1 + t * t * p2
}

fn push_point(points: &mut Vec<(f64, f64)>, x: f64, y: f64) -> Result<(), String> {
    if !x.is_finite() || !y.is_finite() {
        return Err("SVG path coordinates are not finite".to_owned());
    }
    points.push((x, y));
    Ok(())
}

/// Object bounding box of a path for the full SVG 2 path command grammar (`M/m`, `L/l`,
/// `H/h`, `V/v`, `C/c`, `S/s`, `Q/q`, `T/t`, `A/a`, `Z/z`). Cubic, quadratic and
/// elliptical-arc extrema are solved exactly rather than approximated from control points or
/// tessellation (SVG 2 §15.5: control points alone are not the bbox).
pub(super) fn svg_path_object_bbox(data: &str) -> Result<Option<SvgRect>, String> {
    #[derive(Clone, Debug)]
    enum Token {
        Command(char),
        Number(f64),
        ArcFlag(bool),
    }
    let chars: Vec<char> = data.chars().collect();
    let scan_number = |start: usize| -> Result<(String, usize), String> {
        let mut index = start;
        if matches!(chars.get(index), Some('+' | '-')) {
            index += 1;
        }
        let mut digits = 0usize;
        while chars.get(index).is_some_and(|ch| ch.is_ascii_digit()) {
            index += 1;
            digits += 1;
        }
        if chars.get(index) == Some(&'.') {
            index += 1;
            while chars.get(index).is_some_and(|ch| ch.is_ascii_digit()) {
                index += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            return Err("SVG path data contains an invalid number".to_owned());
        }
        if matches!(chars.get(index), Some('e' | 'E')) {
            let exponent = index;
            index += 1;
            if matches!(chars.get(index), Some('+' | '-')) {
                index += 1;
            }
            let exponent_digits = index;
            while chars.get(index).is_some_and(|ch| ch.is_ascii_digit()) {
                index += 1;
            }
            if index == exponent_digits {
                return Err("SVG path data contains an invalid number".to_owned());
            }
            debug_assert!(index > exponent);
        }
        Ok((chars[start..index].iter().collect(), index))
    };
    let mut tokens = Vec::new();
    let mut char_index = 0usize;
    let mut arc_parameter = None;
    while char_index < chars.len() {
        let ch = chars[char_index];
        if ch.is_whitespace() || ch == ',' {
            char_index += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            arc_parameter = matches!(ch, 'A' | 'a').then_some(0_u8);
            tokens.push(Token::Command(ch));
            char_index += 1;
            continue;
        }
        if ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.') {
            // Each seven-parameter arc has two single-character flags. Split
            // them before scanning a number: even its exponent belongs only
            // to the coordinate that follows the flags.
            if let Some(parameter) = &mut arc_parameter {
                let flag = matches!(*parameter, 3 | 4);
                *parameter = (*parameter + 1) % 7;
                if flag {
                    if !matches!(ch, '0' | '1') {
                        return Err("SVG elliptical arc flag is not 0 or 1".to_owned());
                    }
                    tokens.push(Token::ArcFlag(ch == '1'));
                    char_index += 1;
                    continue;
                }
            }
            let (text, next) = scan_number(char_index)?;
            let number = text
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
                .ok_or_else(|| "SVG path data contains an invalid number".to_owned())?;
            tokens.push(Token::Number(number));
            char_index = next;
        } else {
            return Err("SVG path data contains an unsupported character".to_owned());
        }
    }
    // SVG 2 §9.3.9: path data must begin with a moveto. Anything else is an error whose
    // partial rendering is not modeled here.
    if !matches!(tokens.first(), None | Some(Token::Command('M' | 'm'))) {
        return Err("SVG path data does not begin with a moveto".to_owned());
    }
    fn number(tokens: &[Token], index: &mut usize) -> Result<f64, String> {
        if let Some(Token::Number(value)) = tokens.get(*index) {
            *index += 1;
            Ok(*value)
        } else {
            Err("SVG path data ended inside a command".to_owned())
        }
    }
    fn pair(
        tokens: &[Token],
        index: &mut usize,
        x: f64,
        y: f64,
        relative: bool,
    ) -> Result<(f64, f64), String> {
        let dx = number(tokens, index)?;
        let dy = number(tokens, index)?;
        let out = if relative { (x + dx, y + dy) } else { (dx, dy) };
        if !out.0.is_finite() || !out.1.is_finite() {
            return Err("SVG path coordinates are not finite".to_owned());
        }
        Ok(out)
    }
    fn cubic_parameters(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
        let a = 3.0 * (-p0 + 3.0 * p1 - 3.0 * p2 + p3);
        let b = 6.0 * (p0 - 2.0 * p1 + p2);
        let c = 3.0 * (p1 - p0);
        let mut roots = Vec::new();
        if a.abs() < 1e-12 {
            if b.abs() > 1e-12 {
                roots.push(-c / b);
            }
        } else {
            let discriminant = b * b - 4.0 * a * c;
            if discriminant >= 0.0 {
                let root = discriminant.sqrt();
                roots.push((-b + root) / (2.0 * a));
                roots.push((-b - root) / (2.0 * a));
            }
        }
        roots.into_iter().filter(|t| *t > 0.0 && *t < 1.0).collect()
    }
    fn push_cubic(
        points: &mut Vec<(f64, f64)>,
        (x0, y0): (f64, f64),
        (x1, y1): (f64, f64),
        (x2, y2): (f64, f64),
        (x3, y3): (f64, f64),
    ) -> Result<(), String> {
        push_point(points, x0, y0)?;
        push_point(points, x3, y3)?;
        for t in cubic_parameters(x0, x1, x2, x3) {
            push_point(
                points,
                cubic_at(x0, x1, x2, x3, t),
                cubic_at(y0, y1, y2, y3, t),
            )?;
        }
        for t in cubic_parameters(y0, y1, y2, y3) {
            push_point(
                points,
                cubic_at(x0, x1, x2, x3, t),
                cubic_at(y0, y1, y2, y3, t),
            )?;
        }
        Ok(())
    }
    fn push_quadratic(
        points: &mut Vec<(f64, f64)>,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    ) -> Result<(), String> {
        push_point(points, x0, y0)?;
        push_point(points, x2, y2)?;
        for (p0, p1, p2) in [(x0, x1, x2), (y0, y1, y2)] {
            let denominator = p0 - 2.0 * p1 + p2;
            if denominator.abs() <= 1e-12 {
                continue;
            }
            let t = (p0 - p1) / denominator;
            if t > 0.0 && t < 1.0 {
                push_point(points, quad_at(x0, x1, x2, t), quad_at(y0, y1, y2, t))?;
            }
        }
        Ok(())
    }

    fn arc_flag(tokens: &[Token], index: &mut usize) -> Result<bool, String> {
        let Some(Token::ArcFlag(flag)) = tokens.get(*index) else {
            return Err("SVG path data ended inside an arc command".to_owned());
        };
        *index += 1;
        Ok(*flag)
    }

    fn arc_point(
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        cos_phi: f64,
        sin_phi: f64,
        theta: f64,
    ) -> (f64, f64) {
        (
            cx + rx * cos_phi * theta.cos() - ry * sin_phi * theta.sin(),
            cy + rx * sin_phi * theta.cos() + ry * cos_phi * theta.sin(),
        )
    }

    fn angle_on_arc(theta: f64, start: f64, delta: f64) -> bool {
        let turns = 2.0 * std::f64::consts::PI;
        if delta >= 0.0 {
            (theta - start).rem_euclid(turns) <= delta + 1e-12
        } else {
            (start - theta).rem_euclid(turns) <= -delta + 1e-12
        }
    }

    /// Endpoint parameterization and exact extrema of an elliptical arc (SVG 1.1 §F.6,
    /// SVG 2 §9.5.1). The center form makes the x/y extrema the rotated ellipse's axis
    /// angles; only extrema inside the signed sweep contribute to the object bbox.
    fn push_arc(
        points: &mut Vec<(f64, f64)>,
        (x0, y0): (f64, f64),
        (rx, ry): (f64, f64),
        rotation: f64,
        (large_arc, sweep): (bool, bool),
        (x1, y1): (f64, f64),
    ) -> Result<(), String> {
        if rx < 0.0 || ry < 0.0 {
            return Err("SVG elliptical arc has a negative radius".to_owned());
        }
        push_point(points, x0, y0)?;
        push_point(points, x1, y1)?;
        if (x0 - x1).abs() <= f64::EPSILON && (y0 - y1).abs() <= f64::EPSILON {
            return Ok(());
        }
        if rx == 0.0 || ry == 0.0 {
            return Ok(());
        }
        let phi = rotation.to_radians();
        let (sin_phi, cos_phi) = phi.sin_cos();
        let dx = (x0 - x1) / 2.0;
        let dy = (y0 - y1) / 2.0;
        let x1_prime = cos_phi * dx + sin_phi * dy;
        let y1_prime = -sin_phi * dx + cos_phi * dy;
        let mut rx = rx.abs();
        let mut ry = ry.abs();
        let lambda = x1_prime * x1_prime / (rx * rx) + y1_prime * y1_prime / (ry * ry);
        if lambda > 1.0 {
            let scale = lambda.sqrt();
            rx *= scale;
            ry *= scale;
        }
        let rx2 = rx * rx;
        let ry2 = ry * ry;
        let x1p2 = x1_prime * x1_prime;
        let y1p2 = y1_prime * y1_prime;
        let denominator = rx2 * y1p2 + ry2 * x1p2;
        if denominator <= 0.0 {
            return Ok(());
        }
        let numerator = rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2;
        let center_scale =
            if large_arc == sweep { -1.0 } else { 1.0 } * (numerator / denominator).max(0.0).sqrt();
        let cx_prime = center_scale * rx * y1_prime / ry;
        let cy_prime = -center_scale * ry * x1_prime / rx;
        let cx = cos_phi * cx_prime - sin_phi * cy_prime + (x0 + x1) / 2.0;
        let cy = sin_phi * cx_prime + cos_phi * cy_prime + (y0 + y1) / 2.0;
        let theta1 = ((y1_prime - cy_prime) / ry).atan2((x1_prime - cx_prime) / rx);
        let theta2 = ((-y1_prime - cy_prime) / ry).atan2((-x1_prime - cx_prime) / rx);
        let mut delta = theta2 - theta1;
        let turns = 2.0 * std::f64::consts::PI;
        if sweep && delta < 0.0 {
            delta += turns;
        } else if !sweep && delta > 0.0 {
            delta -= turns;
        }
        for theta in [
            (-ry * sin_phi).atan2(rx * cos_phi),
            (-ry * sin_phi).atan2(rx * cos_phi) + std::f64::consts::PI,
            (ry * cos_phi).atan2(rx * sin_phi),
            (ry * cos_phi).atan2(rx * sin_phi) + std::f64::consts::PI,
        ] {
            if angle_on_arc(theta, theta1, delta) {
                let (x, y) = arc_point(cx, cy, rx, ry, cos_phi, sin_phi, theta);
                push_point(points, x, y)?;
            }
        }
        Ok(())
    }

    let mut points = Vec::new();
    let mut last_moveto: Option<(f64, f64)> = None;
    let mut index = 0usize;
    let mut command: Option<char> = None;
    let mut x = 0.0;
    let mut y = 0.0;
    let mut start_x = 0.0;
    let mut start_y = 0.0;
    let mut last_cubic_control: Option<(f64, f64)> = None;
    let mut last_quad_control: Option<(f64, f64)> = None;
    while index < tokens.len() {
        if let Some(Token::Command(next)) = tokens.get(index) {
            command = Some(*next);
            index += 1;
        }
        let Some(cmd) = command else {
            return Err("SVG path data has values outside a command".to_owned());
        };
        let relative = cmd.is_ascii_lowercase();
        let upper = cmd.to_ascii_uppercase();
        if upper == 'Z' {
            push_point(&mut points, x, y)?;
            x = start_x;
            y = start_y;
            push_point(&mut points, x, y)?;
            command = None;
            last_cubic_control = None;
            last_quad_control = None;
            continue;
        }
        match upper {
            'M' => {
                let (nx, ny) = pair(&tokens, &mut index, x, y, relative)?;
                x = nx;
                y = ny;
                start_x = x;
                start_y = y;
                last_moveto = Some((x, y));
                command = Some(if relative { 'l' } else { 'L' });
                last_cubic_control = None;
                last_quad_control = None;
            }
            'L' => {
                let (nx, ny) = pair(&tokens, &mut index, x, y, relative)?;
                push_point(&mut points, x, y)?;
                x = nx;
                y = ny;
                push_point(&mut points, x, y)?;
                command = Some(cmd);
                last_cubic_control = None;
                last_quad_control = None;
            }
            'H' => {
                let dx = number(&tokens, &mut index)?;
                push_point(&mut points, x, y)?;
                x = if relative { x + dx } else { dx };
                push_point(&mut points, x, y)?;
                command = Some(cmd);
                last_cubic_control = None;
                last_quad_control = None;
            }
            'V' => {
                let dy = number(&tokens, &mut index)?;
                push_point(&mut points, x, y)?;
                y = if relative { y + dy } else { dy };
                push_point(&mut points, x, y)?;
                command = Some(cmd);
                last_cubic_control = None;
                last_quad_control = None;
            }
            'C' | 'S' => {
                let first = if upper == 'S' {
                    last_cubic_control
                        .map(|(px, py)| (2.0 * x - px, 2.0 * y - py))
                        .unwrap_or((x, y))
                } else {
                    pair(&tokens, &mut index, x, y, relative)?
                };
                let second = pair(&tokens, &mut index, x, y, relative)?;
                let end = pair(&tokens, &mut index, x, y, relative)?;
                push_cubic(&mut points, (x, y), first, second, end)?;
                x = end.0;
                y = end.1;
                last_cubic_control = Some(second);
                last_quad_control = None;
                command = Some(cmd);
            }
            'Q' | 'T' => {
                let control = if upper == 'T' {
                    last_quad_control
                        .map(|(px, py)| (2.0 * x - px, 2.0 * y - py))
                        .unwrap_or((x, y))
                } else {
                    pair(&tokens, &mut index, x, y, relative)?
                };
                let end = pair(&tokens, &mut index, x, y, relative)?;
                push_quadratic(&mut points, x, y, control.0, control.1, end.0, end.1)?;
                x = end.0;
                y = end.1;
                last_quad_control = Some(control);
                last_cubic_control = None;
                command = Some(cmd);
            }
            'A' => {
                let rx = number(&tokens, &mut index)?;
                let ry = number(&tokens, &mut index)?;
                let rotation = number(&tokens, &mut index)?;
                let large_arc = arc_flag(&tokens, &mut index)?;
                let sweep = arc_flag(&tokens, &mut index)?;
                let end = pair(&tokens, &mut index, x, y, relative)?;
                push_arc(
                    &mut points,
                    (x, y),
                    (rx, ry),
                    rotation,
                    (large_arc, sweep),
                    end,
                )?;
                x = end.0;
                y = end.1;
                last_cubic_control = None;
                last_quad_control = None;
                command = Some(cmd);
            }
            _ => return Err(format!("SVG path command {upper} is unsupported")),
        }
    }
    if points.is_empty() {
        return Ok(last_moveto.map(|(mx, my)| SvgRect {
            x: mx,
            y: my,
            width: 0.0,
            height: 0.0,
        }));
    }
    let min_x = points
        .iter()
        .map(|point| point.0)
        .reduce(f64::min)
        .unwrap_or(0.0);
    let max_x = points
        .iter()
        .map(|point| point.0)
        .reduce(f64::max)
        .unwrap_or(0.0);
    let min_y = points
        .iter()
        .map(|point| point.1)
        .reduce(f64::min)
        .unwrap_or(0.0);
    let max_y = points
        .iter()
        .map(|point| point.1)
        .reduce(f64::max)
        .unwrap_or(0.0);
    let out = SvgRect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    };
    if !out.finite() {
        return Err("SVG path bounding box is not finite".to_owned());
    }
    Ok(Some(out))
}

/// SVG 2 geometry properties (`x`, `y`, `width`, `height`, `cx`, `cy`, `r`, `rx`, `ry`, `d`)
/// are CSS properties whose presentation attribute is only the lowest-precedence author
/// input. The attribute value is used only when every cascade decision recorded for the
/// property on this element is that same presentation declaration; an author rule, a style
/// attribute, an unresolved override or a conditional winner leaves the geometry unproven.
fn svg_geometry_from_attribute(element: &sm::Element, css_property: &str) -> Result<(), String> {
    let presentation_text =
        svg_prop_checked(element, css_property)?.map(|raw| format!("{css_property}:{raw};"));
    let is_presentation = |syntax: sm::StyleSyntax, text: &str| {
        syntax == sm::StyleSyntax::Inline && presentation_text.as_deref() == Some(text)
    };
    let modeled = match css_property {
        "width" => Some(sm::StyleProperty::Width),
        "height" => Some(sm::StyleProperty::Height),
        _ => None,
    };
    let modeled_ok = modeled.is_none_or(|property| {
        element
            .style
            .iter()
            .filter(|declaration| declaration.property == property)
            .all(|declaration| {
                declaration.when.is_none()
                    && is_presentation(declaration.from.syntax, &declaration.from.text)
            })
    });
    let unmodeled_ok = element
        .unmodeled_style
        .iter()
        .filter(|entry| entry.css_property == css_property)
        .all(|entry| is_presentation(entry.syntax, &entry.text));
    let unresolved_ok = element
        .unresolved_style
        .iter()
        .filter(|entry| entry.css_property.as_deref() == Some(css_property))
        .all(|entry| is_presentation(entry.syntax, &entry.text));
    if modeled_ok && unmodeled_ok && unresolved_ok {
        Ok(())
    } else {
        Err(format!(
            "SVG geometry property {css_property} is decided by CSS, not its attribute"
        ))
    }
}

fn svg_geometry_length(
    element: &sm::Element,
    name: &str,
    fallback: f64,
    axis: SvgLengthAxis,
    viewport: Option<SvgViewport>,
) -> Result<f64, String> {
    svg_geometry_from_attribute(element, name)?;
    svg_length_prop(element, name, fallback, axis, viewport)
}

fn svg_non_negative(value: f64, name: &str) -> Result<f64, String> {
    if value < 0.0 {
        Err(format!("SVG {name} is negative (an error value)"))
    } else {
        Ok(value)
    }
}

fn svg_ellipse_radius(
    element: &sm::Element,
    name: &str,
    axis: SvgLengthAxis,
    viewport: Option<SvgViewport>,
) -> Result<Option<f64>, String> {
    svg_geometry_from_attribute(element, name)?;
    let Some(raw) = svg_prop_checked(element, name)? else {
        return Ok(None);
    };
    if raw.trim().eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let value = parse_svg_length(&raw, name, axis, viewport)?;
    svg_non_negative(value, name).map(Some)
}

/// Nested `<svg>` viewport matrix (from its inner user space to its parent's user space,
/// including its own `transform`, `x`/`y` offset, and `viewBox`/`preserveAspectRatio`) and
/// the inner `SvgViewport` coordinate-system size seen by its descendants.
fn nested_svg_viewport(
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

fn svg_primitive_bbox(
    element: &sm::Element,
    viewport: Option<SvgViewport>,
) -> Result<Option<SvgRect>, String> {
    let tag = element.tag.to_ascii_lowercase();
    match tag.as_str() {
        "rect" | "image" => {
            // `auto` (the initial value) is 0 for a rect but the image's natural size for an
            // image (SVG 2 §8.12), which this proof does not load.
            if tag == "image"
                && (svg_prop_checked(element, "width")?.is_none()
                    || svg_prop_checked(element, "height")?.is_none())
            {
                return Err("SVG image auto size is not proven".to_owned());
            }
            let width = svg_non_negative(
                svg_geometry_length(element, "width", 0.0, SvgLengthAxis::Horizontal, viewport)?,
                "width",
            )?;
            let height = svg_non_negative(
                svg_geometry_length(element, "height", 0.0, SvgLengthAxis::Vertical, viewport)?,
                "height",
            )?;
            let x = svg_geometry_length(element, "x", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let y = svg_geometry_length(element, "y", 0.0, SvgLengthAxis::Vertical, viewport)?;
            // SVG 2 §10.2 / §12.2: a zero width or height disables rendering of the element.
            if width == 0.0 || height == 0.0 {
                return Ok(None);
            }
            Ok(Some(SvgRect {
                x,
                y,
                width,
                height,
            }))
        }
        "circle" => {
            let radius = svg_non_negative(
                svg_geometry_length(element, "r", 0.0, SvgLengthAxis::Diagonal, viewport)?,
                "r",
            )?;
            let cx = svg_geometry_length(element, "cx", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let cy = svg_geometry_length(element, "cy", 0.0, SvgLengthAxis::Vertical, viewport)?;
            // SVG 2 §10.3: a radius of zero disables rendering of the circle.
            if radius == 0.0 {
                return Ok(None);
            }
            Ok(Some(SvgRect {
                x: cx - radius,
                y: cy - radius,
                width: radius * 2.0,
                height: radius * 2.0,
            }))
        }
        "ellipse" => {
            // SVG 2 §10.4: an `auto` (or omitted) radius uses the used value of the other
            // radius; if both are `auto`, both used values are 0 and rendering is disabled.
            let rx_opt = svg_ellipse_radius(element, "rx", SvgLengthAxis::Horizontal, viewport)?;
            let ry_opt = svg_ellipse_radius(element, "ry", SvgLengthAxis::Vertical, viewport)?;
            let cx = svg_geometry_length(element, "cx", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let cy = svg_geometry_length(element, "cy", 0.0, SvgLengthAxis::Vertical, viewport)?;
            let (rx, ry) = match (rx_opt, ry_opt) {
                (Some(rx), Some(ry)) => (rx, ry),
                (Some(rx), None) => (rx, rx),
                (None, Some(ry)) => (ry, ry),
                (None, None) => (0.0, 0.0),
            };
            if rx == 0.0 || ry == 0.0 {
                return Ok(None);
            }
            Ok(Some(SvgRect {
                x: cx - rx,
                y: cy - ry,
                width: rx * 2.0,
                height: ry * 2.0,
            }))
        }
        "line" => {
            let x1 = svg_length_prop(element, "x1", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let y1 = svg_length_prop(element, "y1", 0.0, SvgLengthAxis::Vertical, viewport)?;
            let x2 = svg_length_prop(element, "x2", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let y2 = svg_length_prop(element, "y2", 0.0, SvgLengthAxis::Vertical, viewport)?;
            Ok(Some(SvgRect {
                x: x1.min(x2),
                y: y1.min(y2),
                width: (x2 - x1).abs(),
                height: (y2 - y1).abs(),
            }))
        }
        "polygon" | "polyline" => {
            let Some(points_text) = svg_prop_checked(element, "points")? else {
                return Ok(None);
            };
            let values = svg_numbers(&points_text)
                .ok_or_else(|| "SVG points are not a proven number list".to_owned())?;
            if values.len() % 2 != 0 {
                return Err("SVG points have an odd coordinate count".to_owned());
            }
            if values.is_empty() {
                return Ok(None);
            }
            let mut rect: Option<SvgRect> = None;
            for pair in values.as_chunks::<2>().0 {
                let point = SvgRect {
                    x: pair[0],
                    y: pair[1],
                    width: 0.0,
                    height: 0.0,
                };
                rect = Some(rect.map_or(point, |left| left.union(point)));
            }
            Ok(rect)
        }
        "path" => {
            svg_geometry_from_attribute(element, "d")?;
            let Some(data) = svg_prop_checked(element, "d")? else {
                return Ok(None);
            };
            svg_path_object_bbox(&data)
        }
        "use" => Err("SVG use shadow-tree geometry is not proven".to_owned()),
        "text" | "tspan" | "textpath" => Err("SVG text geometry is not proven".to_owned()),
        "foreignobject" => Err("SVG foreignObject geometry is not proven".to_owned()),
        "switch" => Err("SVG switch geometry is not proven".to_owned()),
        _ => Err(format!(
            "SVG element {} geometry is unsupported",
            element.tag
        )),
    }
}

/// SVG 2 §3.5 / §5.4 never-rendered elements (and their descendants) always produce an
/// empty `(0, 0, 0, 0)` client rectangle and never contribute to a container's bbox.
pub(super) fn svg_never_rendered(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "defs"
            | "title"
            | "desc"
            | "metadata"
            | "symbol"
            | "marker"
            | "pattern"
            | "clippath"
            | "mask"
            | "lineargradient"
            | "radialgradient"
            | "stop"
            | "filter"
            | "feblend"
            | "fecolormatrix"
            | "fecomponenttransfer"
            | "fecomposite"
            | "feconvolvematrix"
            | "fediffuselighting"
            | "fedisplacementmap"
            | "fedistantlight"
            | "fedropshadow"
            | "feflood"
            | "fefunca"
            | "fefuncb"
            | "fefuncg"
            | "fefuncr"
            | "fegaussianblur"
            | "feimage"
            | "femerge"
            | "femergenode"
            | "femorphology"
            | "feoffset"
            | "fepointlight"
            | "fespecularlighting"
            | "fespotlight"
            | "fetile"
            | "feturbulence"
            | "script"
            | "style"
            | "view"
            | "cursor"
            | "hatch"
            | "hatchpath"
            | "meshgradient"
            | "solidcolor"
            | "animate"
            | "animatemotion"
            | "animatetransform"
            | "mpath"
            | "set"
            | "discard"
    )
}

fn svg_container(tag: &str) -> bool {
    matches!(tag.to_ascii_lowercase().as_str(), "g" | "a" | "svg")
}

fn svg_element_display_none(element: &sm::Element) -> Result<bool, String> {
    if element.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Display && declaration.when.is_some()
    }) {
        return Err("SVG display is conditional".to_owned());
    }
    if element
        .unresolved_style
        .iter()
        .any(|entry| entry.css_property.as_deref() == Some("display"))
    {
        return Err("SVG display is unproven".to_owned());
    }
    let Some(declaration) = element
        .style
        .iter()
        .rfind(|declaration| declaration.property == sm::StyleProperty::Display)
    else {
        return Ok(false);
    };
    if let sm::StyleValue::Keyword { value } = &declaration.value {
        Ok(value.eq_ignore_ascii_case("none"))
    } else if let sm::StyleValue::Unresolved { reason, .. } = &declaration.value {
        Err(format!("SVG display is unproven ({reason})"))
    } else {
        Err("SVG display value is unsupported".to_owned())
    }
}

/// Object bounding box (`getBBox()`) of `element` in `element`'s own inner user coordinate
/// system (before `element`'s own `transform`, and for a nested `<svg>`, in its own inner
/// `viewBox` user space). Returns `Ok(None)` when the element renders no geometry (never-
/// rendered sources, `display: none`, zero-sized `rect`/`circle`/`ellipse`, empty `path`/
/// `polyline`/`polygon`, or empty containers), so it does not expand a parent container's
/// union.
fn svg_element_local_bbox(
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

fn svg_measurement_json(rect: SvgRect) -> Value {
    json!({
        "hidden": false,
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        // SVG attribute transforms are already part of this rect. Reporting the same visual
        // rect keeps the worker from treating a proven SVG transform as an unknown CSS transform.
        "visualStatus": "known",
        "visualX": rect.x,
        "visualY": rect.y,
        "visualWidth": rect.width,
        "visualHeight": rect.height,
    })
}

/// Answer one SVG-content `getBoundingClientRect()` from the proven CSS box of its outermost
/// inline `<svg>` viewport, composing the outer viewport `viewBox`/`preserveAspectRatio`,
/// any nested `<svg>` viewports, and all ancestor and element transforms into one 2D affine
/// CTM before transforming the target's local object bounding box.
pub(super) fn svg_measurement(
    ctx: &mut Context<'_>,
    id: &str,
    visuals: &BTreeMap<String, Option<VisualRect>>,
) -> Result<Option<Value>, String> {
    let Some(entry) = ctx.elements.get(id) else {
        return Err("element is not in the settled model".to_owned());
    };
    let entry_element = entry.element.clone();
    let entry_parent = entry.parent.clone();

    // 1. Never-rendered SVG elements (and any descendant of one) always return (0, 0, 0, 0).
    if svg_never_rendered(&entry_element.tag) {
        return Ok(Some(hidden_box_json()));
    }
    let mut scan = entry_parent.clone();
    while let Some(candidate) = scan {
        let Some(parent_entry) = ctx.elements.get(&candidate) else {
            break;
        };
        if svg_never_rendered(&parent_entry.element.tag) {
            return Ok(Some(hidden_box_json()));
        }
        scan = parent_entry.parent.clone();
    }

    // 2. Any element or ancestor with `display: none` returns (0, 0, 0, 0).
    if svg_element_display_none(&entry_element)? {
        return Ok(Some(hidden_box_json()));
    }
    let mut scan = entry_parent.clone();
    while let Some(candidate) = scan {
        let Some(parent_entry) = ctx.elements.get(&candidate) else {
            break;
        };
        if svg_element_display_none(parent_entry.element)? {
            return Ok(Some(hidden_box_json()));
        }
        scan = parent_entry.parent.clone();
    }

    // 3. Walk up to the outermost enclosing `<svg>` (the HTML CSS box where `inside_svg == false`),
    // collecting the inner SVG element chain `[..., parent, entry]` in bottom-up order.
    let mut chain: Vec<sm::Element> = vec![entry_element.clone()];
    let mut outer_svg_id: Option<String> = None;
    let mut current = entry_parent;
    while let Some(candidate) = current {
        let Some(parent_entry) = ctx.elements.get(&candidate) else {
            return Err("SVG ancestor is not in the settled model".to_owned());
        };
        if parent_entry.element.tag.eq_ignore_ascii_case("svg") && !parent_entry.inside_svg {
            outer_svg_id = Some(candidate);
            break;
        }
        match parent_entry.element.tag.to_ascii_lowercase().as_str() {
            "foreignobject" => {
                return Err("SVG foreignObject content geometry is not proven".to_owned());
            }
            "switch" => {
                return Err("SVG switch child visibility is not proven".to_owned());
            }
            "text" | "tspan" | "textpath" => {
                return Err("SVG text geometry is not proven".to_owned());
            }
            _ => {}
        }
        chain.push(parent_entry.element.clone());
        current = parent_entry.parent.clone();
    }
    let Some(viewport_id) = outer_svg_id else {
        return Err("SVG content has no SVG viewport".to_owned());
    };
    let Some(viewport_entry) = ctx.elements.get(&viewport_id) else {
        return Err("SVG viewport is not in the settled model".to_owned());
    };
    let viewport_element = viewport_entry.element.clone();

    // 4. Verify the outer `<svg>` CSS box, zoom, and visual transform.
    match ctx.proof(&viewport_id) {
        Proof::Hidden | Proof::NoBox => return Ok(Some(hidden_box_json())),
        Proof::Proven => {}
        Proof::Unproven(_) => return Err("the outer SVG viewport box is unproven".to_owned()),
    }
    let Some(viewport_box) = ctx.boxes.get(&viewport_id).copied() else {
        return Err("the outer SVG viewport was not laid out".to_owned());
    };
    let Some(zoom) = ctx.effective_zoom(&viewport_id) else {
        return Err("the outer SVG viewport zoom is unproven".to_owned());
    };
    let content_width = (viewport_box.width
        - viewport_box.border.left
        - viewport_box.border.right
        - viewport_box.padding.left
        - viewport_box.padding.right)
        .max(0.0);
    let content_height = (viewport_box.height
        - viewport_box.border.top
        - viewport_box.border.bottom
        - viewport_box.padding.top
        - viewport_box.padding.bottom)
        .max(0.0);
    let Some(visual) = visuals.get(&viewport_id).copied().flatten() else {
        return Err("the outer SVG viewport visual transform is unproven".to_owned());
    };
    let Some(world) = visual.matrix.map(SvgMatrix::from) else {
        return Err("the outer SVG viewport visual transform is unproven".to_owned());
    };
    let (outer_view, mut current_viewport) = match svg_view_box(&viewport_element)? {
        Some((_, _, vb_width, vb_height)) => (
            svg_viewport_matrix(&viewport_element, content_width, content_height)?,
            SvgViewport {
                width: vb_width,
                height: vb_height,
            },
        ),
        None => (
            SvgMatrix::scale(zoom, zoom),
            SvgViewport {
                width: content_width / zoom,
                height: content_height / zoom,
            },
        ),
    };
    let mut ctm = world
        .multiply(SvgMatrix::translate(
            viewport_box.border.left + viewport_box.padding.left,
            viewport_box.border.top + viewport_box.padding.top,
        ))
        .multiply(outer_view);
    if !ctm.finite() {
        return Err("the outer SVG viewport transform is not finite".to_owned());
    }

    // 5. Compose transforms top-down from the outer `<svg>` to the target element.
    chain.reverse();
    for node in &chain {
        if node.tag.eq_ignore_ascii_case("svg") {
            let (nested_matrix, nested_viewport) =
                nested_svg_viewport(node, Some(current_viewport))?;
            ctm = ctm.multiply(nested_matrix);
            current_viewport = nested_viewport;
        } else {
            ctm = ctm.multiply(svg_transform_matrix(node)?);
        }
        if !ctm.finite() {
            return Err("SVG transform is not finite".to_owned());
        }
    }

    // 6. Compute the target's local object bounding box and transform it once through the CTM.
    let local = svg_element_local_bbox(&entry_element, Some(current_viewport), 0)?
        .unwrap_or_else(SvgRect::empty);
    let rect = ctm.transform_rect(local)?;
    Ok(Some(svg_measurement_json(rect)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout_reads::{
        indexing::measurement_elements_with_report,
        measurement_boxes,
        rects::{VisualMatrix, VisualRect},
    };
    use dui_layout::{BoxNode, BoxTree, LayoutFacts, NodeLayoutFacts, Size2};

    fn loc() -> sm::Location {
        sm::Location {
            file: "test".to_owned(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        }
    }

    fn lit(text: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(text.to_owned()),
        }
    }

    fn el(id: &str, tag: &str, attrs: &[(&str, &str)], children: Vec<sm::Node>) -> sm::Element {
        let mut props = BTreeMap::new();
        for (k, v) in attrs {
            props.insert((*k).to_owned(), lit(v));
        }
        sm::Element {
            prop_sources: Vec::new(),
            id: id.to_owned(),
            tag: tag.to_owned(),
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            props,
            class_evidence: None,
            style: Vec::new(),
            unmodeled_style: Vec::new(),
            unresolved_style: Vec::new(),
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children,
            shadow_root: None,
            location: loc(),
        }
    }

    fn with_xpath(mut element: sm::Element, path: &str) -> sm::Element {
        element
            .props
            .insert("data-dui-execution-xpath".to_owned(), lit(path));
        element
    }

    fn fact(display: &str) -> NodeLayoutFacts {
        NodeLayoutFacts {
            display: Some(display.to_owned()),
            ..NodeLayoutFacts::default()
        }
    }

    fn box_node(
        id: &str,
        tag: &str,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        children: Vec<BoxNode>,
    ) -> BoxNode {
        BoxNode {
            id: id.to_owned(),
            kind: "element".to_owned(),
            tag: Some(tag.to_owned()),
            x,
            y,
            width,
            height,
            border: Default::default(),
            padding: Default::default(),
            scrollbar: Default::default(),
            unresolved: Vec::new(),
            block_ellipsis: None,
            inline_ellipses: Vec::new(),
            inline_fragments: Vec::new(),
            collapsed_borders: None,
            decoration_area: None,
            image_view_box: None,
            block_fragments: Vec::new(),
            contains_positioned: Default::default(),
            scroll_offset: None,
            scroll_shift: None,
            placement_hidden: false,
            popover_arrow: None,
            pixel_snapped: false,
            scroll_indicators: None,
            gaps: Vec::new(),
            text_lines: Vec::new(),
            children,
            transform: None,
        }
    }

    fn visual_matrix(x: f64, y: f64, width: f64, height: f64, matrix: VisualMatrix) -> VisualRect {
        VisualRect {
            x,
            y,
            width,
            height,
            matrix: Some(matrix),
        }
    }

    fn run_svg_fixture(
        mut svg: sm::Element,
        svg_pos: (f64, f64),
        svg_size: (f64, f64),
        visual: Option<VisualRect>,
    ) -> (serde_json::Map<String, Value>, Vec<Value>) {
        svg.props
            .insert("data-dui-execution-xpath".to_owned(), lit("/svg[1]"));
        let root = sm::Node::Element(el("root", "div", &[], vec![sm::Node::Element(svg)]));
        let svg_box = box_node(
            "svg",
            "svg",
            svg_pos.0,
            svg_pos.1,
            svg_size.0,
            svg_size.1,
            Vec::new(),
        );
        let tree = BoxTree {
            component: "root".to_owned(),
            viewport: Size2 {
                width: 800.0,
                height: 600.0,
            },
            root: box_node("root", "div", 0.0, 0.0, 800.0, 600.0, vec![svg_box]),
        };
        let facts = LayoutFacts::from([
            ("root".to_owned(), fact("block")),
            ("svg".to_owned(), fact("inline-block")),
        ]);
        let visuals = BTreeMap::from([("svg".to_owned(), visual)]);
        measurement_boxes(
            measurement_elements_with_report(&root, None, None, None),
            &tree,
            &facts,
            &visuals,
            true,
            None,
            &Default::default(),
        )
    }

    fn assert_rect_close(box_json: &Value, expected: (f64, f64, f64, f64), label: &str) {
        let actual = (
            box_json.get("x").and_then(Value::as_f64).expect("x"),
            box_json.get("y").and_then(Value::as_f64).expect("y"),
            box_json
                .get("width")
                .and_then(Value::as_f64)
                .expect("width"),
            box_json
                .get("height")
                .and_then(Value::as_f64)
                .expect("height"),
        );
        for (a, e) in [
            (actual.0, expected.0),
            (actual.1, expected.1),
            (actual.2, expected.2),
            (actual.3, expected.3),
        ] {
            assert!(
                (a - e).abs() < 0.001,
                "{label}: actual {actual:?}, expected {expected:?}"
            );
        }
    }

    #[test]
    fn svg_all_primitives_and_transforms_match_chrome() {
        // Matches live Chromium probe 1/2/3/4/5/8 values to 4 decimal places.
        let rect_rot = with_xpath(
            el(
                "r-rot",
                "rect",
                &[
                    ("x", "10"),
                    ("y", "20"),
                    ("width", "30"),
                    ("height", "40"),
                    ("transform", "rotate(45 25 40)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/rect[1]",
        );
        let rect_skewx = with_xpath(
            el(
                "r-skewx",
                "rect",
                &[
                    ("x", "10"),
                    ("y", "20"),
                    ("width", "30"),
                    ("height", "40"),
                    ("transform", "skewX(30)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/rect[2]",
        );
        let rect_skewy = with_xpath(
            el(
                "r-skewy",
                "rect",
                &[
                    ("x", "10"),
                    ("y", "20"),
                    ("width", "30"),
                    ("height", "40"),
                    ("transform", "skewY(30)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/rect[3]",
        );
        let rect_matrix = with_xpath(
            el(
                "r-mat",
                "rect",
                &[
                    ("x", "0"),
                    ("y", "0"),
                    ("width", "10"),
                    ("height", "20"),
                    ("transform", "matrix(1, 0.5, -0.5, 1, 10, 20)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/rect[4]",
        );
        let ellipse_auto = with_xpath(
            el(
                "ell-auto",
                "ellipse",
                &[("cx", "50"), ("cy", "50"), ("rx", "10")],
                Vec::new(),
            ),
            "/svg[1]/ellipse[1]",
        );
        let line = with_xpath(
            el(
                "ln",
                "line",
                &[("x1", "10"), ("y1", "20"), ("x2", "50"), ("y2", "60")],
                Vec::new(),
            ),
            "/svg[1]/line[1]",
        );
        let polyline = with_xpath(
            el(
                "pl",
                "polyline",
                &[("points", "0,0 10,20 30,5")],
                Vec::new(),
            ),
            "/svg[1]/polyline[1]",
        );
        let polygon = with_xpath(
            el(
                "pg",
                "polygon",
                &[("points", "5 5, 25 5, 15 35")],
                Vec::new(),
            ),
            "/svg[1]/polygon[1]",
        );
        let path_quad_rel = with_xpath(
            el(
                "pq",
                "path",
                &[("d", "M0 0 Q50 100 100 0 t100 0 h-20 v10 z")],
                Vec::new(),
            ),
            "/svg[1]/path[1]",
        );
        let path_arc_large = with_xpath(
            el(
                "pa",
                "path",
                &[("d", "M50 50 A30 20 45 1 0 80 60")],
                Vec::new(),
            ),
            "/svg[1]/path[2]",
        );
        let circle_rot = with_xpath(
            el(
                "c-rot",
                "circle",
                &[
                    ("cx", "50"),
                    ("cy", "50"),
                    ("r", "10"),
                    ("transform", "rotate(45 50 50)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/circle[1]",
        );
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "200"),
                ("height", "200"),
                ("viewBox", "0 0 200 200"),
            ],
            vec![
                sm::Node::Element(rect_rot),
                sm::Node::Element(rect_skewx),
                sm::Node::Element(rect_skewy),
                sm::Node::Element(rect_matrix),
                sm::Node::Element(ellipse_auto),
                sm::Node::Element(line),
                sm::Node::Element(polyline),
                sm::Node::Element(polygon),
                sm::Node::Element(path_quad_rel),
                sm::Node::Element(path_arc_large),
                sm::Node::Element(circle_rot),
            ],
        );
        let vis = visual_matrix(
            20.0,
            30.0,
            200.0,
            200.0,
            VisualMatrix {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                e: 20.0,
                f: 30.0,
            },
        );
        let (boxes, unresolved) = run_svg_fixture(svg, (20.0, 30.0), (200.0, 200.0), Some(vis));
        assert!(unresolved.is_empty(), "{unresolved:?}");
        assert_rect_close(
            &boxes["/svg[1]/rect[1]"],
            (20.2513, 45.2513, 49.4975, 49.4975),
            "rect_rot",
        );
        assert_rect_close(
            &boxes["/svg[1]/rect[2]"],
            (41.5470, 50.0, 53.0940, 40.0),
            "rect_skewx",
        );
        assert_rect_close(
            &boxes["/svg[1]/rect[3]"],
            (30.0, 55.7735, 30.0, 57.3205),
            "rect_skewy",
        );
        assert_rect_close(
            &boxes["/svg[1]/rect[4]"],
            (20.0, 50.0, 20.0, 25.0),
            "rect_matrix",
        );
        assert_rect_close(
            &boxes["/svg[1]/ellipse[1]"],
            (60.0, 70.0, 20.0, 20.0),
            "ellipse_auto",
        );
        assert_rect_close(&boxes["/svg[1]/line[1]"], (30.0, 50.0, 40.0, 40.0), "line");
        assert_rect_close(
            &boxes["/svg[1]/polyline[1]"],
            (20.0, 30.0, 30.0, 20.0),
            "polyline",
        );
        assert_rect_close(
            &boxes["/svg[1]/polygon[1]"],
            (25.0, 35.0, 20.0, 30.0),
            "polygon",
        );
        assert_rect_close(
            &boxes["/svg[1]/path[1]"],
            (20.0, -20.0, 200.0, 100.0),
            "path_quad_rel",
        );
        assert_rect_close(
            &boxes["/svg[1]/path[2]"],
            (60.6475, 80.0, 50.9902, 49.9195),
            "path_arc_large",
        );
        assert_rect_close(
            &boxes["/svg[1]/circle[1]"],
            (55.8579, 65.8579, 28.2843, 28.2843),
            "circle_rot",
        );
    }

    #[test]
    fn svg_nested_rotations_compose_ctm_before_transforming_bbox() {
        // Matches Chrome probe 3: rotating a group (30deg) and its rect child (45deg)
        // must compose into rotate(75deg) for the rect instead of double-AABB-inflating.
        let inner = with_xpath(
            el(
                "r",
                "rect",
                &[
                    ("x", "0"),
                    ("y", "0"),
                    ("width", "20"),
                    ("height", "10"),
                    ("transform", "rotate(45)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/g[1]/rect[1]",
        );
        let group = with_xpath(
            el(
                "g",
                "g",
                &[("transform", "rotate(30)")],
                vec![sm::Node::Element(inner)],
            ),
            "/svg[1]/g[1]",
        );
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "200"),
                ("height", "200"),
                ("viewBox", "0 0 200 200"),
            ],
            vec![sm::Node::Element(group)],
        );
        let vis = visual_matrix(
            20.0,
            30.0,
            200.0,
            200.0,
            VisualMatrix {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                e: 20.0,
                f: 30.0,
            },
        );
        let (boxes, unresolved) = run_svg_fixture(svg, (20.0, 30.0), (200.0, 200.0), Some(vis));
        assert!(unresolved.is_empty(), "{unresolved:?}");
        assert_rect_close(
            &boxes["/svg[1]/g[1]/rect[1]"],
            (10.3407, 30.0, 14.8356, 21.9067),
            "rect_composed_rot",
        );
        assert_rect_close(
            &boxes["/svg[1]/g[1]"],
            (3.2697, 26.4645, 28.9778, 28.9778),
            "group_rot",
        );
    }

    #[test]
    fn svg_nested_viewports_and_percentages_match_chrome() {
        // Matches Chrome probe 4: nested <svg> with x/y/width/height/viewBox/transform
        // and percentage lengths resolved against the nearest SVG viewport.
        let nested_rect = with_xpath(
            el(
                "nr",
                "rect",
                &[("x", "5"), ("y", "5"), ("width", "10"), ("height", "10")],
                Vec::new(),
            ),
            "/svg[1]/svg[1]/rect[1]",
        );
        let nested_svg = with_xpath(
            el(
                "nsvg",
                "svg",
                &[
                    ("x", "10"),
                    ("y", "20"),
                    ("width", "100"),
                    ("height", "80"),
                    ("viewBox", "0 0 50 40"),
                    ("transform", "rotate(30)"),
                ],
                vec![sm::Node::Element(nested_rect)],
            ),
            "/svg[1]/svg[1]",
        );
        let pct_circle = with_xpath(
            el(
                "pc",
                "circle",
                &[("cx", "20%"), ("cy", "40%"), ("r", "10%")],
                Vec::new(),
            ),
            "/svg[1]/circle[1]",
        );
        let nested_pct_rect = with_xpath(
            el(
                "npr",
                "rect",
                &[
                    ("x", "10%"),
                    ("y", "20%"),
                    ("width", "50%"),
                    ("height", "50%"),
                ],
                Vec::new(),
            ),
            "/svg[1]/svg[2]/rect[1]",
        );
        let nested_pct_svg = with_xpath(
            el(
                "npsvg",
                "svg",
                &[
                    ("x", "10%"),
                    ("y", "20%"),
                    ("width", "50%"),
                    ("height", "50%"),
                ],
                vec![sm::Node::Element(nested_pct_rect)],
            ),
            "/svg[1]/svg[2]",
        );
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "200"),
                ("height", "100"),
                ("viewBox", "0 0 100 50"),
            ],
            vec![
                sm::Node::Element(nested_svg),
                sm::Node::Element(pct_circle),
                sm::Node::Element(nested_pct_svg),
            ],
        );
        let vis = visual_matrix(
            300.0,
            0.0,
            200.0,
            100.0,
            VisualMatrix {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                e: 300.0,
                f: 0.0,
            },
        );
        let (boxes, unresolved) = run_svg_fixture(svg, (300.0, 0.0), (200.0, 100.0), Some(vis));
        assert!(unresolved.is_empty(), "{unresolved:?}");
        assert_rect_close(
            &boxes["/svg[1]/circle[1]"],
            (324.1886, 24.1886, 31.6228, 31.6228),
            "pct_circle",
        );
        assert_rect_close(
            &boxes["/svg[1]/svg[2]/rect[1]"],
            (330.0, 30.0, 50.0, 25.0),
            "nested_pct_rect",
        );
        assert_rect_close(
            &boxes["/svg[1]/svg[2]"],
            (330.0, 30.0, 50.0, 25.0),
            "nested_pct_svg",
        );
        // Nested rotated svg inside 2x outer viewport:
        // local (5,5,10,10) -> rotate(30)*T(10,20)*scale(2,2) -> (-7.6795, 35.9808, 27.3205, 27.3205)
        // -> outer scale(2,2) + T(300,0) -> (284.6410, 71.9615, 54.6410, 54.6410)
        assert_rect_close(
            &boxes["/svg[1]/svg[1]/rect[1]"],
            (284.6410, 71.9615, 54.6410, 54.6410),
            "nested_rot_rect",
        );
        assert_rect_close(
            &boxes["/svg[1]/svg[1]"],
            (284.6410, 71.9615, 54.6410, 54.6410),
            "nested_rot_svg",
        );
    }

    #[test]
    fn svg_zero_sized_shapes_and_display_none_do_not_render_or_expand_groups() {
        // Matches Chrome probes 2 & 4: zero width/height/radius shapes transform (0,0,0,0)
        // through their CTM and do not contribute to parent <g> unions; display:none children
        // answer (0,0,0,0) and do not contribute to parent <g>.
        let rect_w0 = with_xpath(
            el(
                "r0",
                "rect",
                &[
                    ("x", "10"),
                    ("y", "20"),
                    ("width", "0"),
                    ("height", "30"),
                    ("transform", "rotate(45 50 50)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/g[1]/rect[1]",
        );
        let circle_r0 = with_xpath(
            el(
                "c0",
                "circle",
                &[("cx", "50"), ("cy", "50"), ("r", "0")],
                Vec::new(),
            ),
            "/svg[1]/g[1]/circle[1]",
        );
        let mut hidden_rect = with_xpath(
            el(
                "rh",
                "rect",
                &[("x", "0"), ("y", "0"), ("width", "99"), ("height", "99")],
                Vec::new(),
            ),
            "/svg[1]/g[1]/rect[2]",
        );
        hidden_rect.style.push(sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::Display,
            value: sm::StyleValue::Keyword {
                value: "none".to_owned(),
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: "display:none;".to_owned(),
                location: loc(),
            },
        });
        let visible_rect = with_xpath(
            el(
                "rv",
                "rect",
                &[("x", "50"), ("y", "50"), ("width", "10"), ("height", "10")],
                Vec::new(),
            ),
            "/svg[1]/g[1]/rect[3]",
        );
        let group = with_xpath(
            el(
                "g",
                "g",
                &[],
                vec![
                    sm::Node::Element(rect_w0),
                    sm::Node::Element(circle_r0),
                    sm::Node::Element(hidden_rect),
                    sm::Node::Element(visible_rect),
                ],
            ),
            "/svg[1]/g[1]",
        );
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "200"),
                ("height", "200"),
                ("viewBox", "0 0 200 200"),
            ],
            vec![sm::Node::Element(group)],
        );
        let vis = visual_matrix(
            20.0,
            30.0,
            200.0,
            200.0,
            VisualMatrix {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                e: 20.0,
                f: 30.0,
            },
        );
        let (boxes, unresolved) = run_svg_fixture(svg, (20.0, 30.0), (200.0, 200.0), Some(vis));
        assert!(unresolved.is_empty(), "{unresolved:?}");
        assert_rect_close(
            &boxes["/svg[1]/g[1]/rect[1]"],
            (70.0, 9.2893, 0.0, 0.0),
            "rect_w0_rot",
        );
        assert_rect_close(
            &boxes["/svg[1]/g[1]/circle[1]"],
            (20.0, 30.0, 0.0, 0.0),
            "circle_r0",
        );
        assert_eq!(
            boxes["/svg[1]/g[1]/rect[2]"].get("hidden"),
            Some(&Value::Bool(true))
        );
        assert_rect_close(
            &boxes["/svg[1]/g[1]/rect[2]"],
            (0.0, 0.0, 0.0, 0.0),
            "hidden_rect",
        );
        assert_rect_close(
            &boxes["/svg[1]/g[1]"],
            (70.0, 80.0, 10.0, 10.0),
            "group_union",
        );
    }

    #[test]
    fn svg_never_rendered_elements_and_descendants_return_empty_zero_rect() {
        let defs_child = with_xpath(
            el(
                "dr",
                "rect",
                &[("width", "20"), ("height", "20")],
                Vec::new(),
            ),
            "/svg[1]/defs[1]/rect[1]",
        );
        let marker_child = with_xpath(
            el("mp", "path", &[("d", "M0 0 L10 5 L0 10 Z")], Vec::new()),
            "/svg[1]/marker[1]/path[1]",
        );
        let pattern_child = with_xpath(
            el(
                "pr",
                "rect",
                &[("width", "10"), ("height", "10")],
                Vec::new(),
            ),
            "/svg[1]/pattern[1]/rect[1]",
        );
        let filter_child = with_xpath(
            el(
                "fgb",
                "feGaussianBlur",
                &[("stdDeviation", "3")],
                Vec::new(),
            ),
            "/svg[1]/filter[1]/feGaussianBlur[1]",
        );
        let title = with_xpath(el("t", "title", &[], Vec::new()), "/svg[1]/title[1]");
        let defs = with_xpath(
            el("d", "defs", &[], vec![sm::Node::Element(defs_child)]),
            "/svg[1]/defs[1]",
        );
        let marker = with_xpath(
            el("m", "marker", &[], vec![sm::Node::Element(marker_child)]),
            "/svg[1]/marker[1]",
        );
        let pattern = with_xpath(
            el(
                "pat",
                "pattern",
                &[],
                vec![sm::Node::Element(pattern_child)],
            ),
            "/svg[1]/pattern[1]",
        );
        let filter = with_xpath(
            el("flt", "filter", &[], vec![sm::Node::Element(filter_child)]),
            "/svg[1]/filter[1]",
        );
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "100"),
                ("height", "100"),
                ("viewBox", "0 0 100 100"),
            ],
            vec![
                sm::Node::Element(title),
                sm::Node::Element(defs),
                sm::Node::Element(marker),
                sm::Node::Element(pattern),
                sm::Node::Element(filter),
            ],
        );
        let vis = visual_matrix(
            20.0,
            30.0,
            100.0,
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
        let (boxes, unresolved) = run_svg_fixture(svg, (20.0, 30.0), (100.0, 100.0), Some(vis));
        assert!(unresolved.is_empty(), "{unresolved:?}");
        for key in [
            "/svg[1]/title[1]",
            "/svg[1]/defs[1]",
            "/svg[1]/defs[1]/rect[1]",
            "/svg[1]/marker[1]",
            "/svg[1]/marker[1]/path[1]",
            "/svg[1]/pattern[1]",
            "/svg[1]/pattern[1]/rect[1]",
            "/svg[1]/filter[1]",
            "/svg[1]/filter[1]/feGaussianBlur[1]",
        ] {
            let entry = boxes.get(key).expect(key);
            assert_eq!(entry.get("hidden"), Some(&Value::Bool(true)), "{key}");
            assert_rect_close(entry, (0.0, 0.0, 0.0, 0.0), key);
        }
    }

    #[test]
    fn svg_unproven_elements_and_invalid_inputs_stay_unknown_with_reasons() {
        let text = with_xpath(
            el("txt", "text", &[("x", "10"), ("y", "20")], Vec::new()),
            "/svg[1]/text[1]",
        );
        let tspan = with_xpath(
            el("tsp", "tspan", &[], Vec::new()),
            "/svg[1]/text[1]/tspan[1]",
        );
        let mut text_with_span = text;
        text_with_span.children.push(sm::Node::Element(tspan));
        let use_el = with_xpath(
            el("u", "use", &[("href", "#a")], Vec::new()),
            "/svg[1]/use[1]",
        );
        let fo_div = with_xpath(
            el("fod", "div", &[], Vec::new()),
            "/svg[1]/foreignObject[1]/div[1]",
        );
        let foreign = with_xpath(
            el(
                "fo",
                "foreignObject",
                &[("width", "50"), ("height", "50")],
                vec![sm::Node::Element(fo_div)],
            ),
            "/svg[1]/foreignObject[1]",
        );
        let bad_path = with_xpath(
            el("bp", "path", &[("d", "L10 10")], Vec::new()),
            "/svg[1]/path[1]",
        );
        let mut css_transform_rect = with_xpath(
            el(
                "ctr",
                "rect",
                &[("width", "10"), ("height", "10")],
                Vec::new(),
            ),
            "/svg[1]/rect[1]",
        );
        css_transform_rect.style.push(sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::Transform,
            value: sm::StyleValue::Unresolved {
                text: "rotate3d(1,1,1,45deg)".to_owned(),
                reason: "3d transform".to_owned(),
                refinement: None,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: "transform: rotate3d(1,1,1,45deg)".to_owned(),
                location: loc(),
            },
        });
        let mut indep_transform_rect = with_xpath(
            el(
                "itr",
                "rect",
                &[
                    ("width", "10"),
                    ("height", "10"),
                    ("transform", "translate(5 5)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/rect[2]",
        );
        indep_transform_rect
            .unmodeled_style
            .push(sm::UnmodeledStyle {
                substituted_value: None,
                css_property: "translate".to_owned(),
                syntax: sm::StyleSyntax::Inline,
                text: "translate: 10px 20px;".to_owned(),
                affects_paint: true,
                affects_layout: false,
                location: loc(),
            });
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "100"),
                ("height", "100"),
                ("viewBox", "0 0 100 100"),
            ],
            vec![
                sm::Node::Element(text_with_span),
                sm::Node::Element(use_el),
                sm::Node::Element(foreign),
                sm::Node::Element(bad_path),
                sm::Node::Element(css_transform_rect),
                sm::Node::Element(indep_transform_rect),
            ],
        );
        let vis = visual_matrix(
            0.0,
            0.0,
            100.0,
            100.0,
            VisualMatrix {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                e: 0.0,
                f: 0.0,
            },
        );
        let (boxes, unresolved) = run_svg_fixture(svg, (0.0, 0.0), (100.0, 100.0), Some(vis));
        for expected_unknown in [
            "/svg[1]/text[1]",
            "/svg[1]/text[1]/tspan[1]",
            "/svg[1]/use[1]",
            "/svg[1]/foreignObject[1]",
            "/svg[1]/foreignObject[1]/div[1]",
            "/svg[1]/path[1]",
            "/svg[1]/rect[1]",
            "/svg[1]/rect[2]",
        ] {
            assert!(
                !boxes.contains_key(expected_unknown),
                "{expected_unknown} should be unknown"
            );
            let row = unresolved
                .iter()
                .find(|row| row.get("xpath").and_then(Value::as_str) == Some(expected_unknown))
                .unwrap_or_else(|| panic!("missing unresolved row for {expected_unknown}"));
            let reasons = row
                .get("reasons")
                .and_then(Value::as_array)
                .expect("reasons");
            assert!(!reasons.is_empty(), "{expected_unknown}");
        }

        // Unproven outer <svg> visual transform keeps SVG descendants unknown.
        let rect = with_xpath(
            el(
                "r",
                "rect",
                &[("width", "10"), ("height", "10")],
                Vec::new(),
            ),
            "/svg[1]/rect[1]",
        );
        let svg = el(
            "svg",
            "svg",
            &[
                ("width", "100"),
                ("height", "100"),
                ("viewBox", "0 0 100 100"),
            ],
            vec![sm::Node::Element(rect)],
        );
        let (boxes, unresolved) = run_svg_fixture(svg, (0.0, 0.0), (100.0, 100.0), None);
        assert!(!boxes.contains_key("/svg[1]/rect[1]"));
        assert!(
            unresolved
                .iter()
                .any(|row| row.get("xpath").and_then(Value::as_str) == Some("/svg[1]/rect[1]")),
            "{unresolved:?}"
        );
    }

    #[test]
    fn svg_path_bare_moveto_subpaths_match_chrome() {
        assert_eq!(
            svg_path_object_bbox("M10 10 M50 60 L70 80").expect("leading bare M"),
            Some(SvgRect {
                x: 50.0,
                y: 60.0,
                width: 20.0,
                height: 20.0,
            })
        );
        assert_eq!(
            svg_path_object_bbox("M10 10 L20 20 M90 90").expect("trailing bare M"),
            Some(SvgRect {
                x: 10.0,
                y: 10.0,
                width: 10.0,
                height: 10.0,
            })
        );
        assert_eq!(
            svg_path_object_bbox("M10 10 M90 90").expect("only bare M"),
            Some(SvgRect {
                x: 90.0,
                y: 90.0,
                width: 0.0,
                height: 0.0,
            })
        );
    }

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

    #[test]
    fn svg_border_padding_zoom_anchor_and_css_transform_override() {
        // Outer <svg> with border + padding + zoom=2 (no viewBox), an <a> container,
        // and CSS transform: none overriding an SVG transform attribute.
        let mut css_none_rect = with_xpath(
            el(
                "r-none",
                "rect",
                &[
                    ("x", "5"),
                    ("y", "10"),
                    ("width", "10"),
                    ("height", "20"),
                    ("transform", "translate(100 100)"),
                ],
                Vec::new(),
            ),
            "/svg[1]/a[1]/rect[1]",
        );
        css_none_rect.style.push(sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::Transform,
            value: sm::StyleValue::Keyword {
                value: "none".to_owned(),
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: "transform: none".to_owned(),
                location: loc(),
            },
        });
        let anchor = with_xpath(
            el("a", "a", &[], vec![sm::Node::Element(css_none_rect)]),
            "/svg[1]/a[1]",
        );
        let mut svg = el(
            "svg",
            "svg",
            &[("width", "100"), ("height", "100")],
            vec![sm::Node::Element(anchor)],
        );
        svg.props
            .insert("data-dui-execution-xpath".to_owned(), lit("/svg[1]"));
        let root = sm::Node::Element(el("root", "div", &[], vec![sm::Node::Element(svg)]));
        let mut svg_box = box_node("svg", "svg", 10.0, 20.0, 212.0, 212.0, Vec::new());
        svg_box.border.top = 2.0;
        svg_box.border.right = 2.0;
        svg_box.border.bottom = 2.0;
        svg_box.border.left = 2.0;
        svg_box.padding.top = 4.0;
        svg_box.padding.right = 4.0;
        svg_box.padding.bottom = 4.0;
        svg_box.padding.left = 4.0;
        let tree = BoxTree {
            component: "root".to_owned(),
            viewport: Size2 {
                width: 400.0,
                height: 400.0,
            },
            root: box_node("root", "div", 0.0, 0.0, 400.0, 400.0, vec![svg_box]),
        };
        let mut svg_fact = fact("inline-block");
        svg_fact.effective_zoom = Some(2.0);
        let facts = LayoutFacts::from([
            ("root".to_owned(), fact("block")),
            ("svg".to_owned(), svg_fact),
        ]);
        let visuals = BTreeMap::from([(
            "svg".to_owned(),
            Some(visual_matrix(
                10.0,
                20.0,
                212.0,
                212.0,
                VisualMatrix {
                    a: 1.0,
                    b: 0.0,
                    c: 0.0,
                    d: 1.0,
                    e: 10.0,
                    f: 20.0,
                },
            )),
        )]);
        let (boxes, unresolved) = measurement_boxes(
            measurement_elements_with_report(&root, None, None, None),
            &tree,
            &facts,
            &visuals,
            true,
            None,
            &Default::default(),
        );
        assert!(unresolved.is_empty(), "{unresolved:?}");
        // Content origin = (10 + 2 + 4, 20 + 2 + 4) = (16, 26); zoom = 2 ->
        // rect (5, 10, 10, 20) maps to (16 + 10, 26 + 20, 20, 40) = (26, 46, 20, 40).
        for key in ["/svg[1]/a[1]", "/svg[1]/a[1]/rect[1]"] {
            assert_rect_close(&boxes[key], (26.0, 46.0, 20.0, 40.0), key);
        }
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

    #[test]
    fn svg_never_rendered_covers_svg2_non_rendering_tags() {
        for tag in [
            "defs",
            "title",
            "desc",
            "metadata",
            "symbol",
            "marker",
            "pattern",
            "clipPath",
            "mask",
            "linearGradient",
            "radialGradient",
            "stop",
            "filter",
            "feGaussianBlur",
            "feOffset",
            "script",
            "style",
            "view",
            "animate",
            "animateTransform",
        ] {
            assert!(svg_never_rendered(tag), "{tag} should be never-rendered");
        }
        for rendered in [
            "svg", "g", "a", "rect", "circle", "ellipse", "line", "polyline", "polygon", "path",
            "image",
        ] {
            assert!(
                !svg_never_rendered(rendered),
                "{rendered} should be rendered"
            );
        }
    }
}
