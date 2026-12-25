//! Kerning between letters that are measured apart. A browser shapes text of one font as one
//! run, also across inline boxes, so a font's kerning applies between the last letter of one
//! box and the first of the next (CSS Text 3 §7.3).

use super::{
    inline::items::{InlineItem, InlineSegment, InlineToken},
    shared_style::SharedStyle,
};
use crate::measure::TextMeasurer;
use std::collections::BTreeMap;

/// Whether the boxes between two letters break the run (CSS Text 3 §7.3): one of them is not
/// on the baseline. A box with a margin, border or padding there has a segment for it.
fn separated(items: &[InlineItem], before: Option<usize>, after: Option<usize>) -> bool {
    let line = |mut item: Option<usize>| {
        let mut path = Vec::new();
        while let Some(index) = item {
            path.push(index);
            item = items[index].parent;
        }
        path
    };
    let (before, after) = (line(before), line(after));
    before
        .iter()
        .filter(|index| !after.contains(index))
        .chain(after.iter().filter(|index| !before.contains(index)))
        .any(|index| items[*index].align != super::inline_align::Align::default())
}

/// The letter pair where two pieces of text meet, if a font may kern it.
fn pair(before: &InlineSegment, after: &InlineSegment) -> Option<(char, char)> {
    // East Asian text is set solid, and its characters are measured one by one.
    let kerned = |ch: &char| {
        ch.is_ascii_punctuation()
            || matches!(ch, '\u{2010}'..='\u{2027}')
            || *ch < '\u{2e80}' && ch.is_alphanumeric()
    };
    let last = before.text.chars().next_back().filter(kerned)?;
    let first = after.text.chars().next().filter(kerned)?;
    let same = before.style.font == after.style.font && before.bidi == after.bidi;
    (same && !before.place.flat && !after.place.flat && !before.list_marker)
        .then_some((last, first))
}

/// Move the letters beside each piece of text as if the text were shaped in one run. As in
/// shaping, the first letter of a pair takes the change.
pub(super) fn kern_letters(
    items: &[InlineItem],
    tokens: &mut [InlineToken],
    measurer: &mut dyn TextMeasurer,
) {
    let mut known: BTreeMap<(char, char), Vec<(SharedStyle, f64)>> = BTreeMap::new();
    let mut last: Option<(usize, usize)> = None;
    for index in 0..tokens.len() {
        if tokens[index].atomic.is_some() || tokens[index].space || tokens[index].hard_break {
            last = None;
            continue;
        }
        for at in 0..tokens[index].segments.len() {
            let here = &tokens[index].segments[at];
            // An edge without a width does not part the text beside it.
            if here.place.flat && here.width == 0.0 {
                continue;
            }
            let previous = last.replace((index, at));
            let Some((token, segment)) = previous else {
                continue;
            };
            // A soft hyphen shows its hyphen between the two when a line ends there.
            let before = &tokens[token].segments[segment];
            let Some(letters) = pair(before, here) else {
                continue;
            };
            if separated(items, before.item, here.item) {
                continue;
            }
            let style = &before.style;
            let styles = known.entry(letters).or_default();
            let change = match styles.iter().find(|known| known.0.font == style.font) {
                Some(known) => known.1,
                None => {
                    let mut width = |text: &str| measurer.measure(text, style, None).width;
                    let (first, second) = letters;
                    let change = width(&format!("{first}{second}"))
                        - width(first.encode_utf8(&mut [0; 4]))
                        - width(second.encode_utf8(&mut [0; 4]));
                    // Smaller ones are rounding.
                    let change = if change.abs() > 0.01 { change } else { 0.0 };
                    styles.push((style.clone(), change));
                    change
                }
            };
            if change != 0.0 {
                tokens[token].segments[segment].width += change;
                tokens[token].width += change;
            }
        }
    }
}
