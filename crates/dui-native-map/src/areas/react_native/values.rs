//! React Native v0.89.1 Libraries/StyleSheet/processAspectRatio.js and
//! processFontVariationSettings.js. Axis strings use the documented CSS form.
use crate::{
    FactUnit, FactValue as F,
    foundation::{
        reason::Reason,
        register::{Converted, KindContext, ValueKind},
    },
};
use dui_core::source_model::{FontVariationAxis, FontVariationAxisOrigin, StyleValue};
use std::collections::BTreeMap;

pub(super) const KINDS: &[ValueKind] = &[
    ValueKind {
        name: "reactNativeAspectRatio",
        convert: |value, ctx| scalar(value, ctx, ratio),
    },
    ValueKind {
        name: "reactNativeFontAxes",
        convert: |value, ctx| scalar(value, ctx, axes),
    },
];

fn scalar(
    value: Option<&F>,
    ctx: &KindContext<'_>,
    read: fn(&F) -> Option<StyleValue>,
) -> Converted {
    if *ctx.unit == FactUnit::None
        && let Some(style) = value.and_then(read)
    {
        return Converted::Value(style);
    }
    Converted::Unconverted(Reason::UnresolvedValue)
}

fn positive(s: &str) -> Option<f64> {
    let n = s.trim().parse::<f64>().ok()?;
    (n.is_finite() && n > 0.).then_some(n)
}

fn ratio(input: &F) -> Option<StyleValue> {
    let value = if let Some(s) = input.text() {
        let s = s.trim();
        if s == "auto" {
            return Some(StyleValue::Keyword {
                value: "auto".into(),
            });
        }
        if let Some((width, height)) = s.split_once('/') {
            positive(width)? / positive(height)?
        } else {
            positive(s)?
        }
    } else {
        input.number()?
    };
    (value.is_finite() && value > 0.).then_some(StyleValue::Number { value })
}

// Read a quoted four-byte OpenType tag before looking for a comma. Commas
// and spaces are legal inside a tag. Unsupported escapes stay unresolved.
fn axis_list(mut rest: &str) -> Option<BTreeMap<&str, f64>> {
    let mut map = BTreeMap::new();
    loop {
        rest = rest.trim_start();
        let quote = rest.chars().next()?;
        if !matches!(quote, '\'' | '"') {
            return None;
        }
        let (tag, tail) = rest.strip_prefix(quote)?.split_once(quote)?;
        if tag.contains('\\') || !tail.starts_with(char::is_whitespace) {
            return None;
        }
        let (number, next) = tail
            .split_once(',')
            .map_or((tail, None), |(n, s)| (n, Some(s)));
        let number = number.trim();
        if number.ends_with('.') || number.contains(".e") || number.contains(".E") {
            return None;
        }
        let value = number.parse::<f64>().ok()?;
        if !value.is_finite() {
            return None;
        }
        map.insert(tag, value);
        let Some(next) = next else { return Some(map) };
        rest = next;
    }
}

fn axes(input: &F) -> Option<StyleValue> {
    let values = if let Some(s) = input.text() {
        axis_list(s)?
    } else {
        let mut map = BTreeMap::new();
        for (tag, value) in input.pairs() {
            if tag.contains('"') && tag.contains('\'') {
                return None;
            }
            map.insert(tag.as_str(), value.number()?);
        }
        map
    };
    // The SDK uses an empty string or object to reset inherited axes. A
    // model axis list cannot express a reset, so leave it unresolved.
    if values.is_empty() {
        return None;
    }
    let mut axes = Vec::with_capacity(values.len());
    for (tag, value) in values {
        if tag.len() != 4 || !tag.bytes().all(|b| (32..=126).contains(&b)) || !value.is_finite() {
            return None;
        }
        axes.push(FontVariationAxis {
            tag: tag.into(),
            value,
            origin: FontVariationAxisOrigin::Explicit,
        });
    }
    Some(StyleValue::FontVariationAxes { axes })
}
