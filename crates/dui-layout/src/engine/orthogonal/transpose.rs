//! The model of a vertical subtree as the horizontal-tb layout of its logical frame: each
//! physical size, side and axis declaration moves to the logical one it is in that frame
//! ([`super::turn`]). Paint styles keep their physical values: the painter reads them from
//! the source model for the physical boxes the layout gives back.

use super::combine::{self, Combine};
use super::turn::{Flow, Side};
use super::upright::Glyphs;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

use sm::StyleProperty as P;

/// The declarations of one family for each physical side, in the order top, right,
/// bottom, left. `None` marks a side that the model names by inline start or end.
const SIDE_FAMILIES: [[Option<P>; 4]; 5] = [
    [Some(P::PaddingTop), None, Some(P::PaddingBottom), None],
    [Some(P::MarginTop), None, Some(P::MarginBottom), None],
    [
        Some(P::BorderTopWidth),
        Some(P::BorderRightWidth),
        Some(P::BorderBottomWidth),
        Some(P::BorderLeftWidth),
    ],
    [
        Some(P::BorderTopStyle),
        Some(P::BorderRightStyle),
        Some(P::BorderBottomStyle),
        Some(P::BorderLeftStyle),
    ],
    [Some(P::Top), Some(P::Right), Some(P::Bottom), Some(P::Left)],
];

/// The start and end sides of the spacing families, which are left and right in an ltr
/// element and right and left in an rtl one.
const INLINE_FAMILIES: [(P, P, usize); 2] = [
    (P::PaddingStart, P::PaddingEnd, 0),
    (P::MarginStart, P::MarginEnd, 1),
];

const AXIS_PAIRS: [(P, P); 5] = [
    (P::Width, P::Height),
    (P::MinWidth, P::MinHeight),
    (P::MaxWidth, P::MaxHeight),
    (P::OverflowX, P::OverflowY),
    (P::ContainedIntrinsicWidth, P::ContainedIntrinsicHeight),
];

const SIDES: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

fn index(side: Side) -> usize {
    match side {
        Side::Top => 0,
        Side::Right => 1,
        Side::Bottom => 2,
        Side::Left => 3,
    }
}

/// The physical side a side declaration sets, and its family.
fn side_of(property: P, rtl: bool) -> Option<(usize, Side)> {
    for (family, sides) in SIDE_FAMILIES.iter().enumerate() {
        if let Some(side) = SIDES
            .into_iter()
            .find(|side| sides[index(*side)] == Some(property))
        {
            return Some((family, side));
        }
    }
    INLINE_FAMILIES.iter().find_map(|&(start, end, family)| {
        let left_is_start = !rtl;
        if property == start {
            Some((
                family,
                if left_is_start {
                    Side::Left
                } else {
                    Side::Right
                },
            ))
        } else if property == end {
            Some((
                family,
                if left_is_start {
                    Side::Right
                } else {
                    Side::Left
                },
            ))
        } else {
            None
        }
    })
}

/// The model property of a side of a family in an element of direction `rtl`.
fn property_of(family: usize, side: Side, rtl: bool) -> Option<P> {
    if let Some(property) = SIDE_FAMILIES
        .get(family)
        .and_then(|sides| sides[index(side)])
    {
        return Some(property);
    }
    let &(start, end, _) = INLINE_FAMILIES.iter().find(|entry| entry.2 == family)?;
    match (side, rtl) {
        (Side::Left, false) | (Side::Right, true) => Some(start),
        (Side::Right, false) | (Side::Left, true) => Some(end),
        (Side::Top | Side::Bottom, _) => None,
    }
}

fn swapped_axis(property: P) -> Option<P> {
    AXIS_PAIRS.iter().find_map(|&(a, b)| {
        if property == a {
            Some(b)
        } else if property == b {
            Some(a)
        } else {
            None
        }
    })
}

/// The last keyword declared for `property`, if any.
pub(super) fn keyword(element: &sm::Element, property: P) -> Option<&str> {
    element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property && declaration.when.is_none())
        .and_then(|declaration| match &declaration.value {
            sm::StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
        })
}

/// What the subtree's turned text needs from the source: how each element's glyphs stand,
/// which boxes combine their text upright, and what is reported on a box.
#[derive(Default)]
pub(super) struct Facts {
    pub glyphs: BTreeMap<String, Glyphs>,
    pub combined: BTreeSet<String>,
    pub reports: BTreeMap<String, Vec<&'static str>>,
}

/// The vertical root `element` as the root of its logical horizontal layout. `rtl` and
/// `inherited` glyphs and combination are what it inherits.
pub(super) fn root(
    element: &sm::Element,
    flow: Flow,
    rtl: bool,
    inherited: (Glyphs, Combine),
) -> (sm::Element, Facts) {
    let mut facts = Facts::default();
    let mut out = element.clone();
    transpose(&mut out, flow, rtl, inherited, &mut facts);
    // The root's margins, position and float act in the page around it, which places the
    // box that stands in for it.
    out.style.retain(|declaration| {
        !matches!(
            declaration.property,
            P::MarginTop
                | P::MarginBottom
                | P::MarginStart
                | P::MarginEnd
                | P::Position
                | P::Top
                | P::Right
                | P::Bottom
                | P::Left
                | P::Float
                | P::Clear
        )
    });
    (out, facts)
}

fn transpose(
    element: &mut sm::Element,
    flow: Flow,
    inherited_rtl: bool,
    (inherited, inherited_combine): (Glyphs, Combine),
    facts: &mut Facts,
) {
    let rtl = match keyword(element, P::WritingDirection) {
        Some("rtl") => true,
        Some("ltr") => false,
        _ => inherited_rtl,
    };
    let glyphs = if flow.sideways() {
        Glyphs::Sideways
    } else {
        keyword(element, P::VerticalGlyphOrientation)
            .and_then(Glyphs::from_keyword)
            .unwrap_or(inherited)
    };
    facts.glyphs.insert(element.id.clone(), glyphs);
    for declaration in &mut element.style {
        if declaration.property == P::WritingMode {
            declaration.value = sm::StyleValue::Keyword {
                value: "horizontal-tb".to_owned(),
            };
        } else if let Some(other) = swapped_axis(declaration.property) {
            declaration.property = other;
        } else if declaration.property == P::AspectRatio {
            if let sm::StyleValue::Number { value } = &mut declaration.value
                && *value > 0.0
            {
                *value = 1.0 / *value;
            }
        } else if let Some((family, side)) = side_of(declaration.property, rtl)
            && let Some(property) = property_of(family, flow.logical(side), rtl)
        {
            declaration.property = property;
        }
    }
    let combine = Combine::of(element, inherited_combine);
    combine_text(element, combine, facts);
    for child in &mut element.children {
        if let sm::Node::Element(child) = child {
            transpose(child, flow, rtl, (glyphs, combine), facts);
        }
    }
}

/// Reserves the cell of an element whose text is combined upright, or reports why it is not.
fn combine_text(element: &mut sm::Element, combine: Combine, facts: &mut Facts) {
    let has_text = element
        .children
        .iter()
        .any(|child| matches!(child, sm::Node::Text(_)));
    let report = match combine {
        Combine::None => None,
        Combine::All if combine::combinable(element) => {
            facts.combined.insert(element.id.clone());
            combine::reserve_cell(element);
            None
        }
        Combine::All => Some(combine::NOT_TEXT),
        Combine::Digits => Some(combine::DIGITS),
    };
    if let Some(report) = report.filter(|_| has_text) {
        facts
            .reports
            .entry(element.id.clone())
            .or_default()
            .push(report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_sides_move_to_the_logical_side_they_are() {
        // vertical-rl: the right side is block-start, the top side the line start.
        assert_eq!(side_of(P::PaddingStart, false), Some((0, Side::Left)));
        assert_eq!(
            property_of(0, Flow::VerticalRl.logical(Side::Left), false),
            Some(P::PaddingBottom)
        );
        assert_eq!(
            property_of(0, Flow::VerticalRl.logical(Side::Top), false),
            Some(P::PaddingStart)
        );
        assert_eq!(
            property_of(4, Flow::SidewaysLr.logical(Side::Bottom), true),
            Some(P::Left)
        );
    }
}
