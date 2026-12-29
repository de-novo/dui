//! The line strut: the empty inline box every line box of a block starts with (CSS 2.1
//! §10.8.1), here with a font and line height of its own (Flutter `StrutStyle`,
//! api.flutter.dev/flutter/painting/StrutStyle-class.html).
//!
//! With every `lineStrut*` font and line-height property `auto`, the strut is the block's
//! own, as in CSS. Otherwise it is measured in its own font:
//! - a `normal` line height is the font's ascent, descent and leading, where the leading is
//!   the font's own (`font`) or `lineStrutLeading` times the strut's font size, half above and
//!   half below;
//! - a number line height is that many times the font size, its extra room shared out by
//!   `lineStrutLeadingDistribution`, and the leading is added half above and half below
//!   ("a final strut height of fontSize * height + fontSize * leading");
//! - `auto` keeps the block's own line height, a number counting from the strut's size,
//!   without extra leading.
//!
//! `lineStrutMode: exact` gives every line the strut's height and baseline whatever is on it
//! (`forceStrutHeight`: "All line and run-specific metrics will be ignored").

use crate::{
    engine::{
        inline::line_box::InlineStrut,
        inline_align::Leading,
        style_values::{keyword, number},
        text_rules::{self, Share},
        text_scale,
        text_style::specified_font_size_of,
    },
    measure::{TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment, value_length_px},
};
use dui_core::source_model as sm;

/// Whether every line of the block is exactly as tall as its strut.
pub(in crate::engine) fn exact(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::LineStrutMode) == Some("exact")
}

/// A value other than `auto`.
fn set(style: &ComputedStyle, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    style
        .values
        .get(&property)
        .filter(|value| !matches!(value, sm::StyleValue::Keyword { value } if value == "auto"))
}

/// The strut's text style: the block's with the strut's own font.
fn strut_text(style: &ComputedStyle, text: &TextStyle, env: LayoutEnvironment) -> TextStyle {
    use sm::StyleProperty as P;
    let mut strut = TextStyle {
        line_height: None,
        ..text.clone()
    };
    if let Some(sm::StyleValue::Keyword { value }) = set(style, P::LineStrutFontFamily) {
        strut.font.family = value.clone();
    }
    let specified = specified_font_size_of(style, env, env.root_font_size);
    if let Some(size) = set(style, P::LineStrutFontSize)
        .and_then(|value| value_length_px(value, env, specified, specified))
    {
        strut.font.size = size * text_scale::factor(style);
    }
    if let Some(weight) = number(&style.values, P::LineStrutFontWeight) {
        strut.font.weight = weight;
    }
    if let Some(italic) = keyword(&style.values, P::LineStrutFontStyle)
        .filter(|value| *value != "auto")
        .map(|value| value == "italic")
    {
        strut.font.italic = italic;
    }
    strut
}

/// The strut of a block whose line strut has a font or line height of its own, or `None`
/// for the block's own strut. `share` is the block's own leading distribution.
pub(in crate::engine) fn custom_strut(
    style: &ComputedStyle,
    text: &TextStyle,
    env: LayoutEnvironment,
    share: Share,
    measurer: &mut dyn TextMeasurer,
) -> Option<Result<InlineStrut, &'static str>> {
    use sm::StyleProperty as P;
    let custom = [
        P::LineStrutFontFamily,
        P::LineStrutFontSize,
        P::LineStrutFontWeight,
        P::LineStrutFontStyle,
        P::LineStrutLineHeight,
    ]
    .into_iter()
    .any(|property| set(style, property).is_some());
    if !custom {
        return None;
    }
    let strut = strut_text(style, text, env);
    let size = strut.font.size;
    // The strut may choose its own distribution without changing when the
    // paragraph rounds. In particular a proportional share needs the raw
    // ascent and descent of the selected face, even for a forced strut.
    let from_bottom = matches!(share, Share::FromBottom(_));
    let share = match set(style, P::LineStrutLeadingDistribution) {
        Some(sm::StyleValue::Number { value }) if from_bottom => Share::FromBottom(Some(*value)),
        Some(_) if from_bottom => Share::FromBottom(None),
        Some(sm::StyleValue::Number { value }) => Share::Part(*value),
        Some(_) => Share::Proportional,
        None => share,
    };
    let leading = number(&style.values, P::LineStrutLeading).map(|times| times * size);
    let (ascent, descent) = font_box(&strut, share, measurer);
    let gap = |measurer: &mut dyn TextMeasurer| {
        leading.map(Ok).unwrap_or_else(|| {
            measurer
                .font_metrics(&strut)
                .normal_line_height
                .map(|normal| (normal - ascent - descent).max(0.0))
                .ok_or("lineStrutLeading: the strut font's own leading is not measured")
        })
    };
    let line = match set(style, P::LineStrutLineHeight) {
        Some(sm::StyleValue::Number { value }) => gap(measurer).map(|gap| {
            // Shared out evenly, the leading and the extra room are one half-leading.
            if matches!(share, Share::Half | Share::Part(0.5)) {
                return text_rules::leading(ascent, descent, value * size + gap, share);
            }
            let (above, below) = text_rules::leading(ascent, descent, value * size, share);
            (above + gap / 2.0, below + gap / 2.0)
        }),
        Some(_) => gap(measurer).map(|gap| (ascent + gap / 2.0, descent + gap / 2.0)),
        // The block's own line height: a number counts from the strut's size.
        None => Ok(match (style.values.get(&P::LineHeight), text.line_height) {
            (Some(sm::StyleValue::Number { value }), _) => {
                text_rules::leading(ascent, descent, value * size, share)
            }
            (_, Some(height)) => text_rules::leading(ascent, descent, height, share),
            (_, None) => Leading::of(&strut, false, share, measurer).strut(1.0),
        }),
    };
    Some(line.map(|line| {
        let total = line.0 + line.1;
        let leading = Leading::new((ascent, descent), Some(total), false, share, line)
            .with_reach(&strut, measurer);
        InlineStrut {
            ascent: line.0,
            descent: line.1,
            leading: Some(leading),
            trim: text_rules::BoxTrim::default(),
            spacing: (0.0, 0.0),
            under_first: 0.0,
            above: 0.0,
            exact: false,
            round_from_bottom: from_bottom && set(style, P::LineStrutLineHeight).is_some(),
        }
    }))
}

/// The ascent and descent of the strut's first available font, measured as
/// [`Leading::of`] measures them when the measurer has no font tables.
fn font_box(strut: &TextStyle, share: Share, measurer: &mut dyn TextMeasurer) -> (f64, f64) {
    let (ascent, descent) = measurer
        .first_available_font_metrics(strut)
        .or_else(|| measurer.shaped_font_metrics(" ", strut))
        .unwrap_or_else(|| {
            let probe = measurer.measure(" ", strut, None);
            (probe.ascent, (probe.height - probe.ascent).max(0.0))
        });
    share.around((ascent, descent))
}
