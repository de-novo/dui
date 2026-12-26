//! The tick marks that a style gives a slider or a level: how many there are (`tickMarks`, such
//! as `NSSlider.numberOfTickMarks`), or where they stand (`tickMarkPositions`, such as
//! `UISlider.TrackConfiguration.ticks`). A look knows both as numbers of the control, so a
//! control that states none of its own takes those of the style. Where a look has a variant for
//! controls with marks, a plain control becomes that one.
use super::{Chain, Looks};
use crate::source_model::{Control, Element, StyleProperty as P, StyleValue as V};

const NUMBER: &str = "tickMarks";
const VARIANT: &str = "ticks";

/// The value of the element's own style.
fn stated(element: &Element, property: P) -> Option<&V> {
    let declared =
        (element.style.iter().rev()).find(|one| one.property == property && one.when.is_none())?;
    match &declared.value {
        V::Token { resolved, .. } => resolved.as_deref(),
        value => Some(value),
    }
}

/// A division is major only when it coincides exactly with a tick. AppKit
/// draws all ticks as major for one division, and none for zero.
pub fn is_major_tick(index: usize, count: usize, major: usize) -> bool {
    count > 1
        && index < count
        && major > 0
        && (index as u128 * (major - 1) as u128).is_multiple_of((count - 1) as u128)
}

/// Only an explicit inherit takes these non-inheriting properties from the
/// parent. Expansion precedes layout, where styles are normally resolved.
#[derive(Clone, Copy, Default)]
pub(super) struct Marks {
    count: Option<f64>,
    major: Option<f64>,
    sides: Option<&'static [&'static str]>,
}

impl Marks {
    pub(super) fn on(self, element: &Element) -> Self {
        let number = |property, parent| match stated(element, property) {
            Some(V::Number { value }) if *value > 0.0 => Some(*value),
            Some(V::Keyword { value }) if value == "inherit" => parent,
            _ => None,
        };
        let sides: Option<&'static [&'static str]> = match stated(element, P::TickMarkSide) {
            Some(V::Keyword { value }) if value == "inherit" => self.sides,
            Some(V::Keyword { value }) if value == "before" => Some(&["mark-before"]),
            Some(V::Keyword { value }) if value == "both" => Some(&["mark-before", "mark-after"]),
            _ => None,
        };
        Self {
            count: number(P::TickMarks, self.count),
            major: number(P::MajorTickMarks, self.major),
            sides,
        }
    }
}

/// Where the style puts the marks, as shares of the track.
fn places(element: &Element) -> Vec<f64> {
    let Some(V::Keyword { value }) = stated(element, P::TickMarkPositions) else {
        return Vec::new();
    };
    (value.trim_matches('"').split_ascii_whitespace())
        .filter_map(|place| place.parse().ok())
        .filter(|place| (0.0..=1.0).contains(place))
        .collect()
}

fn states_marks(control: &Control) -> bool {
    let marks = [NUMBER, "mark-after-1", "mark-before-1"];
    (marks.iter()).any(|name| control.numbers.contains_key(*name))
}

impl Marks {
    pub(super) fn take(self, element: &mut Element, looks: &Looks) {
        let count = self.count;
        let sides = self.sides.unwrap_or(&["mark-after"]);
        let places = places(element);
        let Some(control) = element.control.as_deref_mut() else {
            return;
        };
        if count.is_none() && places.is_empty() && !control.numbers.contains_key(NUMBER) {
            return;
        }
        let chain = Chain::new(looks.chain(&control.look));
        let Some((_, look)) = chain.control(&control.kind) else {
            return;
        };
        if places.is_empty() && look.knows("has", "mark-before") {
            if let Some(major) = self.major {
                control
                    .numbers
                    .entry("majorTickMarks".to_owned())
                    .or_insert(major);
            }
            for side in sides {
                control.numbers.entry((*side).to_owned()).or_insert(1.0);
            }
        }
        if states_marks(control) {
            return;
        }
        if places.is_empty() {
            control
                .numbers
                .extend(count.map(|count| (NUMBER.to_owned(), count)));
            if control.variant.is_none() && look.knows("variant", VARIANT) {
                control.variant = Some(VARIANT.to_owned());
            }
            return;
        }
        // A look reads the place of a mark in the range of the control.
        let end = |name, plain| {
            let number = control
                .numbers
                .get(name)
                .or_else(|| look.defaults.get(name));
            number.copied().unwrap_or(plain)
        };
        let (low, high) = (end("minimum", 0.0), end("maximum", 1.0));
        for side in sides {
            for (at, place) in places.iter().enumerate() {
                let name = format!("{side}-{}", at + 1);
                control.numbers.insert(name, low + place * (high - low));
            }
        }
    }
}
