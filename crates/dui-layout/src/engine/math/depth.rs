//! The script level of a part of a formula and the font size it gives (MathML Core §4.5).

use super::super::{style_values::keyword, text_style::text_style};
use crate::{
    math_font::MathConstants,
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model::{self as sm, StyleProperty as P};

/// What a script level multiplies the font size with where the font does not say.
const STEP: f64 = 0.71;

fn level(style: &ComputedStyle) -> i32 {
    match style.values.get(&P::MathDepth) {
        Some(sm::StyleValue::Number { value }) => *value as i32,
        _ => 0,
    }
}

/// Settles a `mathDepth` that counts from the parent's.
pub(in crate::engine) fn settle(style: &mut ComputedStyle, parent: &ComputedStyle) {
    let Some(sm::StyleValue::Keyword { value }) = style.values.get(&P::MathDepth) else {
        return;
    };
    let step = match sm::level_step(value) {
        Some(step) => step,
        None => i32::from(keyword(&parent.values, P::MathStyle) == Some("compact")),
    };
    let depth = level(parent).saturating_add(step);
    style.values.insert(
        P::MathDepth,
        sm::StyleValue::Number {
            value: depth.into(),
        },
    );
}

/// The factor from the parent's font size to the size of an element with `fontSize: math`.
pub(in crate::engine) fn font_scale(
    style: &ComputedStyle,
    parent: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> f64 {
    let (from, to) = (level(parent), level(style));
    if from == to || keyword(&style.values, P::FontSize) != Some("math") {
        return 1.0;
    }
    let font = measurer.math_constants(&text_style(parent, env));
    scale(from, to, font.filter(|font| font.from_table))
}

fn scale(from: i32, to: i32, font: Option<MathConstants>) -> f64 {
    let (low, high) = (from.min(to), from.max(to));
    let mut steps = high - low;
    let mut scale = 1.0;
    if let Some(font) = font {
        if low <= 0 && high >= 2 {
            scale *= font.script_script_scale;
            steps -= 2;
        } else if low == 1 {
            scale *= font.script_script_scale / font.script_scale;
            steps -= 1;
        } else if high == 1 {
            scale *= font.script_scale;
            steps -= 1;
        }
    }
    scale *= STEP.powi(steps);
    if to < from { 1.0 / scale } else { scale }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_levels_follow_the_scales_of_the_font() {
        let font = MathConstants {
            from_table: true,
            script_scale: 0.7,
            script_script_scale: 0.5,
            ..MathConstants::NONE
        };
        for (from, to, with_table, without) in [
            (0, 1, 0.7, 0.71),
            (0, 2, 0.5, 0.71 * 0.71),
            (1, 2, 0.5 / 0.7, 0.71),
            (0, 3, 0.5 * 0.71, 0.71_f64.powi(3)),
            (2, 3, 0.71, 0.71),
            (-1, 0, 0.71, 0.71),
            (-1, 1, 0.7 * 0.71, 0.71 * 0.71),
            (1, 0, 1.0 / 0.7, 1.0 / 0.71),
        ] {
            let close = |left: f64, right: f64| (left - right).abs() < 1e-12;
            assert!(
                close(scale(from, to, Some(font)), with_table),
                "{from}..{to}"
            );
            assert!(close(scale(from, to, None), without), "{from}..{to}");
        }
    }
}
