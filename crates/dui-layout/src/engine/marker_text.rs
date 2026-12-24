//! The text of list markers that stand outside of their item.

use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class};

/// Whether a marker is a drawn shape and not text (CSS Counter Styles 3 §6.2 and §6.3).
pub(super) fn drawn(counter_style: &str) -> bool {
    matches!(
        counter_style,
        "disc" | "circle" | "square" | "disclosure-open" | "disclosure-closed"
    )
}

/// The text of a marker as one piece that shows its parts in the right order.
pub(super) fn seen(text: &str, right_to_left: bool) -> String {
    let leftward = |ch: char| matches!(bidi_class(ch), BidiClass::R | BidiClass::AL);
    if right_to_left {
        seen_from_the_right(text)
    } else if text.starts_with(leftward) {
        // The suffix of a Hebrew number stands right of it in a left-to-right list. A
        // left-to-right mark says so to the font system.
        format!("\u{200e}{text}")
    } else {
        text.to_owned()
    }
}

/// The text of a marker in a right-to-left list item in the order it is seen (UAX #9): the
/// number of `1. ` stands at the right and its suffix to the left of it. Letters that run to
/// the left themselves stay in reading order, because the font system turns each of their
/// words around.
fn seen_from_the_right(text: &str) -> String {
    let info = BidiInfo::new(text, Some(Level::rtl()));
    let Some(paragraph) = info.paragraphs.first() else {
        return text.to_owned();
    };
    let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
    let mut seen = String::with_capacity(text.len());
    for run in runs {
        let part = &text[run.clone()];
        if levels[run.start].is_ltr() {
            seen.push_str(part);
            continue;
        }
        let leftward = |ch: char| {
            matches!(
                bidi_class(ch),
                BidiClass::R | BidiClass::AL | BidiClass::NSM
            )
        };
        let mut words: Vec<(bool, String)> = Vec::new();
        for ch in part.chars() {
            let letter = leftward(ch);
            match words.last_mut() {
                Some((true, word)) if letter => word.push(ch),
                _ => words.push((letter, ch.to_string())),
            }
        }
        for (_, word) in words.into_iter().rev() {
            seen.push_str(&word);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::{seen, seen_from_the_right};

    #[test]
    fn a_suffix_stands_to_the_left_of_its_number() {
        assert_eq!(seen_from_the_right("1. "), " .1");
        assert_eq!(seen_from_the_right("12) "), " )12");
        assert_eq!(seen_from_the_right("\u{5d9}\u{5d0}. "), " .\u{5d9}\u{5d0}");
        assert_eq!(seen_from_the_right("iv. "), " .iv");
    }

    #[test]
    fn a_hebrew_number_of_a_left_to_right_list_keeps_its_suffix_at_the_right() {
        assert_eq!(seen("\u{5d0}. ", false), "\u{200e}\u{5d0}. ");
        assert_eq!(seen("1. ", false), "1. ");
        assert_eq!(seen("1. ", true), " .1");
    }
}
