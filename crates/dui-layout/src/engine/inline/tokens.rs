//! Measures tokens and breaks the ones that are wider than their line.

use super::{
    items::{InlineChar, InlineItem, InlineSegment, InlineToken, ReplacedInline},
    white_space::wrapping_space,
};
use crate::{
    engine::{
        glyph_space, inline_align, leaf_context::FloatRect, ruby, text_rules,
        text_style::effective_line_height,
    },
    measure::{TextMeasurer, TextStyle},
};

/// Gives the token of a replaced box this content size.
pub(in crate::engine) fn size_replaced_token(
    token: &mut InlineToken,
    replaced: ReplacedInline,
    (width, height): (f64, f64),
) {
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
        let (width, height) = replaced.size_in(containing);
        size_replaced_token(token, replaced, (width, height));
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
                joined_in_parts: token.joined_in_parts && chunk_index == 0,
                tail: false,
                atomic: None,
                contribution: None,
                // Only the end of the word keeps its soft hyphen.
                hyphen: (chunk_index == last_chunk)
                    .then(|| token.hyphen.clone())
                    .flatten(),
                tab: None,
                segments,
                width,
                line_height: token.line_height,
                space: false,
                flush_suffix: false,
                preserved_space: false,
                pretty: false,
                balance: None,
                fit: token.fit.clone().filter(|_| chunk_index == 0),
                overhang: Default::default(),
                exclusion: token.exclusion.clone().filter(|_| chunk_index == 0),
                unsupported_word_break: false,
                unknown_mark: false,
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

/// How many of the characters at the start are drawn as one segment.
fn segment_length(chars: &[InlineChar], inside: &[bool]) -> usize {
    let first = &chars[0];
    let alone = |part: &InlineChar| {
        part.tab.is_some() || part.edge.is_some() || part.rules.marks.mark(part.ch, 0.0).is_some()
    };
    if alone(first) {
        return 1;
    }
    let joined = chars.windows(2).enumerate().take_while(|(at, pair)| {
        let [last, next] = pair else { return false };
        !alone(next)
            && next.item == first.item
            && next.node_id == first.node_id
            && next.list_marker == first.list_marker
            && next.style == first.style
            && next.bidi == first.bidi
            && last.glyph.joins(next.glyph)
            && (first.list_marker
                || glyph_space::expand_alike(last.ch, next.ch)
                || inside.get(at + 1) == Some(&true))
    });
    1 + joined.count()
}

/// The widths of the start of the text up to each character, for text that may break inside a
/// word. It is empty for text that may not.
fn break_widths(text: &str, style: &TextStyle, measurer: &mut dyn TextMeasurer) -> Vec<f64> {
    if !matches!(style.overflow_wrap.as_str(), "break-word" | "anywhere")
        || style.font.letter_spacing != 0.0
        || !text.is_ascii()
    {
        return Vec::new();
    }
    let mut widths = Vec::with_capacity(text.len() + 1);
    widths.push(0.0);
    if let Some(advance) = measurer.uniform_ascii_advance(text, style) {
        // Accumulate in the same order as full-run measurement.
        let mut sum = 0.0;
        for _ in text.bytes() {
            sum += advance;
            widths.push(sum);
        }
    } else if style.overflow_wrap == "anywhere" && text.len() > 1024 {
        // Nonuniform advances need repeated prefix shaping. Bound
        // that quadratic work and leave the intrinsic width unknown.
        widths.clear();
    } else {
        for end in 1..=text.len() {
            widths.push(measurer.measure(&text[..end], style, None).width);
        }
    }
    widths
}

/// The line builder already keeps an item ID on each split
/// fragment. Only split a plain inline when no item edge, atomic
/// sizing or nested container has to be redistributed.
fn plain_item(item: &InlineItem, style: &TextStyle) -> bool {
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
}

/// The space above and below the baseline that a run of text takes on its line.
struct RunLeading {
    ascent: f64,
    descent: f64,
    leading: inline_align::Leading,
}

/// `natural` is the height and ascent of the run without a line height of its own.
fn run_leading(
    run: &str,
    first: &InlineChar,
    (natural_height, natural_ascent): (f64, f64),
    measurer: &mut dyn TextMeasurer,
) -> RunLeading {
    let style = &first.style;
    let shaped_metrics = measurer
        .shaped_font_metrics(run, style)
        .unwrap_or((natural_ascent, (natural_height - natural_ascent).max(0.0)));
    let font_metrics = measurer.first_available_font_metrics(style);
    // Blink uses integral font ascent/descent metrics when
    // distributing half-leading. The rounding is observable with
    // mixed proportional and monospace runs: fractional raw metrics
    // would either erase or exaggerate the line-box expansion.
    let rounded = |(ascent, descent): (f64, f64)| (ascent.round(), descent.round());
    let (first_metrics, (ascent, descent)) = if let Some(line_height) = style.line_height {
        let share = first.rules.leading_share;
        let metrics = share.around(font_metrics.unwrap_or(shaped_metrics));
        let leading = text_rules::leading(metrics.0, metrics.1, line_height, share);
        (metrics, leading)
    } else {
        (font_metrics.map_or(shaped_metrics, rounded), shaped_metrics)
    };
    RunLeading {
        ascent,
        descent,
        leading: inline_align::Leading::new(
            first_metrics,
            style.line_height,
            first.rules.relative_line_height,
            first.rules.leading_share,
            (ascent, descent),
        ),
    }
}

/// Only a stand-alone graphic mark changes the style. A tab keeps its stop.
fn marked_style(
    first: &InlineChar,
    mut width: f64,
    height: f64,
) -> (crate::engine::shared_style::SharedStyle, f64) {
    let mut drawn = first.style.clone();
    if first.edge.is_none()
        && let Some(mark) = first.rules.marks.mark(first.ch, height)
    {
        if first.tab.is_none() {
            width = mark.advance(first.style.font.size);
        }
        drawn.change(|style| style.font.glyphs.get_or_insert_default().mark = Some(mark));
    }
    (drawn, width)
}

/// Measures characters that are drawn as one segment. `x` is where the segment starts in its
/// token.
fn measured_segment(
    items: &[InlineItem],
    chars: &[InlineChar],
    space: bool,
    x: f64,
    measurer: &mut dyn TextMeasurer,
) -> InlineSegment {
    let first = &chars[0];
    let style: &TextStyle = &first.style;
    let item = first.item.map(|item| &items[item]);
    let text: String = chars
        .iter()
        .filter(|part| part.edge.is_none())
        .map(|part| part.rules.shown(part.ch))
        .collect();
    let measure_style = if space {
        first.style.preserved()
    } else {
        style
    };
    // A preserved tab has space metrics but no glyph of its own.
    // Atomic inline content establishes its own local tab origin.
    // A box edge and a preserved line break have the font's line metrics and no glyph.
    let line_break = !text.is_empty()
        && text
            .chars()
            .all(|ch| matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}'));
    let run = if first.tab.is_some()
        || first.edge.is_some()
        || line_break
        || first.rules.marks.mark(first.ch, 0.0).is_some()
    {
        " "
    } else {
        &text
    };
    let measured = measurer.measure(run, measure_style, None);
    let object = text == "\u{fffc}" && item.is_some_and(|item| item.atomic);
    let width = if let Some(edge) = first.edge {
        edge
    } else if line_break {
        0.0
    } else if let Some(tab) = &first.tab {
        tab.advance(x)
    } else if object {
        0.0
    } else {
        measured.width
    };
    let glyph = chars[chars.len() - 1].glyph;
    let natural = if style.line_height.is_some() {
        let natural = measurer.measure(run, first.style.natural(), None);
        (natural.height, natural.ascent)
    } else {
        (measured.height, measured.ascent)
    };
    let (drawn, width) = marked_style(first, width, natural.0);
    let leading = run_leading(run, first, natural, measurer);
    // Emphasis marks over or under the text may need more room than the leading.
    let marks = first
        .rules
        .emphasis
        .filter(|_| !space && !run.trim().is_empty())
        .map(|under| {
            let reach = ruby::em_box(style, measurer);
            text_rules::Marks::of(under, style.font.size, reach)
        });
    let break_widths = if !space && item.is_none_or(|item| plain_item(item, style)) {
        break_widths(&text, measure_style, measurer)
    } else {
        Vec::new()
    };
    InlineSegment {
        bidi: first.bidi,
        place: inline_align::Placement {
            flat: first.edge.is_some(),
            side: first.side,
            marks,
            leading: leading.leading,
            ..Default::default()
        },
        item: first.item,
        node_id: first.node_id.clone(),
        list_marker: first.list_marker,
        text,
        width: width + glyph.after,
        height: if style.line_height.is_none() {
            measured.height
        } else {
            style.font.size * 1.2
        },
        ascent: measured.ascent,
        layout_ascent: leading.ascent,
        layout_descent: leading.descent,
        style: drawn,
        break_widths,
        glyph,
    }
}

/// Justification can give the base and its modifier different expansion
/// classes. A change of class inside one grapheme must not split shaping.
fn inside_graphemes(chars: &[InlineChar]) -> Vec<bool> {
    use unicode_segmentation::UnicodeSegmentation;
    if !chars
        .windows(2)
        .any(|p| !glyph_space::expand_alike(p[0].ch, p[1].ch))
    {
        return Vec::new();
    }
    let text: String = chars.iter().map(|part| part.ch).collect();
    text.graphemes(true)
        .flat_map(|g| g.chars().enumerate().map(|(i, _)| i != 0))
        .collect()
}

pub(in crate::engine) fn measured_token(
    items: &[InlineItem],
    chars: &[InlineChar],
    measurer: &mut dyn TextMeasurer,
    space: bool,
) -> InlineToken {
    let mut segments: Vec<InlineSegment> = Vec::new();
    let mut normal_line_height: f64 = 0.0;
    let mut x = 0.0;
    let inside = inside_graphemes(chars);
    let mut rest = chars;
    while !rest.is_empty() {
        let offsets = inside.get(chars.len() - rest.len()..).unwrap_or_default();
        let (run, after) = rest.split_at(segment_length(rest, offsets));
        let segment = measured_segment(items, run, space, x, measurer);
        x += segment.width;
        if segment.style.line_height.is_none() {
            normal_line_height = normal_line_height.max(segment.height);
        }
        segments.push(segment);
        rest = after;
    }
    InlineToken {
        joined: false,
        joined_in_parts: false,
        tail: false,
        atomic: None,
        contribution: None,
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
            .fold(normal_line_height, f64::max),
        hard_break: chars
            .iter()
            .any(|part| matches!(part.ch, '\n' | '\r' | '\u{2028}' | '\u{2029}')),
        pretty: false,
        balance: None,
        fit: None,
        exclusion: None,
        overhang: Default::default(),
        keeps: 0.0,
        unhyphenated: chars.iter().any(|part| part.rules.unhyphenated),
        unknown_mark: chars
            .iter()
            .any(|part| part.edge.is_none() && part.rules.marks.unknown(part.ch)),
        unsupported_word_break: chars
            .iter()
            .any(|part| part.break_all && !part.ch.is_ascii()),
        flush_suffix: false,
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
///
/// `phrases` keeps the phrases of the text whole.
pub(in crate::engine) fn unit_end(tokens: &[InlineToken], start: usize, phrases: bool) -> usize {
    let mut end = start + 1;
    for (index, token) in tokens.iter().enumerate().skip(start + 1) {
        if token.stays() {
            continue;
        }
        let joined = if phrases {
            token.joined
        } else {
            token.joined_in_parts
        };
        if token.hard_break || !joined {
            break;
        }
        if !token.collapsible_space() {
            end = index + 1;
        }
    }
    end
}

/// The advance of `tokens` set after each other from `x`.
pub(in crate::engine) fn advance_from(tokens: &[InlineToken], x: f64) -> f64 {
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
