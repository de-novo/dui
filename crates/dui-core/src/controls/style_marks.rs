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

/// How many marks the style asks for.
fn count(element: &Element) -> Option<f64> {
    match stated(element, P::TickMarks)? {
        V::Number { value } if *value > 0.0 => Some(*value),
        _ => None,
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

/// The names that a look has for marks on the sides of the track that the style names.
fn sides(element: &Element) -> &'static [&'static str] {
    match stated(element, P::TickMarkSide) {
        Some(V::Keyword { value }) if value == "before" => &["mark-before"],
        Some(V::Keyword { value }) if value == "both" => &["mark-before", "mark-after"],
        _ => &["mark-after"],
    }
}

fn states_marks(control: &Control) -> bool {
    let marks = [NUMBER, "mark-after-1", "mark-before-1"];
    (marks.iter()).any(|name| control.numbers.contains_key(*name))
}

pub(super) fn take(element: &mut Element, looks: &Looks) {
    let (count, places, sides) = (count(element), places(element), sides(element));
    let Some(control) = element.control.as_deref_mut() else {
        return;
    };
    if (count.is_none() && places.is_empty()) || states_marks(control) {
        return;
    }
    let chain = Chain::new(looks.chain(&control.look));
    let Some((_, look)) = chain.control(&control.kind) else {
        return;
    };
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
