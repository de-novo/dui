//! Drop caps: `initialLetterSize` and `initialLetterSink` on a `::first-letter` box (CSS
//! Inline 3 §7, `initial-letter`).
//!
//! Measured in Chrome 159 and 161 with Arial at 16px and a 24px line height:
//! - The letter's font size makes its cap height span `size - 1` line heights plus the
//!   paragraph font's cap height, so its cap top meets the first line's cap top.
//! - The letter's ink is flush with the content edge and the text beside it starts at the
//!   ink's right edge: the letter's box is its ink, not its advance.
//! - The first `sink` lines are shortened by the letter (sunk letters stay at the top).
//! - When `size` is greater than `sink`, the whole content moves down by `size - sink` line
//!   heights, so the raised letter starts at the block's first cap top; the block grows by
//!   the same amount.
//!
//! The letter becomes a float of the ink's width and `sink` lines tall, so it shortens
//! exactly those lines, and is drawn moved up by the shift (relative positioning). Its line
//! height puts its baseline on the cap height below the first cap top. The block it is in
//! gets the shift as extra top padding.

use super::{model_text::node_text, style_values::keyword, text_style::text_style};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
use sm::StyleProperty as P;

/// The size and sink of a drop cap, when the letter has one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DropCap {
    size: f64,
    sink: f64,
}

impl DropCap {
    /// The winning declarations of a `::first-letter` element. `normal` has no drop cap.
    fn of(element: &sm::Element) -> Option<Self> {
        if element.tag != sm::GENERATED_FIRST_LETTER_TAG {
            return None;
        }
        let number = |property: P| {
            element
                .style
                .iter()
                .rev()
                .find(|declaration| declaration.property == property)
                .and_then(|declaration| match declaration.value {
                    sm::StyleValue::Number { value } if value.is_finite() => Some(value),
                    _ => None,
                })
        };
        let size = number(P::InitialLetterSize).filter(|size| *size >= 1.0)?;
        // CSS Inline 3 §7.2: without a sink the letter drops by its size rounded down.
        let sink = number(P::InitialLetterSink)
            .unwrap_or(size.floor())
            .max(1.0)
            .floor();
        Some(Self { size, sink })
    }

    /// How far the content of the letter's block moves down for a raised letter.
    fn shift(self, line_height: f64) -> f64 {
        (self.size - self.sink).max(0.0) * line_height
    }
}

/// A drop cap is a float wherever the letter's style is computed, so every builder treats
/// it as one; [`apply_letter`] gives it its size once the fonts are known.
pub(super) fn float(element: &sm::Element, style: &mut ComputedStyle) {
    if DropCap::of(element).is_some() {
        style.values.insert(P::Float, keyword_value("left"));
    }
}

/// Extra top padding of a block whose first child is a drop cap: the content moves down so
/// that the raised letter starts at the first line's cap top.
pub(super) fn apply_host(
    element: &sm::Element,
    style: &mut ComputedStyle,
    line_height: Option<f64>,
) {
    let Some(cap) = element.children.iter().find_map(|child| {
        if let sm::Node::Element(child) = child {
            DropCap::of(child)
        } else {
            None
        }
    }) else {
        return;
    };
    let Some(line_height) = line_height else {
        return;
    };
    let shift = cap.shift(line_height);
    if shift <= 0.0 {
        return;
    }
    let padding = match style.values.get(&P::PaddingTop) {
        None => Some(0.0),
        Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }) => Some(*value),
        Some(_) => None,
    };
    match padding {
        Some(padding) => {
            style.values.insert(P::PaddingTop, px(padding + shift));
        }
        None => style.unresolved.push(
            "initialLetterSize: a raised drop cap moves the content of a block whose top padding is not a length"
                .to_owned(),
        ),
    }
}

/// Turn a drop-cap `::first-letter` element into the float that holds it. `parent` is the
/// style of the block it is in and `parent_env` that block's environment. Runs before the
/// letter's font is resolved, since the drop cap sets its font size.
pub(super) fn apply_letter(
    element: &sm::Element,
    style: &mut ComputedStyle,
    parent: &ComputedStyle,
    parent_env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) {
    let Some(cap) = DropCap::of(element) else {
        return;
    };
    match geometry(element, cap, style, parent, parent_env, measurer) {
        Ok(values) => {
            // The drop cap's size replaces any declared font size of the letter.
            style.font_state.declared = true;
            style.font_size_evidence = None;
            style.values.extend(values);
        }
        Err(reason) => style
            .unresolved
            .push(format!("initialLetterSize: {reason}")),
    }
}

/// The styles that make the letter a float of the drop cap's place and size.
fn geometry(
    element: &sm::Element,
    cap: DropCap,
    style: &ComputedStyle,
    parent: &ComputedStyle,
    parent_env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> Result<Vec<(P, sm::StyleValue)>, String> {
    if keyword(&parent.values, P::WritingDirection) == Some("rtl") {
        return Err("a right-to-left drop cap is not laid out yet".to_owned());
    }
    let text: String = element.children.iter().map(node_text).collect();
    let mut letters = text.chars();
    let (Some(letter), None) = (letters.next(), letters.next()) else {
        return Err("a drop cap of more than one character is not laid out yet".to_owned());
    };
    let paragraph = text_style(parent, parent_env);
    let paragraph_metrics = measurer.font_metrics(&paragraph);
    let line_height = paragraph
        .line_height
        .or(paragraph_metrics.normal_line_height)
        .ok_or("the paragraph's line height is not known")?;
    let paragraph_cap = paragraph_metrics
        .cap_height
        .ok_or("the paragraph font's cap height is not known")?;
    let (ascent, descent) = measurer
        .first_available_font_metrics(&paragraph)
        .ok_or("the paragraph font's ascent and descent are not known")?;
    // The cap top of the first line, from the top of its line box.
    let cap_top = (line_height - ascent - descent) / 2.0 + ascent - paragraph_cap;
    let cap_height = (cap.size - 1.0) * line_height + paragraph_cap;

    // The letter's own font, at a probe size, gives its cap height per pixel of size.
    let mut font = text_style(style, parent_env);
    font.font.size = 100.0;
    let probe_cap = measurer
        .font_metrics(&font)
        .cap_height
        .filter(|cap| *cap > 0.0)
        .ok_or("the letter font's cap height is not known")?;
    let size = cap_height * 100.0 / probe_cap;
    font.font.size = size;
    font.line_height = None;
    let (letter_ascent, letter_descent) = measurer
        .first_available_font_metrics(&font)
        .ok_or("the letter font's ascent and descent are not known")?;
    let (ink_left, ink_right) = ink(measurer, letter, &font)?;

    let shift = cap.shift(line_height);
    // A line height whose half-leading puts the baseline `cap_top + cap_height` below the
    // float's top, which is drawn at the block's first line.
    let baseline = cap_top + cap_height;
    let letter_line = 2.0 * baseline - letter_ascent + letter_descent;
    if letter_line <= 0.0 {
        return Err("the drop cap's baseline is above its font's ascent".to_owned());
    }
    Ok(vec![
        (P::FontSize, px(size)),
        (P::LineHeight, px(letter_line)),
        (P::Width, px(ink_right)),
        (P::Height, px(cap.sink * line_height)),
        (P::MarginStart, px(-ink_left)),
        (P::MarginTop, px(0.0)),
        (P::MarginEnd, px(0.0)),
        (P::MarginBottom, px(0.0)),
        (P::Position, keyword_value("relative")),
        (P::Top, px(-shift)),
    ])
}

/// The ink of `letter` from its pen origin, left and right.
fn ink(
    measurer: &mut dyn TextMeasurer,
    letter: char,
    font: &TextStyle,
) -> Result<(f64, f64), String> {
    measurer
        .glyph_ink(&letter.to_string(), font)
        .filter(|(left, right)| left.is_finite() && right.is_finite() && right > left)
        .ok_or_else(|| "the text measurer gives no glyph ink bounds for the letter".to_owned())
}

fn px(value: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Px,
    }
}

fn keyword_value(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raised_letter_moves_the_content_by_the_lines_it_rises() {
        // Chrome: `initial-letter: 3 2` moves the text 24px, `3 1` 48px, `2.5` 12px and a
        // sunk `2 3` not at all, with a 24px line height.
        let shift = |size, sink| DropCap { size, sink }.shift(24.0);
        assert_eq!(shift(3.0, 2.0), 24.0);
        assert_eq!(shift(3.0, 1.0), 48.0);
        assert_eq!(shift(2.5, 2.0), 12.0);
        assert_eq!(shift(2.0, 3.0), 0.0);
    }
}
