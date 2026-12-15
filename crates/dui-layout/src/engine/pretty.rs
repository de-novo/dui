//! CSS Text 4 leaves selection among legal soft breaks to the engine.
//! Improve an isolated last word without inventing new breaks or remeasuring
//! strings. Intrinsic sizing, positioned fragments and inline bounds use the
//! same line builder.
use super::*;

// Only accept a resolved wrapping mode from the same winning shorthand.
// Competing or unsupported styles remain in the model.
pub(super) fn eligible(
    element: &sm::Element,
    items: &[InlineItem],
    tokens: &[InlineToken],
) -> bool {
    let mut declarations = element.unmodeled_style.iter().filter(|s| {
        matches!(
            s.css_property.as_str(),
            "text-wrap" | "text-wrap-style" | "text-wrap-mode"
        )
    });
    let Some(winner) = declarations.next() else {
        return false;
    };
    if winner.css_property != "text-wrap" || declarations.next().is_some() {
        return false;
    }
    let value = winner
        .text
        .split_once(':')
        .map_or(winner.text.as_str(), |(_, v)| v)
        .trim()
        .trim_end_matches(';')
        .trim()
        .to_ascii_lowercase();
    if value.strip_suffix("!important").unwrap_or(&value).trim() != "pretty" {
        return false;
    }
    let mut modes = element
        .style
        .iter()
        .filter(|s| s.property == sm::StyleProperty::WhiteSpace);
    let Some(mode) = modes.next() else {
        return false;
    };
    modes.next().is_none()
        && mode.when.is_none()
        && mode.from.text == winner.text
        && mode.from.syntax == winner.syntax
        && mode.from.location == winner.location
        && matches!(&mode.value, sm::StyleValue::Keyword {value} if value == "normal")
        && items.iter().all(|item| {
            !item.atomic
                && item.display == "inline"
                && item.unresolved.is_empty()
                && item.replaced.is_none()
                && item.position.as_deref().is_none_or(|p| p == "static")
                && item
                    .vertical_align
                    .as_deref()
                    .is_none_or(|v| v == "baseline")
        })
        && tokens.iter().all(|t| {
            (!t.hard_break || items.is_empty())
                && !t.preserved_space
                && !t.unsupported_word_break
                && t.replaced.is_none()
                && t.width.is_finite()
                && t.width >= 0.0
                && t.segments.iter().all(|s| {
                    s.style.white_space == "normal"
                        && s.style.overflow_wrap == "normal"
                        && s.style
                            .line_height
                            .is_some_and(|h| h.is_finite() && h > 0.0)
                })
        })
}

pub(super) fn finish(lines: &mut [InlineLine], tokens: &[InlineToken], floor: f64) {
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
    let space = tokens[w + 1].width;
    let next_width = word.width + space + last.width;
    let prior_width = previous.width - gap.width - word.width;
    if next_width > last.available_width
        || prior_width <= 0.0
        || (prior_width - next_width).abs() >= (previous.width - last.width).abs()
    {
        return;
    }
    last.entries = vec![
        word.clone(),
        InlineLineEntry {
            token: Some(w + 1),
            width: space,
        },
        end.clone(),
    ];
    previous.entries.truncate(previous.entries.len() - 2);
    previous.width = prior_width;
    last.width = next_width;
    previous.line_height = inline_entries_line_height(&previous.entries, tokens, floor);
    last.line_height = inline_entries_line_height(&last.entries, tokens, floor);
    last.y = previous.y + previous.line_height;
}
