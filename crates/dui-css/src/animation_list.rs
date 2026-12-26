//! The `animation-*` properties as one list of model timings (CSS Animations 1 and 2).

use crate::animation::{
    AnimationDirection as Direction, AnimationFillMode as Fill, AnimationIterationCount as Count,
    AnimationPlayState, AnimationTimings, SingleAnimationTiming, animation_direction_values,
    animation_fill_mode_values, animation_iteration_count_values, animation_name_values,
    animation_play_state_values, animation_shorthand_timings, timing_function_token,
};
use crate::css_text::css_words;
use crate::easing::easing;
use crate::evaluation::split_top_level;
use crate::time::milliseconds;
use crate::timeline_range::{RangeEdge, edges, range};
use dui_core::source_model::animation::{
    AnimationComposition, AnimationDirection, AnimationFill, AnimationIterations, AnimationTiming,
    Easing, EndlessIterations, ScrollAxis, TimelineRange,
};
use std::collections::BTreeMap;

/// One animation of an element.
#[derive(Clone, Debug, PartialEq)]
pub struct ListedAnimation {
    pub name: String,
    /// Without the curve: in CSS it belongs to each segment between two keyframes.
    pub timing: AnimationTiming,
    pub easing: Easing,
    pub composition: AnimationComposition,
    pub timeline: ListedTimeline,
    /// The part of a scroll or view timeline it spans. Absent means all of it.
    pub range: Option<TimelineRange>,
}

/// What moves an animation forward.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ListedTimeline {
    Clock,
    Scroll(ScrollAxis, Scroller),
    View(ScrollAxis),
    Named(String),
}

/// The scroll container of `scroll()`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scroller {
    Nearest,
    Root,
    Own,
}

/// The longhands an `animation` list is read from. The shorthand sets the first nine and
/// resets the ranges.
pub const LONGHANDS: [&str; 12] = [
    "animation-name",
    "animation-duration",
    "animation-timing-function",
    "animation-delay",
    "animation-iteration-count",
    "animation-direction",
    "animation-fill-mode",
    "animation-play-state",
    "animation-timeline",
    "animation-composition",
    "animation-range-start",
    "animation-range-end",
];

/// The winning values by longhand; the key `animation` holds the shorthand for the longhands
/// without a value of their own.
pub type Declared<'a> = BTreeMap<&'a str, &'a str>;

/// The animations the winning declarations give, in list order. `Err` names the property
/// whose value cannot be read.
pub fn listed_animations(declared: &Declared<'_>) -> Result<Vec<ListedAnimation>, &'static str> {
    let items = match declared.get("animation") {
        None => vec![Item::default()],
        Some(raw) => shorthand_items(raw).ok_or("animation")?,
    };
    let list = List { declared, items };
    let names = list.column("animation-name", animation_name_values, |item| {
        item.timing.name.clone()
    })?;
    let durations = list.column("animation-duration", durations, |item| {
        item.timing.duration_ms
    })?;
    let easings = list.column(
        "animation-timing-function",
        |raw| each(raw, easing),
        |item| item.easing.clone(),
    )?;
    let delays = list.column(
        "animation-delay",
        |raw| each(raw, milliseconds),
        |item| item.timing.delay_ms,
    )?;
    let counts = list.column(
        "animation-iteration-count",
        animation_iteration_count_values,
        |item| item.timing.iteration_count,
    )?;
    let directions = list.column("animation-direction", animation_direction_values, |item| {
        item.timing.direction
    })?;
    let fills = list.column("animation-fill-mode", animation_fill_mode_values, |item| {
        item.timing.fill_mode
    })?;
    let states = list.column(
        "animation-play-state",
        animation_play_state_values,
        |item| item.timing.play_state,
    )?;
    let timelines = list.column(
        "animation-timeline",
        |raw| each(raw, timeline),
        |item| item.timeline.clone(),
    )?;
    let compositions = list.column(
        "animation-composition",
        |raw| each(raw, composition),
        |_| AnimationComposition::Replace,
    )?;
    let starts = list.column("animation-range-start", edges, |_| RangeEdge::Normal)?;
    let ends = list.column("animation-range-end", edges, |_| RangeEdge::Normal)?;
    let span = |index| range(*at(&starts, index), *at(&ends, index));
    let mut ranges = Vec::new();
    for index in 0..names.len() {
        let timed = *at(&timelines, index) == Some(ListedTimeline::Clock);
        // The clock has no range (Scroll-driven Animations 1 §4.2).
        ranges.push(
            span(index)
                .or(timed.then_some(None))
                .ok_or("animation-range")?,
        );
    }
    Ok(names
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let timeline = at(&timelines, index).clone()?;
            Some(ListedAnimation {
                name: name.clone()?,
                timing: AnimationTiming {
                    duration_ms: Some(*at(&durations, index)),
                    delay_ms: Some(*at(&delays, index)).filter(|delay| *delay != 0.0),
                    iterations: Some(iterations(*at(&counts, index))),
                    direction: Some(direction(*at(&directions, index))),
                    fill: Some(fill(*at(&fills, index))),
                    paused: *at(&states, index) == AnimationPlayState::Paused,
                    ..AnimationTiming::default()
                },
                easing: at(&easings, index).clone(),
                composition: *at(&compositions, index),
                timeline,
                range: ranges[index],
            })
        })
        .collect())
}

/// CSS Animations 1 §4.2: a list shorter than the names repeats.
fn at<T>(list: &[T], index: usize) -> &T {
    &list[index % list.len()]
}

struct List<'a> {
    declared: &'a Declared<'a>,
    items: Vec<Item>,
}

impl List<'_> {
    /// One longhand's own list, or its part of every shorthand item.
    fn column<T>(
        &self,
        longhand: &'static str,
        parse: impl Fn(&str) -> Option<Vec<T>>,
        part: impl Fn(&Item) -> T,
    ) -> Result<Vec<T>, &'static str> {
        match self.declared.get(longhand) {
            None => Ok(self.items.iter().map(part).collect()),
            Some(raw) => parse(raw).filter(|list| !list.is_empty()).ok_or(longhand),
        }
    }
}

struct Item {
    timing: SingleAnimationTiming,
    easing: Easing,
    timeline: Option<ListedTimeline>,
}

impl Default for Item {
    fn default() -> Self {
        Self {
            timing: SingleAnimationTiming::default(),
            easing: Easing::CubicBezier {
                points: [0.25, 0.1, 0.25, 1.0],
            },
            timeline: Some(ListedTimeline::Clock),
        }
    }
}

fn shorthand_items(raw: &str) -> Option<Vec<Item>> {
    split_top_level(raw, ',')?
        .into_iter()
        .map(|raw| {
            let words = css_words(raw);
            let plain: Vec<String> = words.iter().map(|word| plain_time(word)).collect();
            let AnimationTimings::Items(mut timings) =
                animation_shorthand_timings(&plain.join(" "))
            else {
                return None;
            };
            let is_curve = |word: &&&str| timing_function_token(&word.to_ascii_lowercase());
            let is_timeline = |word: &&str| word.ends_with(')') && timeline(word).is_some();
            let mut item = Item {
                timing: timings.pop()?,
                ..Item::default()
            };
            if let Some(word) = words.iter().find(is_curve) {
                item.easing = easing(word)?;
            }
            if let Some(word) = words.iter().copied().find(is_timeline) {
                item.timeline = timeline(word)?;
            }
            Some(item)
        })
        .collect()
}

/// A calculated time as the plain time it is equal to.
fn plain_time(word: &str) -> String {
    match milliseconds(word) {
        Some(time) => format!("{time}ms"),
        None => word.to_owned(),
    }
}

fn each<T>(raw: &str, parse: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    split_top_level(raw, ',')?.into_iter().map(parse).collect()
}

fn durations(raw: &str) -> Option<Vec<f64>> {
    each(raw, |value| {
        if value.eq_ignore_ascii_case("auto") {
            return Some(0.0);
        }
        milliseconds(value).filter(|duration| *duration >= 0.0)
    })
}

/// The outer `None` is a value that cannot be read, the inner one a timeline that never
/// moves.
fn timeline(raw: &str) -> Option<Option<ListedTimeline>> {
    if let Some(name) = crate::progress_timeline::dashed(raw) {
        return Some(Some(ListedTimeline::Named(name)));
    }
    let text = raw.trim().to_ascii_lowercase();
    match text.as_str() {
        "auto" => return Some(Some(ListedTimeline::Clock)),
        "none" => return Some(None),
        _ => {}
    }
    let (name, inner) = text.strip_suffix(')')?.split_once('(')?;
    let mut axis = ScrollAxis::Block;
    let mut scroller = Scroller::Nearest;
    for word in inner.split_ascii_whitespace() {
        if let Some(value) = crate::progress_timeline::axis(word) {
            axis = value;
            continue;
        }
        match (name, word) {
            ("scroll", "nearest") => scroller = Scroller::Nearest,
            ("scroll", "root") => scroller = Scroller::Root,
            ("scroll", "self") => scroller = Scroller::Own,
            ("view", "auto") => {}
            _ => return None,
        }
    }
    match name {
        "scroll" => Some(Some(ListedTimeline::Scroll(axis, scroller))),
        "view" => Some(Some(ListedTimeline::View(axis))),
        _ => None,
    }
}

/// The `animation-composition` keyword, also as a declaration of a keyframe.
pub fn composition(raw: &str) -> Option<AnimationComposition> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "replace" => Some(AnimationComposition::Replace),
        "add" => Some(AnimationComposition::Add),
        "accumulate" => Some(AnimationComposition::Accumulate),
        _ => None,
    }
}

fn iterations(count: Count) -> AnimationIterations {
    match count {
        Count::Finite(count) => AnimationIterations::Count(count),
        Count::Infinite => AnimationIterations::Endless(EndlessIterations::Infinite),
    }
}

fn direction(direction: Direction) -> AnimationDirection {
    match direction {
        Direction::Normal => AnimationDirection::Normal,
        Direction::Reverse => AnimationDirection::Reverse,
        Direction::Alternate => AnimationDirection::Alternate,
        Direction::AlternateReverse => AnimationDirection::AlternateReverse,
    }
}

fn fill(fill: Fill) -> AnimationFill {
    match fill {
        Fill::None => AnimationFill::None,
        Fill::Forwards => AnimationFill::Forwards,
        Fill::Backwards => AnimationFill::Backwards,
        Fill::Both => AnimationFill::Both,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(declared: &[(&'static str, &'static str)]) -> Vec<ListedAnimation> {
        listed_animations(&declared.iter().copied().collect()).expect("a list")
    }

    #[test]
    fn the_shorthand_keeps_its_curve_and_calculated_times() {
        let list = listed(&[(
            "animation",
            "fade calc(2 * 1s) steps(4) calc(100ms * 3) infinite alternate both, none",
        )]);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "fade");
        assert_eq!(list[0].timing.duration_ms, Some(2000.0));
        assert_eq!(list[0].timing.delay_ms, Some(300.0));
        assert_eq!(list[0].timing.fill, Some(AnimationFill::Both));
        assert_eq!(Some(&list[0].easing), easing("steps(4)").as_ref());
    }

    #[test]
    fn a_longhand_wins_over_the_shorthand_and_lists_repeat() {
        let list = listed(&[
            ("animation", "a 1s"),
            ("animation-name", "a, b, c"),
            ("animation-duration", "1s, 2s"),
            ("animation-composition", "add"),
        ]);
        let durations: Vec<_> = list.iter().map(|item| item.timing.duration_ms).collect();
        assert_eq!(durations, [Some(1000.0), Some(2000.0), Some(1000.0)]);
        assert_eq!(list[2].composition, AnimationComposition::Add);
    }

    #[test]
    fn timelines_name_their_scroller() {
        let list = listed(&[
            ("animation", "a linear both"),
            ("animation-timeline", "scroll(root x)"),
        ]);
        assert_eq!(
            list[0].timeline,
            ListedTimeline::Scroll(ScrollAxis::X, Scroller::Root)
        );
        assert_eq!(
            listed(&[("animation", "a view() both")])[0].timeline,
            ListedTimeline::View(ScrollAxis::Block)
        );
        assert_eq!(
            listed(&[("animation", "a 1s"), ("animation-timeline", "none")]),
            []
        );
        let ranged = |timeline, start| {
            let declared = [("animation", timeline), ("animation-range-start", start)];
            listed_animations(&declared.into_iter().collect())
        };
        assert_eq!(ranged("a view()", "entry 0%"), Err("animation-range"));
        let list = ranged("a scroll()", "20%").expect("a list");
        assert_eq!(
            list[0].range,
            Some(TimelineRange {
                start: 0.2,
                end: 1.0
            })
        );
        assert_eq!(ranged("a 1s", "entry 0%").expect("a list")[0].range, None);
    }
}
