//! The model of a vertical subtree as the horizontal-tb layout of its logical frame: each
//! physical size, side and axis declaration moves to the logical one it is in that frame
//! ([`super::turn`]). Paint styles keep their physical values: the painter reads them from
//! the source model for the physical boxes the layout gives back.

use super::combine::{self, Combine};
use super::turn::{Flow, Side};
use super::upright::Glyphs;
use super::{nested, replaced, scope};
use crate::engine::{
    atomic_inline::probe::inline_layout_declaration, element_style::default_display,
};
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
    /// The writing mode around each box, which places it, and the one inside it.
    flows: BTreeMap<String, (Flow, Flow)>,
}

impl Facts {
    pub(super) fn flow_around(&self, id: &str) -> Option<Flow> {
        self.flows.get(id).map(|flows| flows.0)
    }

    pub(super) fn flow_inside(&self, id: &str) -> Option<Flow> {
        self.flows.get(id).map(|flows| flows.1)
    }

    fn report(&mut self, id: &str, reason: &'static str) {
        self.reports.entry(id.to_owned()).or_default().push(reason);
    }
}

/// What a box takes from the one around it.
#[derive(Clone, Copy)]
struct Inherited {
    flow: Flow,
    rtl: bool,
    glyphs: Glyphs,
    combine: Combine,
    across: Across,
}

/// The physical width of the containing block, across its lines, which percentages of the
/// same axis refer to. The logical layout has it as a height.
#[derive(Clone, Copy)]
enum Across {
    /// Such percentages are `auto` (CSS 2.1 §10.5).
    Auto,
    Length(f64, sm::LengthUnit),
    /// It is not a length of its own here; the layout decides.
    Other,
}

impl Across {
    /// That of the boxes in `element`, whose style is still the physical one.
    fn inside(element: &sm::Element, around: Across) -> Across {
        if keyword(element, P::Display).unwrap_or(default_display(&element.tag)) == "inline" {
            return around;
        }
        let declared = |property| {
            element
                .style
                .iter()
                .rev()
                .find(|declaration| declaration.property == property)
        };
        let edged = keyword(element, P::BoxSizing) == Some("border-box")
            && EDGES_ACROSS
                .into_iter()
                .any(|edge| declared(edge).is_some());
        match declared(P::Width) {
            None => Across::Auto,
            Some(width) if width.when.is_some() || edged => Across::Other,
            Some(width) => match &width.value {
                sm::StyleValue::Keyword { value } if value == "auto" => Across::Auto,
                sm::StyleValue::Length {
                    value,
                    unit: unit @ (sm::LengthUnit::Px | sm::LengthUnit::Rem),
                } => Across::Length(*value, *unit),
                _ => Across::Other,
            },
        }
    }
}

const EDGES_ACROSS: [P; 4] = [
    P::PaddingStart,
    P::PaddingEnd,
    P::BorderLeftWidth,
    P::BorderRightWidth,
];

/// Gives a replaced element the width its percentage is, for the logical layout, which does
/// not resolve the height of one.
fn resolve_width(element: &mut sm::Element, across: Across) {
    for declaration in &mut element.style {
        if declaration.property == P::Width
            && let sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Percent,
            } = declaration.value
        {
            declaration.value = match across {
                Across::Auto => sm::StyleValue::Keyword {
                    value: "auto".to_owned(),
                },
                Across::Length(length, unit) => sm::StyleValue::Length {
                    value: length * value / 100.0,
                    unit,
                },
                Across::Other => continue,
            };
        }
    }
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
    let (glyphs, combine) = inherited;
    let around = Inherited {
        flow,
        rtl,
        glyphs,
        combine,
        across: Across::Other,
    };
    transpose(&mut out, flow, around, &mut facts);
    // The page around the root places the box that stands in for it.
    out.style
        .retain(|declaration| !nested::is_outer(declaration.property));
    (out, facts)
}

/// Turns `element`, whose own writing mode is `flow`, into its logical frame.
fn transpose(element: &mut sm::Element, flow: Flow, around: Inherited, facts: &mut Facts) {
    let rtl = match keyword(element, P::WritingDirection) {
        Some("rtl") => true,
        Some("ltr") => false,
        _ => around.rtl,
    };
    let glyphs = if flow.sideways() {
        Glyphs::Sideways
    } else {
        keyword(element, P::VerticalGlyphOrientation)
            .and_then(Glyphs::from_keyword)
            .unwrap_or(around.glyphs)
    };
    facts.glyphs.insert(element.id.clone(), glyphs);
    facts.flows.insert(element.id.clone(), (around.flow, flow));
    let across = Across::inside(element, around.across);
    if scope::is_replaced(element) {
        resolve_width(element, around.across);
        replaced::transpose(element);
    }
    transpose_style(element, (around.flow, flow), rtl);
    let combine = Combine::of(element, around.combine);
    combine_text(element, combine, facts);
    let inside = Inherited {
        flow,
        rtl,
        glyphs,
        combine,
        across,
    };
    for child in &mut element.children {
        if let sm::Node::Element(child) = child {
            transpose_child(child, inside, facts);
        }
    }
}

fn transpose_child(child: &mut sm::Element, around: Inherited, facts: &mut Facts) {
    // The lines of a replaced element, if it has any, are not laid out here.
    let own = if scope::is_replaced(child) {
        Some(around.flow)
    } else {
        // `scope` proved the writing modes of the subtree.
        scope::mode(child, Some(around.flow)).unwrap_or(Some(around.flow))
    };
    if own == Some(around.flow) {
        return transpose(child, around.flow, around, facts);
    }
    if let Some(value) = scope::independent_display(child).map(str::to_owned) {
        child.style.push(inline_layout_declaration(
            P::Display,
            sm::StyleValue::Keyword { value },
            &child.location,
        ));
    }
    if let Some(flow) = own {
        return transpose(child, flow, around, facts);
    }
    let physical = child.clone();
    child.children.clear();
    transpose(child, around.flow, around, facts);
    *child = nested::shell(child.clone(), physical);
}

/// Moves each physical size, side and axis declaration to the logical one it is. The writing
/// mode around the box says which sides its margins and insets are, and its own those of its
/// padding and borders.
fn transpose_style(element: &mut sm::Element, (around, own): (Flow, Flow), rtl: bool) {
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
        } else if let Some((family, side)) = side_of(declaration.property, rtl) {
            let flow = if nested::is_outer(declaration.property) {
                around
            } else {
                own
            };
            if let Some(property) = property_of(family, flow.logical(side), rtl) {
                declaration.property = property;
            }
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
        facts.report(&element.id, report);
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
