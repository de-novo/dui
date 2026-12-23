//! Which boxes are the containing block of absolutely and fixed positioned descendants.
//!
//! Layout and paint order both ask this one function, so a box never holds its positioned
//! descendants in one and lets them escape in the other.
//!
//! CSS 2 §10.1 gives positioned boxes the containing block of absolutely positioned
//! descendants. These make a box the containing block of fixed ones as well:
//! - a transform, an individual transform, `perspective`, `transform-style: preserve-3d` and an
//!   offset path (CSS Transforms 1 §2, CSS Transforms 2 §6 and §7, Motion Path 1 §2), on a
//!   box that takes transforms (CSS Transforms 1 §3);
//! - a filter other than `none`, also one that changes nothing such as `blur(0)` (Filter
//!   Effects 1 §5), and `backdrop-filter` (Filter Effects 2 §3);
//! - layout or paint containment (CSS Containment 2 §3.2 and §3.4), and
//!   `content-visibility: auto | hidden`, which applies both (CSS Containment 2 §4);
//! - `will-change` naming one of those properties (CSS Will Change 1 §2.1).
//!
//! A non-replaced inline box takes no transform or containment, and a filter on the root
//! element holds nothing (see [`HolderKind`]).
//!
//! `will-change: position` contains absolutely positioned boxes only. Size and style
//! containment and `container-type` contain nothing (CSS Containment 3 §2.1). All of this was
//! measured in Chrome 159.

use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The positioned descendants a box is the containing block of.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionedContainer {
    /// `position: absolute` descendants.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub absolute: bool,
    /// `position: fixed` descendants, which then leave the viewport.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
}

impl PositionedContainer {
    /// Holds no positioned descendant.
    pub fn is_none(&self) -> bool {
        !self.absolute && !self.fixed
    }

    const ALL: Self = Self {
        absolute: true,
        fixed: true,
    };
}

fn keyword(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<&str> {
    match values.get(&property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value),
        _ => None,
    }
}

/// What kind of box asks: some causes apply only to some boxes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HolderKind {
    /// Any box that takes transforms (CSS Transforms 1 §3, transformable element).
    Atomic,
    /// A non-replaced inline box. It takes no transform (CSS Transforms 1 §3) and no layout
    /// or paint containment (CSS Containment 2 §3.2, §3.4), so only its position, a filter
    /// and a backdrop filter hold its positioned descendants.
    Inline,
    /// The root element. A filter or backdrop filter on it applies to the whole canvas and
    /// holds nothing (Filter Effects 1 §5, Filter Effects 2 §3).
    DocumentRoot,
}

/// The `will-change` entries that contain fixed descendants on a box that takes
/// transforms and containment.
const WILL_CHANGE_TRANSFORMED: &[&str] = &[
    "transform",
    "translate",
    "rotate",
    "scale",
    "perspective",
    "transform-style",
    "offset-path",
    "contain",
];

/// The `will-change` entries of filters, which contain fixed descendants on every box
/// except the root.
const WILL_CHANGE_FILTERS: &[&str] = &["filter", "backdrop-filter"];

/// The positioned descendants a box is the containing block of, from its computed `values`
/// and the winning declarations layout could not resolve (`unresolved`): an unread filter
/// is still not `none`.
pub fn positioned_container(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    unresolved: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    kind: HolderKind,
) -> PositionedContainer {
    use sm::StyleProperty as P;
    let will_change = keyword(values, P::WillChange).unwrap_or("auto");
    let expects = |entry: &str| will_change.split(' ').any(|word| word == entry);
    let transformed = kind != HolderKind::Inline
        && (crate::transform::transform_stacking_context(values)
            || keyword(values, P::Containment).is_some_and(|kinds| {
                kinds
                    .split(' ')
                    .any(|kind| matches!(kind, "layout" | "paint" | "strict" | "content"))
            })
            || matches!(
                keyword(values, P::ContentVisibility),
                Some("auto" | "hidden")
            )
            || WILL_CHANGE_TRANSFORMED.iter().any(|entry| expects(entry)));
    let filtered = kind != HolderKind::DocumentRoot
        && (crate::effects::filtered(values, unresolved)
            || WILL_CHANGE_FILTERS.iter().any(|entry| expects(entry)));
    if transformed || filtered {
        return PositionedContainer::ALL;
    }
    PositionedContainer {
        absolute: !matches!(keyword(values, P::Position), None | Some("static"))
            || expects("position"),
        fixed: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sm::StyleProperty as P;

    fn with(entries: &[(P, &str)]) -> BTreeMap<P, sm::StyleValue> {
        entries
            .iter()
            .map(|(property, value)| {
                (
                    *property,
                    sm::StyleValue::Keyword {
                        value: (*value).to_owned(),
                    },
                )
            })
            .collect()
    }

    // Each case is a 200x100 box with 10px padding and a 3px border at (20, 20 + n) holding
    // `left: 5px; top: 7px` boxes. In Chrome 159 a held box is at (28, ...), an escaped one at
    // the viewport point (5, 7).
    const NONE: PositionedContainer = PositionedContainer {
        absolute: false,
        fixed: false,
    };
    const ABSOLUTE: PositionedContainer = PositionedContainer {
        absolute: true,
        fixed: false,
    };
    const ALL: PositionedContainer = PositionedContainer::ALL;

    fn holds(cases: &[(Vec<(P, &str)>, PositionedContainer)], kind: HolderKind) {
        for (entries, expected) in cases {
            assert_eq!(
                positioned_container(&with(entries), &BTreeMap::new(), kind),
                *expected,
                "{entries:?}"
            );
        }
    }

    #[test]
    fn matches_the_containing_blocks_chrome_uses() {
        let (none, absolute, all) = (NONE, ABSOLUTE, ALL);
        holds(
            &[
                (vec![], none),
                (vec![(P::Position, "static")], none),
                (vec![(P::Position, "relative")], absolute),
                (vec![(P::Position, "sticky")], absolute),
                (vec![(P::Position, "fixed")], absolute),
                (vec![(P::ContainerType, "inline-size")], none),
                (vec![(P::ContainerType, "size")], none),
                (vec![(P::Containment, "style")], none),
                (vec![(P::Containment, "size")], none),
                (vec![(P::Containment, "layout")], all),
                (vec![(P::Containment, "paint")], all),
                (vec![(P::ContentVisibility, "auto")], all),
                (vec![(P::ContentVisibility, "hidden")], all),
                (vec![(P::TransformDepthMode, "shared")], all),
                (vec![(P::PerspectiveDistance, "none")], none),
                (vec![(P::BackdropBlur, "none")], none),
                (vec![(P::WillChange, "auto")], none),
                (vec![(P::WillChange, "opacity z-index")], none),
                (vec![(P::WillChange, "position")], absolute),
                (vec![(P::WillChange, "transform opacity")], all),
                (vec![(P::WillChange, "backdrop-filter")], all),
                (vec![(P::WillChange, "contain")], all),
                (vec![(P::WillChange, "offset-path")], all),
            ],
            HolderKind::Atomic,
        );
    }

    #[test]
    fn inline_boxes_and_the_root_element_follow_their_own_rules() {
        let (none, absolute, all) = (NONE, ABSOLUTE, ALL);
        // Chrome 159, `<span>` boxes in a line holding `left: 5px; top: 7px` boxes: with
        // `transform` or `contain: paint` both escape to (5, 7); with `filter: blur(0)` or
        // `will-change: filter` both sit at the span (48.34, ...); with `position: relative`
        // only the absolute one does.
        holds(
            &[
                (vec![(P::TransformDepthMode, "shared")], none),
                (vec![(P::Containment, "paint")], none),
                (vec![(P::WillChange, "transform")], none),
                (vec![(P::WillChange, "filter")], all),
                (vec![(P::Position, "relative")], absolute),
            ],
            HolderKind::Inline,
        );
        // Chrome 159, 600px viewport and a 2000px body: on `html` a filter, a backdrop
        // filter and `will-change: filter` leave `position: fixed; inset: 0` 600px tall;
        // `contain: paint`, a transform and `will-change: transform` make it 2000px.
        holds(
            &[
                (vec![(P::WillChange, "filter")], none),
                (vec![(P::WillChange, "backdrop-filter")], none),
                (vec![(P::WillChange, "filter transform")], all),
                (vec![(P::WillChange, "position")], absolute),
                (vec![(P::Containment, "paint")], all),
            ],
            HolderKind::DocumentRoot,
        );
    }

    #[test]
    fn lengths_and_filters_hold_by_their_value() {
        let (none, all) = (NONE, ALL);
        let mut values = BTreeMap::new();
        values.insert(
            P::PerspectiveDistance,
            sm::StyleValue::Length {
                value: 10.0,
                unit: sm::LengthUnit::Px,
            },
        );
        assert_eq!(
            positioned_container(&values, &BTreeMap::new(), HolderKind::Atomic),
            all
        );
        values.clear();
        values.insert(
            P::BackdropBlur,
            sm::StyleValue::Length {
                value: 2.0,
                unit: sm::LengthUnit::Px,
            },
        );
        assert_eq!(
            positioned_container(&values, &BTreeMap::new(), HolderKind::Atomic),
            all
        );
        values.clear();
        values.insert(
            P::Filter,
            sm::StyleValue::Filters {
                operations: vec![sm::FilterOperation::Blur {
                    radius: sm::Length {
                        value: 0.0,
                        unit: sm::LengthUnit::Px,
                    }
                    .into(),
                }],
            },
        );
        assert_eq!(
            positioned_container(&values, &BTreeMap::new(), HolderKind::Atomic),
            all
        );
        assert_eq!(
            positioned_container(&values, &BTreeMap::new(), HolderKind::Inline),
            all
        );
        assert_eq!(
            positioned_container(&values, &BTreeMap::new(), HolderKind::DocumentRoot),
            none
        );
        values.insert(P::Filter, sm::StyleValue::Filters { operations: vec![] });
        assert_eq!(
            positioned_container(&values, &BTreeMap::new(), HolderKind::Atomic),
            none
        );
    }
}
