//! Turns the short value form of a look table into model values.

use super::hsv::Hsv;
use super::table::{Amount, Factors, Linear, Values};
use crate::source_model::{
    LengthExpressionNode as Node, LengthUnit, RotateDegrees, RotateOperation, RoundStrategy,
    StyleProperty as P, StyleValue as V, TransformOperation, accepts_style_value,
};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) type Style = BTreeMap<P, V>;

/// What a value may refer to.
pub(super) trait Context {
    fn color(&self, token: &str) -> Result<String, String>;
    fn number(&self, name: &str) -> Result<f64, String>;
    fn author(&self, property: P) -> Option<V>;
    /// What the app says of the node that a repetition stands for.
    fn author_of_item(&self, property: P) -> Option<V>;
    fn text_unit(&self) -> LengthUnit;
}

pub(super) fn property(name: &str) -> Result<P, String> {
    serde_json::from_value(Value::String(name.to_owned()))
        .map_err(|_| format!("{name} is not a style property"))
}

fn length(value: f64, unit: LengthUnit) -> V {
    V::Length { value, unit }
}

/// Properties whose plain number is a count or a factor, not a length.
fn is_factor(property: P) -> bool {
    matches!(
        property,
        P::Opacity
            | P::WheelCurvature
            | P::WheelOffAxis
            | P::WheelCompactness
            | P::LensMagnification
            | P::Grow
            | P::Shrink
            | P::Order
            | P::ZIndex
            | P::FontWeight
            | P::CornerTopLeftShape
            | P::CornerTopRightShape
            | P::CornerBottomRightShape
            | P::CornerBottomLeftShape
            | P::AspectRatio
            | P::MaxLines
            | P::GridColumnStart
            | P::GridColumnEnd
            | P::GridColumnSpan
            | P::GridRowStart
            | P::GridRowEnd
            | P::GridRowSpan
            | P::FillOpacity
            | P::StrokeOpacity
    )
}

const BORDER_WIDTHS: [P; 4] = [
    P::BorderTopWidth,
    P::BorderRightWidth,
    P::BorderBottomWidth,
    P::BorderLeftWidth,
];
const BORDER_STYLES: [P; 4] = [
    P::BorderTopStyle,
    P::BorderRightStyle,
    P::BorderBottomStyle,
    P::BorderLeftStyle,
];

/// The properties one short name stands for, with their values.
fn longhands(name: &str, value: &Value) -> Result<Vec<(P, Value)>, String> {
    let same = |properties: &[P]| {
        properties
            .iter()
            .map(|property| (*property, value.clone()))
            .collect()
    };
    let sides = |properties: [P; 4]| match value {
        Value::Array(values) if values.len() == 4 => Ok(properties
            .into_iter()
            .zip(values.iter().cloned())
            .collect::<Vec<_>>()),
        Value::Array(_) => Err(format!("{name} needs four values")),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
            Ok(properties
                .into_iter()
                .map(|property| (property, value.clone()))
                .collect())
        }
    };
    Ok(match name {
        "padding" => sides([
            P::PaddingTop,
            P::PaddingEnd,
            P::PaddingBottom,
            P::PaddingStart,
        ])?,
        "margin" => sides([P::MarginTop, P::MarginEnd, P::MarginBottom, P::MarginStart])?,
        "paddingX" => same(&[P::PaddingStart, P::PaddingEnd]),
        "paddingY" => same(&[P::PaddingTop, P::PaddingBottom]),
        "marginX" => same(&[P::MarginStart, P::MarginEnd]),
        "marginY" => same(&[P::MarginTop, P::MarginBottom]),
        "square" => same(&[P::Width, P::Height]),
        "inset" => {
            let mut all = sides([P::Top, P::Right, P::Bottom, P::Left])?;
            all.push((P::Position, Value::String("absolute".to_owned())));
            all
        }
        "overflow" => same(&[P::OverflowX, P::OverflowY]),
        // Always the longhands, so that a condition can change one side.
        "borderRadius" => sides([
            P::BorderTopLeftRadius,
            P::BorderTopRightRadius,
            P::BorderBottomRightRadius,
            P::BorderBottomLeftRadius,
        ])?,
        "border" => {
            let mut all = sides(BORDER_WIDTHS)?;
            all.extend(BORDER_STYLES.map(|side| (side, Value::String("solid".to_owned()))));
            all
        }
        "borderColor" => sides([
            P::BorderTopColor,
            P::BorderRightColor,
            P::BorderBottomColor,
            P::BorderLeftColor,
        ])?,
        "borderBottom" => vec![
            (P::BorderBottomWidth, value.clone()),
            (P::BorderBottomStyle, Value::String("solid".to_owned())),
        ],
        "borderTop" => vec![
            (P::BorderTopWidth, value.clone()),
            (P::BorderTopStyle, Value::String("solid".to_owned())),
        ],
        _ => vec![(property(name)?, value.clone())],
    })
}

pub(super) fn apply(
    style: &mut Style,
    values: &Values,
    context: &dyn Context,
) -> Result<(), String> {
    for (name, value) in values {
        for (property, value) in longhands(name, value)? {
            let value = convert(property, &value, context)?;
            if !accepts_style_value(property, &value) {
                return Err(format!("{name} does not accept {value:?}"));
            }
            style.insert(property, value);
        }
    }
    Ok(())
}

fn convert(property: P, value: &Value, context: &dyn Context) -> Result<V, String> {
    match value {
        Value::Number(number) => {
            let number = number.as_f64().ok_or("a number is out of range")?;
            Ok(if is_factor(property) {
                V::Number { value: number }
            } else if matches!(property, P::FontSize | P::LineHeight | P::LetterSpacing) {
                length(number, context.text_unit())
            } else {
                length(number, LengthUnit::Dp)
            })
        }
        Value::String(text) => text_value(property, text, context),
        Value::Object(object) if object.contains_key("author") => {
            let author = object
                .get("author")
                .and_then(Value::as_str)
                .ok_or("author names a property")?;
            // `"author": "item:rowDividerColor"`: what the app gives the node of a repeated slot.
            let said = match author.strip_prefix("item:") {
                Some(name) => context.author_of_item(self::property(name)?),
                None => context.author(self::property(author)?),
            };
            match said {
                // `"as": "hue"`: the brightest color of the hue of the app's color.
                Some(V::Color { value, .. })
                    if object.get("as").is_some_and(|form| form == "hue") =>
                {
                    Ok(V::Color {
                        value: Hsv::of(&color(&value, context)?).pure(),
                        css: None,
                    })
                }
                // `"opacity": 0.26`: the app's color as thin as the look paints that part.
                Some(V::Color { value, .. }) if object.contains_key("opacity") => {
                    let share = object.get("opacity").and_then(Value::as_f64);
                    let share = share.ok_or("opacity needs a number")?;
                    Ok(V::Color {
                        value: color(&format!("{value}/{share}"), context)?,
                        css: None,
                    })
                }
                Some(value) if accepts_style_value(property, &value) => Ok(value),
                Some(_) | None => convert(
                    property,
                    object.get("else").ok_or("author needs else")?,
                    context,
                ),
            }
        }
        Value::Object(object) if property == P::Transform && object.contains_key("rotate") => {
            let turn: Amount = object
                .get("rotate")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|error| error.to_string())?
                .ok_or("rotate needs degrees")?;
            Ok(V::Transforms {
                operations: vec![TransformOperation::Rotate(RotateOperation {
                    rotate: RotateDegrees {
                        degrees: rounded(amount(&turn, context)?),
                    },
                })],
            })
        }
        Value::Object(object)
            if ["times", "percent"]
                .iter()
                .any(|key| object.contains_key(*key)) =>
        {
            let linear: Linear =
                serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
            linear_value(property, &linear, context)
        }
        Value::Object(_) => {
            let mut value = value.clone();
            substitute(&mut value, context)?;
            serde_json::from_value(value).map_err(|error| format!("{property:?}: {error}"))
        }
        Value::Null | Value::Bool(_) | Value::Array(_) => {
            Err(format!("{property:?} has no such value"))
        }
    }
}

/// A list of words with the colors of its tokens in place. A comma, or the mark that ends a
/// quoted text, may follow a word.
fn words(text: &str, context: &dyn Context) -> Result<String, String> {
    let words: Result<Vec<_>, String> = text
        .split(' ')
        .map(|word| {
            let name = word.trim_end_matches([',', '"']);
            if !name.starts_with('$') {
                return Ok(word.to_owned());
            }
            let end = word.strip_prefix(name).unwrap_or_default();
            Ok(format!("{}{end}", color(name, context)?))
        })
        .collect();
    Ok(words?.join(" "))
}

fn text_value(property: P, text: &str, context: &dyn Context) -> Result<V, String> {
    if matches!(property, P::BoxShadow | P::SurfaceReflection) {
        return Ok(V::Keyword {
            value: words(text, context)?,
        });
    }
    // The thumb, then the track.
    if property == P::ScrollbarColor
        && let Some((thumb, track)) = text.split_once(' ')
    {
        return Ok(V::ScrollbarColor {
            thumb: color(thumb, context)?,
            thumb_css: None,
            track: color(track, context)?,
            track_css: None,
        });
    }
    if text.starts_with(['$', '#']) {
        return Ok(V::Color {
            value: color(text, context)?,
            css: None,
        });
    }
    for (suffix, unit) in [
        ("%", LengthUnit::Percent),
        ("dp", LengthUnit::Dp),
        ("em", LengthUnit::Em),
        ("lh", LengthUnit::Lh),
    ] {
        if let Some(number) = text.strip_suffix(suffix).and_then(|n| n.parse().ok()) {
            return Ok(length(number, unit));
        }
    }
    Ok(V::Keyword {
        value: text.to_owned(),
    })
}

fn linear_value(property: P, linear: &Linear, context: &dyn Context) -> Result<V, String> {
    let times = times(linear, context)?;
    let fixed = times * linear.dp.or(linear.by).unwrap_or(0.0) + plus(linear, context)?;
    if let Some(percent) = linear.percent.filter(|_| linear.floor) {
        return Ok(whole_points(times * percent, fixed));
    }
    if let Some(percent) = linear.percent {
        let percent = rounded(times * percent);
        let margin = linear.inside.as_deref();
        let margin = margin.map_or(Ok(0.0), |margin| amount(margin, context))?;
        return Ok(if margin != 0.0 {
            sum(inside(percent, margin), fixed)
        } else if fixed != 0.0 {
            sum(dimension(percent, LengthUnit::Percent), fixed)
        } else {
            length(percent, LengthUnit::Percent)
        });
    }
    let value = rounded(line(times, linear, context)?);
    let value = if linear.floor { value.floor() } else { value };
    Ok(if is_factor(property) {
        V::Number { value }
    } else {
        length(value, LengthUnit::Dp)
    })
}

fn dimension(value: f64, unit: LengthUnit) -> Node {
    Node::Dimension { value, unit }
}

/// A length that the layout calculates, and a fixed one after it.
fn sum(first: Node, fixed: f64) -> V {
    let fixed = dimension(rounded(fixed), LengthUnit::Dp);
    V::LengthExpression {
        expression: Node::Sum {
            terms: vec![first, fixed],
        },
    }
}

/// A share of the parent that stays this far from both of its ends.
fn inside(percent: f64, margin: f64) -> Node {
    let end = Node::Sum {
        terms: vec![
            dimension(100.0, LengthUnit::Percent),
            dimension(-margin, LengthUnit::Dp),
        ],
    };
    Node::Clamp {
        min: Box::new(dimension(margin, LengthUnit::Dp)),
        preferred: Box::new(dimension(percent, LengthUnit::Percent)),
        max: Box::new(end),
    }
}

/// A share of the parent and a fixed length, rounded down to whole points. Both keep all their
/// digits, so that rounding does not lose a point to a rounded share.
fn whole_points(percent: f64, fixed: f64) -> V {
    let share = dimension(percent, LengthUnit::Percent);
    let value = if fixed == 0.0 {
        share
    } else {
        Node::Sum {
            terms: vec![share, dimension(fixed, LengthUnit::Dp)],
        }
    };
    V::LengthExpression {
        expression: Node::Round {
            strategy: RoundStrategy::Down,
            value: Box::new(value),
            step: Box::new(dimension(1.0, LengthUnit::Dp)),
        },
    }
}

/// The number a length grows with: all that it names multiplied, or one when it names none.
fn times(linear: &Linear, context: &dyn Context) -> Result<f64, String> {
    let names = linear.times.as_ref().map_or(&[][..], Factors::names);
    names.iter().map(|name| context.number(name)).product()
}

/// The length or number at the start of the line of a [`Linear`]: zero when it names none.
fn plus(linear: &Linear, context: &dyn Context) -> Result<f64, String> {
    linear
        .plus
        .as_deref()
        .map_or(Ok(0.0), |start| amount(start, context))
}

/// `times × by + plus`, where `by` is one unless written.
fn line(times: f64, linear: &Linear, context: &dyn Context) -> Result<f64, String> {
    let value = times * linear.by.or(linear.dp).unwrap_or(1.0) + plus(linear, context)?;
    Ok(value
        .min(linear.most.unwrap_or(f64::INFINITY))
        .max(linear.least.unwrap_or(f64::NEG_INFINITY)))
}

/// A number of a look, with those of the control in it.
pub(super) fn amount(amount: &Amount, context: &dyn Context) -> Result<f64, String> {
    match amount {
        Amount::Fixed(value) => Ok(*value),
        Amount::Linear(linear) => line(times(linear, context)?, linear, context),
    }
}

pub(super) fn rounded(value: f64) -> f64 {
    let value = (value * 10_000.0).round() / 10_000.0;
    if value == 0.0 { 0.0 } else { value }
}

/// The channels of `#rrggbb` or `#rrggbbaa`, which [`color`] has checked.
pub(super) fn channels(hex: &str) -> [f64; 4] {
    let digit = |at: usize| {
        hex.get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .map_or(255.0, f64::from)
    };
    [digit(1), digit(3), digit(5), digit(7)]
}

/// `top` laid over `under`.
fn over(top: &str, under: &str) -> String {
    let ([tr, tg, tb, ta], [ur, ug, ub, ua]) = (channels(top), channels(under));
    let (top_alpha, under_alpha) = (ta / 255.0, ua / 255.0);
    let alpha = top_alpha + under_alpha * (1.0 - top_alpha);
    let mix = |t: f64, u: f64| {
        if alpha == 0.0 {
            0
        } else {
            ((t * top_alpha + u * under_alpha * (1.0 - top_alpha)) / alpha).round() as u8
        }
    };
    let rgb = format!("#{:02x}{:02x}{:02x}", mix(tr, ur), mix(tg, ug), mix(tb, ub));
    let alpha = (alpha * 255.0).round() as u8;
    if alpha == 255 {
        rgb
    } else {
        format!("{rgb}{alpha:02x}")
    }
}

/// Colour tokens, and numbers that follow one of the control's, inside a complete model value,
/// such as the stops of a gradient.
fn substitute(value: &mut Value, context: &dyn Context) -> Result<(), String> {
    if value.get("times").is_some() {
        let linear: Linear = serde_json::from_value(value.take()).map_err(|e| e.to_string())?;
        *value = rounded(line(times(&linear, context)?, &linear, context)?).into();
        return Ok(());
    }
    match value {
        Value::String(text) if text.starts_with('$') => *text = color(text, context)?,
        Value::Array(items) => {
            for item in items {
                substitute(item, context)?;
            }
        }
        Value::Object(fields) => {
            for field in fields.values_mut() {
                substitute(field, context)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}

/// `#rrggbb`, `#rrggbbaa`, `$token`, each with an optional `/opacity`, or `top over under`:
/// the first color laid over the second (source over, as Flutter `Color.alphaBlend` and
/// Compose `compositeOver` blend them). `/opaque` drops the opacity that the color has,
/// and may stand before a new one.
pub(super) fn color(text: &str, context: &dyn Context) -> Result<String, String> {
    if let Some((top, under)) = text.split_once(" over ") {
        return Ok(over(&color(top, context)?, &color(under, context)?));
    }
    if let Some(base) = text.strip_suffix("/opaque") {
        let mut base = color(base, context)?;
        base.truncate("#rrggbb".len());
        return Ok(base);
    }
    let (base, opacity) = match text.rsplit_once('/') {
        Some((base, opacity)) => (
            base,
            Some(
                opacity
                    .parse::<f64>()
                    .ok()
                    .filter(|value| (0.0..=1.0).contains(value))
                    .ok_or_else(|| format!("{text} has no opacity"))?,
            ),
        ),
        None => (text, None),
    };
    let base = match base.strip_prefix('$') {
        Some(_) if base.contains('/') => color(base, context)?,
        Some(token) => context.color(token)?,
        None => base.to_ascii_lowercase(),
    };
    let digits = base.strip_prefix('#').unwrap_or_default();
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("{text} is not a color"));
    }
    let Some(opacity) = opacity else {
        return Ok(base);
    };
    let (rgb, alpha) = digits.split_at(6);
    let alpha = if alpha.is_empty() {
        255.0
    } else {
        f64::from(u8::from_str_radix(alpha, 16).map_err(|error| error.to_string())?)
    };
    Ok(format!("#{rgb}{:02x}", (alpha * opacity).round() as u8))
}
