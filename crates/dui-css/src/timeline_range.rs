//! `animation-range` as a part of its timeline (Scroll-driven Animations 1 §4.2).

use dui_core::source_model::animation::TimelineRange;

/// One side of the range of an animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RangeEdge {
    /// The start or the end of the timeline.
    Normal,
    Fraction(f64),
    /// A length, or a named part of the way of a view: it depends on boxes.
    NeedsLayout,
}

const NAMES: [&str; 6] = [
    "cover",
    "contain",
    "entry",
    "exit",
    "entry-crossing",
    "exit-crossing",
];

/// The edges of a list of `animation-range-start` or `animation-range-end` values.
pub(crate) fn edges(raw: &str) -> Option<Vec<RangeEdge>> {
    let items = crate::evaluation::split_top_level(raw, ',')?.into_iter();
    items.map(|item| edge(&words(item))).collect()
}

/// The value the shorthand `animation-range` gives to one side, as a list of its own.
pub fn side(shorthand: &str, longhand: &str) -> Option<String> {
    let items = crate::evaluation::split_top_level(shorthand, ',')?;
    let sides: Option<Vec<String>> = (items.into_iter())
        .map(|item| {
            let words = words(item);
            let named = |word: &String| NAMES.contains(&word.as_str());
            let first = usize::from(words.first().is_some_and(named));
            let has_offset = words
                .get(first)
                .is_some_and(|word| first == 0 || is_offset(word));
            let (start, end) = words.split_at(first + usize::from(has_offset));
            match (longhand, start.first()?, end) {
                ("animation-range-start", ..) => Some(start.join(" ")),
                (_, name, []) if NAMES.contains(&name.as_str()) => Some(name.clone()),
                (_, _, []) => Some("normal".into()),
                _ => Some(end.join(" ")),
            }
        })
        .collect();
    sides.map(|sides| sides.join(","))
}

/// The part of the timeline between two edges. `None` when it depends on boxes.
pub(crate) fn range(start: RangeEdge, end: RangeEdge) -> Option<Option<TimelineRange>> {
    let place = |edge, normal| match edge {
        RangeEdge::Normal => Some(normal),
        RangeEdge::Fraction(place) => Some(place),
        RangeEdge::NeedsLayout => None,
    };
    let range = TimelineRange {
        start: place(start, 0.0)?,
        end: place(end, 1.0)?,
    };
    let whole = (start, end) == (RangeEdge::Normal, RangeEdge::Normal);
    Some((!whole).then_some(range))
}

fn words(item: &str) -> Vec<String> {
    let words = crate::animation::css_words(item).into_iter();
    words.map(|word| word.to_ascii_lowercase()).collect()
}

fn is_offset(word: &str) -> bool {
    word.ends_with(')')
        || word.starts_with(|first: char| first.is_ascii_digit() || "+-.".contains(first))
}

fn edge(words: &[String]) -> Option<RangeEdge> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let percentage = |word: &str| {
        let share = word.strip_suffix('%')?.parse::<f64>().ok()?;
        share
            .is_finite()
            .then_some(RangeEdge::Fraction(share / 100.0))
    };
    match words[..] {
        ["normal"] => Some(RangeEdge::Normal),
        [offset] if is_offset(offset) => Some(percentage(offset).unwrap_or(RangeEdge::NeedsLayout)),
        [name] | [name, _] if NAMES.contains(&name) => Some(RangeEdge::NeedsLayout),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{RangeEdge as E, edges, range, side};

    #[test]
    fn the_shorthand_gives_each_side_its_value() {
        let sides = |raw| {
            ["animation-range-start", "animation-range-end"]
                .map(|name| side(raw, name).expect("a side"))
        };
        // Scroll-driven Animations 1 §4.2.3: a start alone sets the end to the same name.
        assert_eq!(sides("20% 80%"), ["20%", "80%"]);
        assert_eq!(sides("20%"), ["20%", "normal"]);
        assert_eq!(sides("entry"), ["entry", "entry"]);
        assert_eq!(sides("entry 10% exit"), ["entry 10%", "exit"]);
        assert_eq!(
            sides("cover 0% cover 50%, normal"),
            ["cover 0%,normal", "cover 50%,normal"]
        );
    }

    #[test]
    fn percentages_are_parts_of_the_timeline_and_the_rest_needs_boxes() {
        let edge = |raw| edges(raw).and_then(|edges| edges.first().copied());
        assert_eq!(edge("25%"), Some(E::Fraction(0.25)));
        assert_eq!(edge("100px"), Some(E::NeedsLayout));
        assert_eq!(edge("exit 10%"), Some(E::NeedsLayout));
        assert_eq!(edge("sideways"), None);
        let whole = range(E::Normal, E::Normal).expect("a known range");
        assert_eq!(whole, None);
        let part = range(E::Fraction(0.2), E::Normal)
            .flatten()
            .expect("a range");
        assert_eq!((part.start, part.end), (0.2, 1.0));
        assert_eq!(range(E::NeedsLayout, E::Normal), None);
    }
}
