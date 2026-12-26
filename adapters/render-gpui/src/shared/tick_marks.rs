//! The marks along a slider or a level bar.
//!
//! Their size and their place under the track are those of Chrome's `<datalist>` marks. How
//! many there are and which are larger follow AppKit, measured on macOS 26
//! (`NSLevelIndicator.numberOfTickMarks`, `numberOfMajorTickMarks`): with at least two larger
//! marks every other mark loses a pixel at each end, and a mark is a larger one only when it
//! stands exactly where one of them belongs.

use super::{
    native_controls::{Pen, snapped, text_attribute},
    painter::SharedPainter,
    style_values::{Rect, Values, color_value, keyword, number},
};
use crate::literal_prop;
use gpui::{Bounds, Pixels, point, px, size};
use serde_json::Value;

pub(super) const PROPERTIES: &[&str] = &[
    "tickMarks",
    "tickMarkSide",
    "tickMarkPositions",
    "majorTickMarks",
];

/// The gap between a track and its marks, and the length of a mark, in CSS pixels.
const GAP: f32 = 3.0;
const LENGTH: f32 = 4.0;
/// What a mark loses at each end beside larger ones.
const LOST: f32 = 1.0;

/// One mark: its place from 0 to 1, and whether it has the full length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mark {
    at: f32,
    full: bool,
}

/// The marks a style asks for; `None` leaves them to the content.
pub(super) fn asked(values: &Values) -> Option<Vec<Mark>> {
    let places = match keyword(values, "tickMarkPositions") {
        None | Some("auto") => {
            let count = number(values, "tickMarks")?;
            even(count.max(0.0) as usize)
        }
        Some(places) => places
            .trim_matches('"')
            .split_ascii_whitespace()
            .filter_map(|place| place.parse::<f32>().ok())
            .filter(|place| (0.0..=1.0).contains(place))
            .collect(),
    };
    let larger = number(values, "majorTickMarks").map_or(0, |count| count.max(0.0) as usize);
    Some(marks(&places, larger))
}

/// Marks at equal steps from the start to the end, as `NSSlider.numberOfTickMarks` puts them:
/// one mark stands at the start.
fn even(count: usize) -> Vec<f32> {
    let steps = count.saturating_sub(1).max(1) as f32;
    (0..count).map(|index| index as f32 / steps).collect()
}

fn marks(places: &[f32], larger: usize) -> Vec<Mark> {
    // A plain web row keeps the full length until there are competing sizes.
    let full = |index| {
        larger < 2
            || places.len() == 1
            || dui_core::controls::is_major_tick(index, places.len(), larger)
    };
    places
        .iter()
        .enumerate()
        .map(|(index, at)| Mark {
            at: *at,
            full: full(index),
        })
        .collect()
}

/// The marks `marks` beside `track`. The first stands `inset` pixels inside its start, the last
/// as far inside its end.
pub(super) fn paint(track: Rect, inset: f32, marks: &[Mark], values: &Values, pen: &mut Pen) {
    let color = color_value(values, "color").unwrap_or(0x101010ff);
    let right_to_left = keyword(values, "writingDirection") == Some("rtl");
    let tall = pen.px(LENGTH);
    let under = track.bottom() + pen.px(GAP);
    let over = track.top() - pen.px(GAP) - tall;
    let rows: &[Pixels] = match keyword(values, "tickMarkSide") {
        Some("before") => &[over],
        Some("both") => &[over, under],
        _ => &[under],
    };
    let travel = track.size.width - pen.px(2.0 * inset);
    for mark in marks {
        let at = if right_to_left {
            1.0 - mark.at
        } else {
            mark.at
        };
        let left = (track.origin.x + pen.px(inset - 0.5) + travel * at).floor();
        let lost = if mark.full { px(0.0) } else { pen.px(LOST) };
        for top in rows {
            let area = Bounds {
                origin: point(left, *top + lost),
                size: size(pen.px(1.0), tall - lost * 2.0),
            };
            pen.rectangle(snapped(area), px(0.0), color);
        }
    }
}

impl SharedPainter<'_> {
    /// The marks of the values a slider suggests (HTML §4.10.5.1.13 `list`).
    pub(super) fn suggested_marks(&self, entry: &Value) -> Vec<Mark> {
        let Some(list) = text_attribute(entry, "list") else {
            return Vec::new();
        };
        let Some(options) = self.context.nodes.values().find(|node| {
            node.get("tag").and_then(Value::as_str) == Some("datalist")
                && text_attribute(node, "id").as_deref() == Some(list.as_str())
        }) else {
            return Vec::new();
        };
        let number = |name: &str| super::control_value::number(literal_prop(entry, name).as_ref());
        let min = number("min").unwrap_or(0.0);
        let max = number("max").unwrap_or(100.0).max(min);
        let places: Vec<f32> = crate::drawn_children(options)
            .filter_map(|option| {
                super::control_value::number(literal_prop(option, "value").as_ref()).or_else(|| {
                    crate::descendant_text(option)
                        .ok()
                        .and_then(|text| super::control_value::number(Some(&Value::String(text))))
                })
            })
            .filter(|value| (min..=max).contains(value))
            .map(|value| {
                if max > min {
                    ((value - min) / (max - min)) as f32
                } else {
                    0.0
                }
            })
            .collect();
        marks(&places, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;

    #[test]
    fn marks_of_a_style_have_equal_steps() {
        assert!(even(0).is_empty());
        assert_eq!(even(1), [0.0]);
        assert_eq!(even(5), [0.0, 0.25, 0.5, 0.75, 1.0]);
    }

    #[test]
    fn a_mark_is_larger_only_where_a_larger_one_belongs() {
        let larger = |count: usize, larger: usize| -> Vec<usize> {
            let marks = marks(&even(count), larger);
            (0..count).filter(|index| marks[*index].full).collect()
        };
        assert_eq!(larger(11, 3), [0, 5, 10]);
        assert_eq!(larger(11, 2), [0, 10]);
        assert_eq!(larger(10, 3), [0, 9]);
        assert_eq!(larger(9, 4), [0, 8]);
        assert_eq!(larger(5, 5), [0, 1, 2, 3, 4]);
        // Without two larger ones no mark is shorter.
        assert_eq!(larger(3, 1), [0, 1, 2]);
        assert_eq!(larger(3, 0), [0, 1, 2]);
    }

    #[test]
    fn places_of_a_style_come_before_its_count() {
        let places = |words: &str| {
            let values = [
                (
                    "tickMarkPositions".to_owned(),
                    RValue::Keyword(words.to_owned()),
                ),
                ("tickMarks".to_owned(), RValue::Number(2.0)),
            ];
            let marks = asked(&values.into()).expect("marks");
            marks.iter().map(|mark| mark.at).collect::<Vec<_>>()
        };
        assert_eq!(places("\"0.2 0.5\""), [0.2, 0.5]);
        assert_eq!(places("auto"), [0.0, 1.0]);
        assert_eq!(asked(&Values::new()), None);
    }
}
