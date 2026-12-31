//! CSS Text 4 leaves selection among legal soft breaks to the engine.
//! Improve an isolated last word without inventing new breaks or remeasuring
//! strings. Intrinsic sizing, positioned fragments and inline bounds use the
//! same line builder.
use super::{
    content_box::layout_content_width,
    glyph_space,
    inline::{
        items::{InlineItem, InlineLineEntry, InlineToken},
        line_box::{InlineLine, InlineStrut},
        tokens::{advance_from, unit_end},
    },
    output::LayoutError,
    style_values::keyword,
    tree_build::builder::Builder,
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;

const BROKEN_WORD: &str =
    "lineBreakStrategy: line-break strategy pretty is not supported beside a break inside a word";

fn simple_inline_content(items: &[InlineItem], tokens: &[InlineToken]) -> bool {
    items.iter().all(|item| {
        !item.atomic
            && item.display == "inline"
            // Paint uncertainty stays on the inline box but cannot change
            // legal breaks or advances. Unknown reasons still block proof.
            && item.unresolved.iter().all(|entry| {
                crate::unresolved_entry_property(entry)
                    .is_some_and(|property| !crate::property_affects_geometry(property))
            })
            && item.replaced.is_none()
            && item.position.as_deref().is_none_or(|p| p == "static")
            && item
                .vertical_align
                .as_deref()
                .is_none_or(|v| v == "baseline")
    }) && tokens.iter().all(|t| {
        (!t.hard_break || items.is_empty())
            && !t.preserved_space
            && !t.unsupported_word_break
            && t.replaced.is_none()
            && t.width.is_finite()
            && t.width >= 0.0
            && t.segments.iter().all(|s| {
                s.style.white_space == "normal"
                    // `break-word` acts only on a word wider than its line, which
                    // `report` finds. `anywhere` changes the min-content width too.
                    && matches!(s.style.overflow_wrap.as_str(), "normal" | "break-word")
                    && match s.style.line_height {
                        Some(height) => height.is_finite() && height > 0.0,
                        // `normal`: every line of plain text takes its height from one font.
                        None => items.is_empty(),
                    }
            })
    })
}

pub(super) fn eligible(
    style: &ComputedStyle,
    items: &[InlineItem],
    tokens: &[InlineToken],
) -> bool {
    keyword(&style.values, sm::StyleProperty::LineBreakStrategy) == Some("pretty")
        && keyword(&style.values, sm::StyleProperty::WhiteSpace).unwrap_or("normal") == "normal"
        && simple_inline_content(items, tokens)
}

pub(super) fn finish(
    lines: &mut [InlineLine],
    tokens: &[InlineToken],
    floor: f64,
    strut: Option<InlineStrut>,
) {
    let [.., previous, last] = lines else { return };
    // A hyphen or adjacent punctuation can produce more than one token
    // per word. Only move a whole word between two ordinary spaces.
    let [end] = last.entries.as_slice() else {
        return;
    };
    let [.., gap, word] = previous.entries.as_slice() else {
        return;
    };
    let (Some(g), Some(w), Some(e)) = (gap.token, word.token, end.token) else {
        return;
    };
    if previous.entries.len() < 5
        || !tokens[g].space
        || tokens[w].space
        || tokens[e].space
        || w + 2 != e
        || !tokens[w + 1].space
        || g + 1 != w
    {
        return;
    }
    // The word no longer ends a line, and the text before it does.
    let mut word = word.clone();
    let mut prior_width = previous.width - gap.width - word.width;
    word.width -= std::mem::take(&mut word.end_change);
    let mut kept = previous.entries[..previous.entries.len() - 2].to_vec();
    glyph_space::end_line(
        &mut kept,
        &mut prior_width,
        tokens,
        previous.available_width,
    );
    let space = tokens[w + 1].width;
    let next_width = word.width + space + last.width;
    if next_width > last.available_width
        || prior_width <= 0.0
        || (prior_width - next_width).abs() >= (previous.width - last.width).abs()
    {
        return;
    }
    last.entries = vec![word, InlineLineEntry::new(Some(w + 1), space), end.clone()];
    previous.entries = kept;
    previous.width = prior_width;
    last.width = next_width;
    previous.measure(tokens, floor, strut);
    last.measure(tokens, floor, strut);
    last.y = previous.y + previous.line_height;
}

/// Notes the boxes where `overflow-wrap: break-word` has to break inside a word. Chrome chooses
/// the lines around such a break together with it, which `finish` does not. A box whose every
/// word fits its line has the lines of `overflow-wrap: normal` (Chrome 159).
pub(super) fn report(builder: &mut Builder<'_>) -> Result<(), LayoutError> {
    for record in &mut builder.records {
        let tokens = &record.inline_tokens;
        let breaks_words = |token: &InlineToken| {
            let mut segments = token.segments.iter();
            segments.any(|segment| segment.style.overflow_wrap == "break-word")
        };
        if !tokens.first().is_some_and(|token| token.pretty) || !tokens.iter().any(breaks_words) {
            continue;
        }
        let layout = builder
            .tree
            .layout(record.taffy)
            .map_err(|error| LayoutError(error.to_string()))?;
        let width = layout_content_width(layout);
        let fits = |start: usize| {
            let word = &tokens[start..unit_end(tokens, start, false)];
            advance_from(word, 0.0) <= width + 0.01
        };
        let words = tokens.iter().enumerate();
        let mut words = words.filter(|(_, token)| !token.space && !token.hard_break);
        if !words.all(|(start, _)| fits(start)) {
            record.unresolved.push(BROKEN_WORD.to_owned());
        }
    }
    Ok(())
}
