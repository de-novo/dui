//! The kinds of value that belong to no platform: lengths in a unit the rule states, numbers in
//! a range, colors as RGBA tuples, family names and keywords. As style-facts.mjs converts them.

use super::fact::{FactUnit, FactValue, Unit};
use super::reason::Reason;
use super::register::{Converted, KindContext, ValueKind};
use dui_core::source_model as sm;

fn gap() -> Converted {
    Converted::Unconverted(Reason::UnresolvedValue)
}

fn finite(given: Option<&FactValue>) -> Option<f64> {
    given
        .and_then(FactValue::number)
        .filter(|number| number.is_finite())
}

fn length(amount: f64, unit: Unit) -> Converted {
    match unit.length_unit() {
        Some(unit) => Converted::Value(sm::StyleValue::Length {
            value: amount,
            unit,
        }),
        None => gap(),
    }
}

const fn known(unit: &FactUnit) -> Option<Unit> {
    match unit {
        FactUnit::Known(unit) => Some(*unit),
        FactUnit::None | FactUnit::Unknown(_) => None,
    }
}

const fn unitless(unit: &FactUnit) -> bool {
    matches!(unit, FactUnit::None)
}

const fn is_integer(amount: f64) -> bool {
    amount.fract() == 0.0
}

/// A length in dp; `signed` lets it below zero; the rule's `factor` scales it.
fn dp(given: Option<&FactValue>, context: &KindContext<'_>, signed: bool) -> Converted {
    match (finite(given), known(context.unit)) {
        (Some(amount), Some(Unit::Dp)) if signed || amount >= 0.0 => length(
            amount * context.rule.factor.unwrap_or(1.0) + context.rule.plus.unwrap_or_default(),
            Unit::Dp,
        ),
        (Some(_) | None, Some(_) | None) => gap(),
    }
}

/// Zero is a hairline or a platform default here, not an absent stroke.
fn positive_dp(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    match (finite(given), known(context.unit)) {
        (Some(amount), Some(Unit::Dp)) if amount > 0.0 => length(amount, Unit::Dp),
        (Some(_) | None, Some(_) | None) => gap(),
    }
}

/// A length in dp, px or sp.
fn dimension(given: Option<&FactValue>, context: &KindContext<'_>, signed: bool) -> Converted {
    match (finite(given), known(context.unit)) {
        (Some(amount), Some(unit @ (Unit::Dp | Unit::Px | Unit::Sp)))
            if signed || amount >= 0.0 =>
        {
            length(amount, unit)
        }
        (Some(_) | None, Some(_) | None) => gap(),
    }
}

/// A length in one of the units the rule lists.
fn listed_length(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    let listed = |unit: Unit| {
        context
            .rule
            .units
            .iter()
            .flatten()
            .any(|name| Unit::named(name) == Some(unit))
    };
    match (finite(given), known(context.unit)) {
        (Some(amount), Some(unit))
            if listed(unit) && (context.rule.signed == Some(true) || amount >= 0.0) =>
        {
            length(amount, unit)
        }
        (Some(_) | None, Some(_) | None) => gap(),
    }
}

/// Vector drawing coordinates: the model writes user units of a drawing as px.
fn user_units(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    match finite(given) {
        Some(amount) if unitless(context.unit) && amount >= 0.0 => length(amount, Unit::Px),
        Some(_) | None => gap(),
    }
}

/// A text length whose unit the SDK states: scaled pixels or the font size.
fn text_unit(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    match (finite(given), known(context.unit)) {
        (Some(amount), Some(unit @ (Unit::Sp | Unit::Em))) => length(amount, unit),
        (Some(_) | None, Some(_) | None) => gap(),
    }
}

/// A unitless multiple of the font size.
fn em(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    match finite(given) {
        Some(amount) if unitless(context.unit) => length(amount, Unit::Em),
        Some(_) | None => gap(),
    }
}

/// The end of the numeric kinds: the rule's `add` and `range`, and a number only without a unit.
fn number_out(amount: f64, context: &KindContext<'_>) -> Converted {
    let amount = amount + context.rule.add.unwrap_or(0.0);
    if let Some([low, high]) = context.rule.range
        && (amount < low || amount > high)
    {
        return gap();
    }
    if unitless(context.unit) {
        Converted::Value(sm::StyleValue::Number { value: amount })
    } else {
        gap()
    }
}

/// A number that passes `test`, scaled first by the rule's factor when `scaled`.
fn checked(
    given: Option<&FactValue>,
    context: &KindContext<'_>,
    scaled: bool,
    test: fn(f64) -> bool,
) -> Converted {
    let Some(amount) = finite(given) else {
        return gap();
    };
    let amount = if scaled {
        amount * context.rule.factor.unwrap_or(1.0)
    } else {
        amount
    };
    if test(amount) {
        number_out(amount, context)
    } else {
        gap()
    }
}

/// A zero-based index of a one-based model line.
fn grid_index(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    match finite(given) {
        Some(amount) if is_integer(amount) && amount >= 0.0 => number_out(amount + 1.0, context),
        Some(_) | None => gap(),
    }
}

/// A resolved RGBA tuple, or the color of the text, which the element inherits.
fn rgba(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    if !unitless(context.unit) {
        return gap();
    }
    match given {
        Some(FactValue::Text(text)) if text == "currentcolor" => {
            Converted::Value(sm::StyleValue::Keyword {
                value: text.clone(),
            })
        }
        Some(FactValue::List(items)) => super::color::rgba_bytes(items, FactValue::number)
            .map_or_else(gap, |bytes| {
                Converted::Value(sm::StyleValue::Color {
                    value: super::color::hex(bytes),
                    css: None,
                })
            }),
        Some(_) | None => gap(),
    }
}

/// A resolved family name: no leading space, `@` or `?`, no quote or control character, at most
/// 256 UTF-16 units. Resource and theme references stay unresolved.
fn family(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    let Some(text) = given.and_then(FactValue::text) else {
        return gap();
    };
    let bad = |c: char| c == '"' || c.is_control();
    let first = text.chars().next().is_some_and(|c| {
        !((c.is_whitespace() && c != '\u{85}') || c == '\u{feff}' || c == '@' || c == '?' || bad(c))
    });
    if !unitless(context.unit)
        || !first
        || text.chars().any(bad)
        || text.encode_utf16().count() > 256
    {
        return gap();
    }
    Converted::Value(sm::StyleValue::Keyword {
        value: text.to_owned(),
    })
}

/// One literal font family in the model's quoted text form. Multi-word names
/// are common. Keep references, escapes and ambiguous lists unresolved.
fn quoted_family(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    let Converted::Value(sm::StyleValue::Keyword { value }) = family(given, context) else {
        return gap();
    };
    // The 256-byte limit for quoted model text includes both quotes.
    if value.len() > 254 || value.trim_end() != value || value.contains([',', '\\']) {
        return gap();
    }
    Converted::Value(sm::StyleValue::Keyword {
        value: format!("\"{value}\""),
    })
}

/// A word in quotes: letters, digits and dashes, at most 64.
fn quoted_text(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    let Some(text) = given.and_then(FactValue::text) else {
        return gap();
    };
    let fits = (1..=64).contains(&text.len())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !unitless(context.unit) || !fits {
        return gap();
    }
    Converted::Value(sm::StyleValue::Keyword {
        value: format!("\"{text}\""),
    })
}

/// A layout weight of at least 1: one such weight makes the sum at least 1, as flexbox needs.
fn flex_weight(given: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
    match finite(given) {
        Some(amount) if unitless(context.unit) && amount >= 1.0 => {
            Converted::Value(sm::StyleValue::Number { value: amount })
        }
        Some(_) | None => gap(),
    }
}

/// A kind that takes only the constants of its rule, which the caller tried first.
fn keyword(_: Option<&FactValue>, _: &KindContext<'_>) -> Converted {
    gap()
}

macro_rules! kind {
    ($name:literal, $convert:expr) => {
        ValueKind {
            name: $name,
            convert: $convert,
        }
    };
}

/// The kinds of the foundation.
pub const KINDS: &[ValueKind] = &[
    kind!("constant", |_, c| c
        .rule
        .constant
        .as_ref()
        .map_or_else(gap, super::convert::constant)),
    kind!("keyword", keyword),
    kind!("presence", presence),
    kind!("glassUnion", glass_union),
    kind!("keywordSet", keyword_set),
    kind!("fraction", |v, c| percentage(v, c, |n| n * 100.0)),
    kind!("alignmentPercent", |v, c| percentage(v, c, |n| (n + 1.0)
        * 50.0)),
    kind!("degrees", |v, c| transform(v, c, true)),
    kind!("uniformScale", |v, c| transform(v, c, false)),
    kind!("rgba", rgba),
    kind!("family", family),
    kind!("quotedFamily", quoted_family),
    kind!("quotedText", quoted_text),
    kind!("flexWeight", flex_weight),
    kind!("dp", |v, c| dp(v, c, false)),
    kind!("signedDp", |v, c| dp(v, c, true)),
    kind!("positiveDp", positive_dp),
    kind!("length", listed_length),
    kind!("userUnits", user_units),
    kind!("dimension", |v, c| dimension(v, c, false)),
    kind!("signedDimension", |v, c| dimension(v, c, true)),
    kind!("textUnit", text_unit),
    kind!("em", em),
    kind!("gridIndex", grid_index),
    kind!("number", |v, c| checked(v, c, true, |_| true)),
    kind!("opacity", |v, c| checked(v, c, true, |n| (0.0..=1.0)
        .contains(&n))),
    kind!("positive", |v, c| checked(v, c, false, |n| n > 0.0)),
    kind!("nonnegative", |v, c| checked(v, c, false, |n| n >= 0.0)),
    kind!("signedInteger", |v, c| checked(v, c, false, is_integer)),
    kind!("positiveInteger", |v, c| checked(
        v,
        c,
        false,
        |n| is_integer(n) && n >= 1.0
    )),
    kind!("nonnegativeInteger", |v, c| checked(
        v,
        c,
        false,
        |n| is_integer(n) && n >= 0.0
    )),
    kind!("fontWeight", |v, c| checked(v, c, false, |n| is_integer(n)
        && (1.0..=1000.0).contains(&n))),
];

fn word(value: String) -> Converted {
    Converted::Value(sm::StyleValue::Keyword { value })
}

fn presence(value: Option<&FactValue>, ctx: &KindContext<'_>) -> Converted {
    if !unitless(ctx.unit) {
        return gap();
    }
    match value {
        Some(FactValue::Null) => word("none".into()),
        Some(_) => ctx.rule.then.clone().map_or_else(gap, word),
        None => gap(),
    }
}

fn glass_union(value: Option<&FactValue>, _: &KindContext<'_>) -> Converted {
    let mut names = vec![];
    for field in ["namespace", "id"] {
        let Some(name) = value
            .and_then(|v| v.field(field))
            .and_then(|v| v.field("value"))
        else {
            continue;
        };
        let text = match name {
            FactValue::Null => continue,
            FactValue::Bool(v) => v.to_string(),
            FactValue::Number(n) => super::number::js_text(n.value),
            FactValue::Text(s) => s.clone(),
            FactValue::List(_) | FactValue::Record(_) => return gap(),
        };
        if !(1..=64).contains(&text.len())
            || !text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        {
            return gap();
        }
        names.push(text);
    }
    if names.is_empty() {
        gap()
    } else {
        word(format!("\"{}\"", names.join(" ")))
    }
}

fn keyword_set(value: Option<&FactValue>, ctx: &KindContext<'_>) -> Converted {
    let Some(FactValue::Record(values)) = &ctx.rule.values else {
        return gap();
    };
    let names = match value {
        Some(FactValue::List(items)) => items.as_slice(),
        Some(one) => std::slice::from_ref(one),
        None => return gap(),
    };
    if !unitless(ctx.unit) || names.is_empty() {
        return gap();
    }
    let mut words = Vec::new();
    for (name, meaning) in values {
        if names.iter().any(|n| n.text() == Some(name)) {
            let Some(text) = meaning.text() else {
                return gap();
            };
            words.push(text);
        }
    }
    if words.len() != names.len() || (words.len() > 1 && words.contains(&"none")) {
        return gap();
    }
    word(words.join(" "))
}

fn percentage(v: Option<&FactValue>, c: &KindContext<'_>, scale: fn(f64) -> f64) -> Converted {
    match finite(v) {
        Some(n) if unitless(c.unit) => length(super::number::six_decimals(scale(n)), Unit::Percent),
        Some(_) | None => gap(),
    }
}

fn transform(v: Option<&FactValue>, c: &KindContext<'_>, turn: bool) -> Converted {
    let Some(n) = finite(v).filter(|_| unitless(c.unit)) else {
        return gap();
    };
    let operation = if turn {
        let degrees = super::number::six_decimals(n * c.rule.factor.unwrap_or(1.0));
        sm::TransformOperation::Rotate(sm::RotateOperation {
            rotate: sm::RotateDegrees { degrees },
        })
    } else {
        sm::TransformOperation::Scale(sm::ScaleOperation {
            scale: sm::ScaleAxes {
                x: n,
                y: n,
                z: None,
            },
        })
    };
    Converted::Value(sm::StyleValue::Transforms {
        operations: vec![operation],
    })
}
