//! Measures tokens and breaks the ones that are wider than their line.

use super::{
    items::{InlineChar, InlineItem, InlineSegment, InlineToken},
    white_space::wrapping_space,
};
use crate::{
    engine::{
        glyph_space, inline_align, leaf_context::FloatRect, ruby, text_rules,
        text_style::effective_line_height,
    },
    measure::{TextMeasurer, TextStyle},
};

/// Resolve the symbolic percentage sizes of inline replaced boxes against the line's
/// containing block width. `None` (max-content) keeps the percentage-free size.
pub(super) fn fit_replaced_tokens(
    tokens: &[InlineToken],
    width: Option<f64>,
) -> std::borrow::Cow<'_, [InlineToken]> {
    let Some(containing) = width.filter(|width| width.is_finite()) else {
        return std::borrow::Cow::Borrowed(tokens);
    };
    let symbolic = |token: &InlineToken| {
        token.replaced.is_some_and(|replaced| {
            replaced.percent_width.is_some() || replaced.percent_max_width.is_some()
        })
    };
    if !tokens.iter().any(symbolic) {
        return std::borrow::Cow::Borrowed(tokens);
    }
    let containing = containing.max(0.0);
    let mut fitted = tokens.to_vec();
    for token in fitted.iter_mut().filter(|token| symbolic(token)) {
        let Some(replaced) = token.replaced else {
            continue;
        };
        let content = |fraction: f64| {
            let px = fraction * containing;
            if replaced.border_box {
                (px - replaced.horizontal_extras).max(0.0)
            } else {
                px
            }
        };
        let mut width = replaced.percent_width.map_or(replaced.width, content);
        if let Some(fraction) = replaced.percent_max_width {
            width = width.min(content(fraction));
        }
        let height = match replaced.ratio {
            Some(ratio) if replaced.height_auto => width / ratio,
            _ => replaced.height,
        };
        let outer_width = width + replaced.horizontal_extras;
        let outer_height = height + replaced.vertical_extras;
        let (margin_top, margin_bottom) = replaced.margins;
        let below = replaced.baseline.below(outer_height, margin_bottom);
        let (ascent, descent) = (outer_height - below + margin_top, below + margin_bottom);
        let rise = replaced.parent_rise + replaced.align.raise(ascent, descent);
        for segment in &mut token.segments {
            if segment.item.is_some() {
                segment.width = outer_width;
                segment.height = outer_height;
            }
            segment.layout_ascent = ascent;
            segment.layout_descent = descent;
            segment.place.top = Some(outer_height - below);
            segment.place.rise = rise;
        }
        token.width = token.segments.iter().map(|segment| segment.width).sum();
        token.line_height = (ascent + descent).max(0.0);
    }
    std::borrow::Cow::Owned(fitted)
}

pub(in crate::engine) fn has_anywhere(token: &InlineToken) -> bool {
    !token.space
        && !token.hard_break
        && token
            .segments
            .iter()
            .any(|s| !s.text.is_empty() && s.style.overflow_wrap == "anywhere")
}

// Emergency breaks affect min-content only for anywhere. Use the same
// advances as line splitting, including the widest character in a mixed run.
pub(in crate::engine) fn anywhere_min_width(token: &InlineToken) -> Option<f64> {
    if !has_anywhere(token)
        || !break_word_token_splittable(token)
        || token
            .segments
            .iter()
            .any(|s| s.style.overflow_wrap != "anywhere")
    {
        return None;
    }
    Some(
        token
            .segments
            .iter()
            .flat_map(|s| s.break_widths.windows(2))
            .map(|pair| (pair[1] - pair[0]).max(0.0))
            .fold(0.0, f64::max),
    )
}

fn break_word_token_splittable(token: &InlineToken) -> bool {
    !token.space
        && !token.hard_break
        && token.replaced.is_none()
        && token
            .segments
            .iter()
            .any(|segment| !segment.text.is_empty())
        && token.segments.iter().all(|segment| {
            (segment.item.is_none()
                || (token.segments.len() == 1 && segment.style.overflow_wrap == "anywhere"))
                && !segment.text.is_empty()
                && matches!(
                    segment.style.overflow_wrap.as_str(),
                    "break-word" | "anywhere"
                )
                && segment.style.font.letter_spacing == 0.0
                && segment.text.is_ascii()
                && segment.break_widths.len() == segment.text.chars().count() + 1
        })
}

fn split_break_word_token(token: &InlineToken, width: f64) -> Option<Vec<InlineToken>> {
    if !break_word_token_splittable(token) || token.width <= width + 0.01 {
        return None;
    }
    #[derive(Clone, Copy)]
    struct BreakUnit<'a> {
        segment_index: usize,
        ch: char,
        width: f64,
        segment: &'a InlineSegment,
    }
    let mut units = Vec::new();
    for (segment_index, segment) in token.segments.iter().enumerate() {
        for (index, ch) in segment.text.chars().enumerate() {
            let width = (segment.break_widths[index + 1] - segment.break_widths[index]).max(0.0);
            units.push(BreakUnit {
                segment_index,
                ch,
                width,
                segment,
            });
        }
    }
    if units.is_empty() {
        return None;
    }
    let mut chunks: Vec<Vec<BreakUnit<'_>>> = Vec::new();
    let mut current: Vec<BreakUnit<'_>> = Vec::new();
    let mut current_width = 0.0;
    for unit in units {
        if !current.is_empty() && current_width + unit.width > width + 0.01 {
            chunks.push(std::mem::take(&mut current));
            current_width = 0.0;
        }
        current_width += unit.width;
        current.push(unit);
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    if chunks.len() < 2 {
        return None;
    }
    let last_chunk = chunks.len() - 1;
    let out = chunks
        .into_iter()
        .enumerate()
        .map(|(chunk_index, chunk)| {
            let mut grouped: Vec<(usize, InlineSegment)> = Vec::new();
            for unit in chunk {
                if grouped
                    .last()
                    .is_some_and(|(segment_index, _)| *segment_index == unit.segment_index)
                    && let Some((_, last)) = grouped.last_mut()
                {
                    last.text.push(unit.ch);
                    last.width += unit.width;
                    continue;
                }
                // A narrow line can split every character. Copy only the
                // fragment metadata, never the entire word and prefix table.
                let source = unit.segment;
                let segment = InlineSegment {
                    bidi: source.bidi,
                    place: source.place.clone(),
                    item: source.item,
                    node_id: source.node_id.clone(),
                    list_marker: source.list_marker,
                    text: unit.ch.to_string(),
                    width: unit.width,
                    height: source.height,
                    ascent: source.ascent,
                    layout_ascent: source.layout_ascent,
                    layout_descent: source.layout_descent,
                    style: source.style.clone(),
                    break_widths: Vec::new(),
                    glyph: Default::default(),
                };
                grouped.push((unit.segment_index, segment));
            }
            let segments: Vec<InlineSegment> =
                grouped.into_iter().map(|(_, segment)| segment).collect();
            let width = segments.iter().map(|segment| segment.width).sum();
            InlineToken {
                joined: token.joined && chunk_index == 0,
                tail: false,
                atomic: None,
                // Only the end of the word keeps its soft hyphen.
                hyphen: (chunk_index == last_chunk)
                    .then(|| token.hyphen.clone())
                    .flatten(),
                tab: None,
                segments,
                width,
                line_height: token.line_height,
                space: false,
                preserved_space: false,
                pretty: false,
                balance: false,
                fit: token.fit.clone().filter(|_| chunk_index == 0),
                unsupported_word_break: false,
                unhyphenated: false,
                keeps: 0.0,
                hard_break: false,
                replaced: None,
            }
        })
        .collect::<Vec<_>>();
    Some(out)
}

/// Apply emergency chunks only after intrinsic sizing has determined a line
/// width. Floats make that width line-dependent and stay on the unbroken path.
pub(in crate::engine) fn prepare_inline_tokens<'a>(
    tokens: &'a [InlineToken],
    width: Option<f64>,
    no_wrap: bool,
    floats: &[FloatRect],
) -> std::borrow::Cow<'a, [InlineToken]> {
    let fitted = fit_replaced_tokens(tokens, width);
    let Some(width) = width.filter(|width| width.is_finite() && *width >= 0.0) else {
        return fitted;
    };
    if no_wrap || !floats.is_empty() {
        return fitted;
    }
    if !fitted
        .iter()
        .any(|token| token.width > width + 0.01 && break_word_token_splittable(token))
    {
        return fitted;
    }
    let mut out = Vec::new();
    for token in fitted.iter() {
        if let Some(chunks) = split_break_word_token(token, width) {
            out.extend(chunks);
        } else {
            out.push(token.clone());
        }
    }
    std::borrow::Cow::Owned(out)
}

pub(in crate::engine) fn measured_token(
    items: &[InlineItem],
    chars: &[InlineChar],
    measurer: &mut dyn TextMeasurer,
    space: bool,
) -> InlineToken {
    let mut segments = Vec::new();
    let mut measured_normal_line_height: f64 = 0.0;
    let mut local_x = 0.0;
    let mut start = 0usize;
    while start < chars.len() {
        let mut end = start + 1;
        while end < chars.len()
            && chars[start].tab.is_none()
            && chars[end].tab.is_none()
            && chars[start].edge.is_none()
            && chars[end].edge.is_none()
            && chars[end].item == chars[start].item
            && chars[end].node_id == chars[start].node_id
            && chars[end].list_marker == chars[start].list_marker
            && chars[end].style == chars[start].style
            && chars[end].bidi == chars[start].bidi
            && chars[end - 1].glyph.joins(chars[end].glyph)
            && (chars[start].list_marker
                || glyph_space::expand_alike(chars[end - 1].ch, chars[end].ch))
        {
            end += 1;
        }
        let text: String = chars[start..end]
            .iter()
            .filter(|part| part.edge.is_none())
            .map(|part| part.ch)
            .collect();
        let style = &chars[start].style;
        let whitespace_style;
        let measure_style = if space {
            whitespace_style = TextStyle {
                white_space: "pre".to_owned(),
                ..style.clone()
            };
            &whitespace_style
        } else {
            style
        };
        // A preserved tab has space metrics but no glyph of its own.
        // Atomic inline content establishes its own local tab origin.
        // A box edge and a preserved line break have the font's line metrics and no glyph.
        let line_break = !text.is_empty() && text.chars().all(|ch| matches!(ch, '\n' | '\r'));
        let run = if chars[start].tab.is_some() || chars[start].edge.is_some() || line_break {
            " "
        } else {
            &text
        };
        let mut measured = measurer.measure(run, measure_style, None);
        if text == "\u{fffc}" && chars[start].item.is_some_and(|item| items[item].atomic) {
            measured.width = 0.0;
        }
        if let Some(tab) = &chars[start].tab {
            measured.width = tab.advance(local_x);
        }
        if let Some(edge) = chars[start].edge {
            measured.width = edge;
        } else if line_break {
            measured.width = 0.0;
        }
        let glyph = chars[end - 1].glyph;
        measured.width += glyph.after;
        local_x += measured.width;
        if style.line_height.is_none() {
            measured_normal_line_height = measured_normal_line_height.max(measured.height);
        }
        let (natural_height, natural_ascent) = if style.line_height.is_some() {
            let natural_style = TextStyle {
                line_height: None,
                ..style.clone()
            };
            let natural = measurer.measure(run, &natural_style, None);
            (natural.height, natural.ascent)
        } else {
            (measured.height, measured.ascent)
        };
        let shaped_metrics = measurer
            .shaped_font_metrics(run, style)
            .unwrap_or((natural_ascent, (natural_height - natural_ascent).max(0.0)));
        let mut first_metrics = shaped_metrics;
        let (layout_ascent, layout_descent) = if let Some(line_height) = style.line_height {
            let (natural_ascent, natural_descent) = measurer
                .first_available_font_metrics(style)
                .unwrap_or(shaped_metrics);
            // Blink uses integral font ascent/descent metrics when
            // distributing half-leading. The rounding is observable with
            // mixed proportional and monospace runs: fractional raw metrics
            // would either erase or exaggerate the line-box expansion.
            let natural_ascent = natural_ascent.round();
            let natural_descent = natural_descent.round();
            first_metrics = (natural_ascent, natural_descent);
            text_rules::leading(
                natural_ascent,
                natural_descent,
                line_height,
                chars[start].rules.leading_share,
            )
        } else {
            shaped_metrics
        };
        if style.line_height.is_none()
            && let Some((ascent, descent)) = measurer.first_available_font_metrics(style)
        {
            first_metrics = (ascent.round(), descent.round());
        }
        let leading = inline_align::Leading::new(
            first_metrics,
            style.line_height,
            chars[start].rules.relative_line_height,
            chars[start].rules.leading_share,
            (layout_ascent, layout_descent),
        );
        // Emphasis marks over or under the text may need more room than the leading.
        let marks = chars[start]
            .rules
            .emphasis
            .filter(|_| !space && !run.trim().is_empty())
            .map(|under| {
                let reach = ruby::em_box(style, measurer);
                text_rules::Marks::of(under, style.font.size, reach)
            });
        // The line builder already keeps an item ID on each split
        // fragment. Only split a plain inline when no item edge, atomic
        // sizing or nested container has to be redistributed.
        let plain_run = chars[start].item.is_none_or(|index| {
            let item = &items[index];
            !item.atomic
                && item.container.is_none()
                && item.display == "inline"
                && item.unresolved.is_empty()
                && item.horizontal_start == 0.0
                && item.horizontal_end == 0.0
                && item.margin_left == 0.0
                && item.margin_right == 0.0
                && item.vertical_extras == 0.0
                && item.vertical_align.is_none()
                && !matches!(style.white_space.as_str(), "nowrap" | "pre")
        });
        let break_widths = if !space
            && plain_run
            && matches!(
                measure_style.overflow_wrap.as_str(),
                "break-word" | "anywhere"
            )
            && measure_style.font.letter_spacing == 0.0
            && text.is_ascii()
        {
            let mut widths = Vec::with_capacity(text.len() + 1);
            widths.push(0.0);
            if let Some(advance) = measurer.uniform_ascii_advance(&text, measure_style) {
                // Accumulate in the same order as full-run measurement.
                let mut sum = 0.0;
                for _ in text.bytes() {
                    sum += advance;
                    widths.push(sum);
                }
            } else if measure_style.overflow_wrap == "anywhere" && text.len() > 1024 {
                // Nonuniform advances need repeated prefix shaping. Bound
                // that quadratic work and leave the intrinsic width unknown.
                widths.clear();
            } else {
                for end in 1..=text.len() {
                    widths.push(measurer.measure(&text[..end], measure_style, None).width);
                }
            }
            widths
        } else {
            Vec::new()
        };
        segments.push(InlineSegment {
            bidi: chars[start].bidi,
            place: inline_align::Placement {
                flat: chars[start].edge.is_some(),
                side: chars[start].side,
                marks,
                leading,
                ..Default::default()
            },
            item: chars[start].item,
            node_id: chars[start].node_id.clone(),
            list_marker: chars[start].list_marker,
            text,
            width: measured.width,
            height: if style.line_height.is_none() {
                measured.height
            } else {
                style.font.size * 1.2
            },
            ascent: measured.ascent,
            layout_ascent,
            layout_descent,
            style: style.clone(),
            break_widths,
            glyph,
        });
        start = end;
    }
    InlineToken {
        joined: false,
        tail: false,
        atomic: None,
        hyphen: None,
        tab: if space && chars.len() == 1 {
            chars[0].tab.clone()
        } else {
            None
        },
        width: segments.iter().map(|segment| segment.width).sum(),
        line_height: chars
            .iter()
            .filter(|part| part.style.line_height.is_some())
            .map(|part| effective_line_height(&part.style))
            .fold(measured_normal_line_height, f64::max),
        hard_break: chars.iter().any(|part| part.ch == '\n' || part.ch == '\r'),
        pretty: false,
        balance: false,
        fit: None,
        keeps: 0.0,
        unhyphenated: chars.iter().any(|part| part.rules.unhyphenated),
        unsupported_word_break: chars
            .iter()
            .any(|part| part.break_all && !part.ch.is_ascii()),
        preserved_space: chars.iter().any(|part| {
            wrapping_space(part.ch)
                && part.ch != '\n'
                && part.ch != '\r'
                && matches!(
                    part.style.white_space.as_str(),
                    "pre" | "pre-wrap" | "break-spaces"
                )
        }),
        segments,
        space,
        replaced: None,
    }
}

/// The end of the unbreakable unit that starts at `start`: the tokens after it that no line
/// may end before. Places of out-of-flow boxes inside the unit belong to it.
pub(super) fn unit_end(tokens: &[InlineToken], start: usize) -> usize {
    let mut end = start + 1;
    for (index, token) in tokens.iter().enumerate().skip(start + 1) {
        if token.stays() {
            continue;
        }
        if token.hard_break || !token.joined {
            break;
        }
        if !token.collapsible_space() {
            end = index + 1;
        }
    }
    end
}

/// The advance of `tokens` set after each other from `x`.
pub(super) fn advance_from(tokens: &[InlineToken], x: f64) -> f64 {
    tokens
        .iter()
        .fold(0.0, |width, token| width + token.width_at(x + width))
}

/// Whether a line may end inside `tokens` other than at a forced break.
pub(in crate::engine) fn has_soft_break(tokens: &[InlineToken]) -> bool {
    let mut content = tokens.iter().filter(|token| !token.stays());
    let mut after_break = content.next().is_none_or(|first| first.hard_break);
    content.any(|token| {
        let soft = !after_break && !token.joined && !token.hard_break && !token.space;
        after_break = token.hard_break;
        soft
    })
}
