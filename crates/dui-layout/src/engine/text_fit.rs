//! CSS Text 5 `text-fit`: text made larger or smaller until its line is as wide as the block.
//!
//! Lines break at the font size of the style. Only then the text of each line gets a scale.
//! The scale reaches the font size, the font's own metrics and a line height that follows the
//! font size. Lengths, such as letter spacing, padding and images, keep their size. The rules
//! that the draft leaves open are Chrome's.
//!
//! `grow-shrink` is the automatic text size of the native platforms: the largest size between
//! two limits at which the text fits its box. There lines break at the size that is tried.

use super::{
    glyph_space,
    inline::{
        items::{InlineItem, InlineLineEntry, InlineSegment, InlineToken},
        line_box::{InlineLine, InlineStrut},
        white_space::wrapping_space,
    },
    inline_align::{self, Align, Leading, Place},
    leaf_context::FloatRect,
    line_clamp::line_clamp_lines,
    style_values::keyword,
    text_style::specified_font_size_of,
};
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model as sm;
use std::{borrow::Cow, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lines {
    /// One scale for the whole block.
    Consistent,
    /// Each line for itself, without the last line and lines before a forced break.
    Each,
    EachAndLast,
}

/// The box that `grow-shrink` fits text in, with the limits of its scale.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    least: f64,
    most: f64,
    /// One step of the scale: a quarter of a pixel of the font size without `textFitStep`.
    step: f64,
    /// The last step may be shorter, so that the largest size is tried too. With a step of
    /// its own Android tries only sizes that are whole steps over the smallest one.
    reaches_most: bool,
    height: Option<f64>,
    lines: Option<usize>,
}

/// What the scale of the text may do.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rule {
    grow: bool,
    lines: Lines,
    /// The largest scale of growing text, or the smallest one of shrinking text.
    limit: f64,
    bounds: Option<Bounds>,
    /// The only scales that `textFitSizes` allows, from the smallest.
    choices: Arc<[f64]>,
}

/// The sizes of a `textFitSizes` list as parts of `size`, from the smallest.
fn choices(style: &ComputedStyle, size: f64) -> Arc<[f64]> {
    let value = keyword(&style.values, sm::StyleProperty::TextFitSizes).unwrap_or_default();
    let mut scales: Vec<f64> = value
        .trim_matches(['"', '\''])
        .split_whitespace()
        .filter_map(|px| px.parse::<f64>().ok())
        .filter(|px| px.is_finite() && *px > 0.0)
        .map(|px| px / size)
        .collect();
    scales.sort_by(f64::total_cmp);
    scales.into()
}

/// Why the height of a box does not limit its text.
pub(super) const HEIGHT: &str =
    "textFit: the text is fitted to the width only, because the height is not a length";

/// The height a box leaves for its lines, when its style gives one.
fn fixed_height(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    size: f64,
) -> Result<Option<f64>, ()> {
    use sm::StyleProperty as P;
    let length = |property| {
        let value = style.values.get(&property)?;
        value_length_px(value, env, size, f64::NAN).filter(|px| px.is_finite())
    };
    let set = |property| {
        style.values.get(&property).is_some_and(|value| {
            !matches!(value, sm::StyleValue::Keyword { value } if value == "auto" || value == "none")
        })
    };
    let mut height: Option<f64> = None;
    for property in [P::Height, P::MaxHeight] {
        match length(property) {
            Some(px) => height = Some(height.map_or(px, |known| known.min(px))),
            None if set(property) => return Err(()),
            None => {}
        }
    }
    let inside = keyword(&style.values, P::BoxSizing) == Some("border-box");
    let around: f64 = [
        P::PaddingTop,
        P::PaddingBottom,
        P::BorderTopWidth,
        P::BorderBottomWidth,
    ]
    .into_iter()
    .filter_map(length)
    .sum();
    Ok(height.map(|height| {
        if inside {
            (height - around).max(0.0)
        } else {
            height
        }
    }))
}

/// One limit of the font size, as a part of `size`.
fn limit(
    style: &ComputedStyle,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    size: f64,
) -> Option<f64> {
    let px = value_length_px(style.values.get(&property)?, env, size, size)?;
    (px.is_finite() && px >= 0.0 && size > 0.0).then(|| px / size)
}

impl Rule {
    pub fn of(style: &ComputedStyle, env: LayoutEnvironment) -> Option<Self> {
        let value = keyword(&style.values, sm::StyleProperty::TextFit)?;
        let (kind, lines) = value.split_once(' ').unwrap_or((value, "consistent"));
        let size = specified_font_size_of(style, env, env.root_font_size);
        let grow = match kind {
            "grow" => true,
            "shrink" => false,
            "grow-shrink" if size > 0.0 => {
                let of = |property| limit(style, property, env, size);
                let least = of(sm::StyleProperty::TextFitMinimumSize).unwrap_or(0.0);
                let most = of(sm::StyleProperty::TextFitMaximumSize).unwrap_or(f64::INFINITY);
                let step = of(sm::StyleProperty::TextFitStep).filter(|step| *step > 0.0);
                return Some(Self {
                    grow: true,
                    lines: Lines::Consistent,
                    limit: most,
                    bounds: Some(Bounds {
                        least,
                        most: most.max(least),
                        step: step.unwrap_or(0.25 / size),
                        reaches_most: step.is_none(),
                        height: fixed_height(style, env, size).unwrap_or(None),
                        lines: line_clamp_lines(
                            style,
                            keyword(&style.values, sm::StyleProperty::Display),
                        ),
                    }),
                    choices: choices(style, size),
                });
            }
            _ => return None,
        };
        Some(Self {
            bounds: None,
            choices: Arc::default(),
            grow,
            lines: match lines {
                "per-line" => Lines::Each,
                "per-line-all" => Lines::EachAndLast,
                _ => Lines::Consistent,
            },
            limit: if grow {
                limit(style, sm::StyleProperty::TextFitMaximumSize, env, size)
                    .map_or(f64::INFINITY, |limit| limit.max(1.0))
            } else {
                limit(style, sm::StyleProperty::TextFitMinimumSize, env, size)
                    .map_or(0.0, |limit| limit.min(1.0))
            },
        })
    }
}

/// An inline box as far as its place across the line depends on the scale.
#[derive(Clone, Copy, Debug)]
struct Part {
    parent: Option<usize>,
    align: Align,
    annotation: bool,
    atomic: Option<(f64, f64)>,
    leading: Leading,
}

/// The rule of a block with the inline boxes in it.
#[derive(Clone, Debug)]
pub(super) struct Plan {
    rule: Rule,
    parts: Vec<Part>,
}

/// A line with scaled text.
#[derive(Clone, Debug)]
pub(super) struct Fitted {
    pub scale: f64,
    /// Where each inline box is on this line.
    pub places: Arc<[Place]>,
}

/// Give the content of a block its rule.
pub(super) fn plan(rule: Option<Rule>, items: &[InlineItem], tokens: &mut [InlineToken]) {
    let Some(first) = tokens.first_mut() else {
        return;
    };
    first.fit = rule.map(|rule| {
        let parts = items
            .iter()
            .map(|item| Part {
                parent: item.parent.filter(|parent| !items[*parent].atomic),
                align: item.align,
                annotation: item.annotation.is_some(),
                atomic: item.atomic.then(|| inline_align::margin_box(item)),
                leading: item.leading,
            })
            .collect();
        Arc::new(Plan { rule, parts })
    });
}

impl Plan {
    pub fn rule(&self) -> Rule {
        self.rule.clone()
    }

    fn at(&self, scale: f64) -> Fitted {
        let boxes: Vec<_> = self
            .parts
            .iter()
            .map(|part| inline_align::Aligned {
                parent: part.parent,
                align: part.align.at(scale),
                size: part.atomic.unwrap_or_else(|| part.leading.strut(scale)),
                atomic: part.atomic.is_some(),
                annotation: part.annotation,
            })
            .collect();
        Fitted {
            scale,
            places: inline_align::place(&boxes).into(),
        }
    }
}

/// Whether the scale reaches a segment: it has text of its own. A tab ends at its stop.
fn scales(token: &InlineToken, segment: &InlineSegment) -> bool {
    !segment.text.is_empty() && token.atomic.is_none() && token.tab.is_none()
}

/// The letter and word spacing in the advance of a segment.
fn spacing(segment: &InlineSegment) -> f64 {
    let font = &segment.style.font;
    let count =
        |of: &dyn Fn(char) -> bool| segment.text.chars().filter(|ch| of(*ch)).count() as f64;
    font.letter_spacing * count(&|_| true) + font.word_spacing * count(&|ch| wrapping_space(ch))
}

/// The part of a line's width that grows with the text.
fn text_width(line: &InlineLine, tokens: &[InlineToken]) -> f64 {
    let mut width = 0.0;
    for entry in &line.entries {
        let Some(token) = entry.token.map(|index| &tokens[index]) else {
            continue;
        };
        for segment in token.segments.iter().filter(|part| scales(token, part)) {
            width += token.segment_width(segment, entry) - spacing(segment)
                + glyph_space::left_out(token, segment, entry);
        }
    }
    width
}

/// The scale that makes a line as wide as `width`. A line that is not too short for growing
/// text, or not too long for shrinking text, has none.
fn scale_of(line: &InlineLine, tokens: &[InlineToken], width: f64, rule: &Rule) -> Option<f64> {
    let on_line = || line.entries.iter().filter_map(|entry| entry.token);
    let has_ruby = on_line()
        .flat_map(|token| &tokens[token].segments)
        .any(|segment| segment.glyph.pair != 0);
    if line.phantom || has_ruby {
        return None;
    }
    let too_short = line.width < width;
    let too_long = line.width > width + 0.01;
    if !(if rule.grow { too_short } else { too_long }) {
        return None;
    }
    let text = text_width(line, tokens);
    let scale = (width - (line.width - text)) / text;
    (text > 0.0 && scale.is_finite() && scale > 0.0).then(|| {
        if rule.grow {
            scale.min(rule.limit)
        } else {
            scale.max(rule.limit)
        }
    })
}

/// Whether the height of a `grow-shrink` box is known.
pub(super) fn limits_height(style: &ComputedStyle, env: LayoutEnvironment) -> bool {
    let size = specified_font_size_of(style, env, env.root_font_size);
    !keyword(&style.values, sm::StyleProperty::TextFit)
        .is_some_and(|value| value.starts_with("grow-shrink"))
        || fixed_height(style, env, size).is_ok()
}

/// The lines of `grow-shrink` text at the largest size that fits. `layout` breaks tokens
/// into lines.
pub(super) fn in_box(
    tokens: &[InlineToken],
    width: Option<f64>,
    layout: impl Fn(&[InlineToken], f64) -> Vec<InlineLine>,
) -> Option<Vec<InlineLine>> {
    let plan = tokens.first()?.fit.as_ref()?;
    let bounds = plan.rule.bounds?;
    let width = width.filter(|width| width.is_finite() && *width > 0.0)?;
    let at = |scale: f64| {
        let fitted = plan.at(scale);
        let mut tokens = tokens.to_vec();
        tokens[0].fit = None;
        for token in &mut tokens {
            scale_token(token, &fitted);
        }
        let mut lines = layout(&tokens, scale);
        for line in &mut lines {
            line.fitted = Some(fitted.clone());
        }
        lines
    };
    let fits = |lines: &[InlineLine]| {
        let shown = lines.iter().filter(|line| !line.phantom).count();
        let height = lines.last().map_or(0.0, |line| line.y + line.line_height);
        bounds.lines.is_none_or(|most| shown <= most)
            && bounds.height.is_none_or(|most| height <= most + 0.01)
            && lines.iter().all(|line| line.width <= width + 0.01)
    };
    let choices = &plan.rule.choices;
    if let Some(least) = choices.first() {
        let count = choices.partition_point(|scale| fits(&at(*scale)));
        return Some(at(choices[..count].last().copied().unwrap_or(*least)));
    }
    // No text is larger than its box, so a scale that makes one line overflow ends the search.
    let mut most = bounds.most;
    if !most.is_finite() {
        most = bounds.least.max(1.0);
        while most < 1e4 && fits(&at(most)) {
            most *= 2.0;
        }
    }
    if !bounds.reaches_most {
        most = bounds.least + ((most - bounds.least) / bounds.step + 1e-9).floor() * bounds.step;
    }
    let lines = at(most);
    if fits(&lines) {
        return Some(lines);
    }
    let (mut low, mut high) = (0u32, ((most - bounds.least) / bounds.step).ceil() as u32);
    while low + 1 < high {
        let middle = low.midpoint(high);
        if fits(&at(bounds.least + f64::from(middle) * bounds.step)) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(at(bounds.least + f64::from(low) * bounds.step))
}

/// Scale the text of `lines` and size them again. The second value is the content of the
/// lines with its new sizes, or `None` when no line changes.
pub(super) fn fit(
    lines: &mut [InlineLine],
    tokens: &[InlineToken],
    width: Option<f64>,
    floats: &[FloatRect],
    floor: f64,
    strut: Option<InlineStrut>,
) -> Option<Vec<InlineToken>> {
    let plan = tokens.first()?.fit.as_ref()?;
    if plan.rule.bounds.is_some() {
        return None;
    }
    let width = width.filter(|width| width.is_finite() && *width > 0.0)?;
    // Chrome does not fit lines beside a float.
    if !floats.is_empty() || tokens[0].exclusion.is_some() {
        return None;
    }
    let scales: Vec<Option<f64>> = lines
        .iter()
        .map(|line| scale_of(line, tokens, width, &plan.rule))
        .collect();
    let same = (plan.rule.lines == Lines::Consistent)
        .then(|| scales.iter().flatten().copied().reduce(f64::min));
    let mut last: Option<Fitted> = None;
    for (line, scale) in lines.iter_mut().zip(scales) {
        let scale = match (plan.rule.lines, same) {
            (Lines::Each, _) if line.last => None,
            (_, Some(same)) => same,
            (_, None) => scale,
        };
        let Some(scale) = scale.filter(|scale| *scale != 1.0) else {
            continue;
        };
        if last.as_ref().is_none_or(|last| last.scale != scale) {
            last = Some(plan.at(scale));
        }
        line.fitted.clone_from(&last);
    }
    lines
        .iter()
        .any(|line| line.fitted.is_some())
        .then_some(())?;
    let fitted = scaled(tokens, lines).into_owned();
    let mut down = 0.0;
    for line in lines {
        line.y += down;
        let Some(scale) = line.fitted.as_ref().map(|fitted| fitted.scale) else {
            continue;
        };
        for entry in &mut line.entries {
            let before = entry.clone();
            // The letter spacing keeps its size, and so does the part that the end leaves out.
            let kept = entry
                .token
                .map_or(0.0, |token| glyph_space::end_spacing(&tokens[token], entry));
            entry.start_change *= scale;
            entry.end_change = (entry.end_change + kept) * scale - kept;
            entry.hyphen *= scale;
            let Some(token) = entry.token else {
                continue;
            };
            let sum = |token: &InlineToken, entry: &InlineLineEntry| -> f64 {
                let widths = token.segments.iter();
                widths.map(|part| token.segment_width(part, entry)).sum()
            };
            let change = sum(&fitted[token], entry) - sum(&tokens[token], &before);
            entry.width += change;
            line.width += change;
        }
        let before = line.line_height;
        line.measure(&fitted, floor, strut.map(|strut| strut.at(scale)));
        down += line.line_height - before;
    }
    Some(fitted)
}

/// The tokens with the sizes they have on their lines.
pub(super) fn scaled<'a>(
    tokens: &'a [InlineToken],
    lines: &[InlineLine],
) -> Cow<'a, [InlineToken]> {
    if lines.iter().all(|line| line.fitted.is_none()) {
        return Cow::Borrowed(tokens);
    }
    let mut out = tokens.to_vec();
    for line in lines {
        let Some(fitted) = &line.fitted else {
            continue;
        };
        for entry in &line.entries {
            if let Some(token) = entry.token.or(entry.end) {
                scale_token(&mut out[token], fitted);
            }
        }
    }
    Cow::Owned(out)
}

fn scale_token(token: &mut InlineToken, fitted: &Fitted) {
    let by = fitted.scale;
    let root = token.atomic;
    for index in 0..token.segments.len() {
        let grows = scales(token, &token.segments[index]);
        let segment = &mut token.segments[index];
        if let Some(place) = root
            .or(segment.item)
            .and_then(|item| fitted.places.get(item))
        {
            segment.place.rise = place.rise;
            segment.place.group = place.group;
            segment.place.around.clone_from(&place.around);
        }
        if root.is_some() {
            continue;
        }
        if grows {
            let fixed = spacing(segment);
            segment.width = (segment.width - fixed) * by + fixed;
            segment.glyph.after *= by;
        }
        segment.height *= by;
        segment.ascent *= by;
        let leading = segment.place.leading;
        (segment.layout_ascent, segment.layout_descent) = leading.text(by);
        let font = &mut segment.style.font;
        font.size *= by;
        font.fit_scale = Some(font.fit_scale.unwrap_or(1.0) * by);
        segment.style.line_height = leading.line_height(by);
        segment.place.marks = segment.place.marks.map(|marks| marks.at(by));
        segment.break_widths.clear();
    }
    if root.is_none() {
        token.width = token.segments.iter().map(|segment| segment.width).sum();
        if let Some((_, width)) = &mut token.hyphen {
            *width *= by;
        }
        if let Some(first) = token.segments.first() {
            let (ascent, descent) = first.place.leading.text(by);
            token.line_height = ascent + descent;
        }
    }
}
