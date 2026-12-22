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

/// The `will-change` entries that contain fixed descendants; `position` contains only
/// absolutely positioned ones.
const WILL_CHANGE_ALL: &[&str] = &[
    "transform",
    "translate",
    "rotate",
    "scale",
    "perspective",
    "transform-style",
    "offset-path",
    "filter",
    "backdrop-filter",
    "contain",
];

/// The positioned descendants a box with these computed values is the containing block of.
/// `transformable` says whether the box takes transforms at all (CSS Transforms 1 §3: a
/// non-replaced inline box does not), see [`crate::transform`].
pub fn positioned_container(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    transformable: bool,
) -> PositionedContainer {
    use sm::StyleProperty as P;
    let transformed = transformable && crate::transform::transform_stacking_context(values);
    let filtered = crate::effects::filtered(values);
    let backdrop = match values.get(&P::BackdropBlur) {
        None => false,
        Some(sm::StyleValue::Keyword { value }) => value != "none",
        Some(_) => true,
    };
    let contained = keyword(values, P::Containment).is_some_and(|kinds| {
        kinds
            .split(' ')
            .any(|kind| matches!(kind, "layout" | "paint" | "strict" | "content"))
    }) || matches!(
        keyword(values, P::ContentVisibility),
        Some("auto" | "hidden")
    );
    let will_change = keyword(values, P::WillChange).unwrap_or("auto");
    let expects = |entry: &str| will_change.split(' ').any(|word| word == entry);
    if transformed
        || filtered
        || backdrop
        || contained
        || WILL_CHANGE_ALL.iter().any(|entry| expects(entry))
    {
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
    #[test]
    fn matches_the_containing_blocks_chrome_uses() {
        let none = PositionedContainer::default();
        let absolute = PositionedContainer {
            absolute: true,
            fixed: false,
        };
        let all = PositionedContainer::ALL;
        for (entries, expected) in [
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
        ] {
            assert_eq!(
                positioned_container(&with(&entries), true),
                expected,
                "{entries:?}"
            );
        }
        // A non-replaced inline box takes no transform, so its transform holds nothing.
        assert_eq!(
            positioned_container(&with(&[(P::TransformDepthMode, "shared")]), false),
            none
        );
        let mut values = BTreeMap::new();
        values.insert(
            P::PerspectiveDistance,
            sm::StyleValue::Length {
                value: 10.0,
                unit: sm::LengthUnit::Px,
            },
        );
        assert_eq!(positioned_container(&values, true), all);
        values.clear();
        values.insert(
            P::BackdropBlur,
            sm::StyleValue::Length {
                value: 2.0,
                unit: sm::LengthUnit::Px,
            },
        );
        assert_eq!(positioned_container(&values, true), all);
        values.clear();
        values.insert(
            P::Filter,
            sm::StyleValue::Filters {
                operations: vec![sm::FilterOperation::Blur {
                    radius: sm::Length {
                        value: 0.0,
                        unit: sm::LengthUnit::Px,
                    },
                }],
            },
        );
        assert_eq!(positioned_container(&values, true), all);
        values.insert(P::Filter, sm::StyleValue::Filters { operations: vec![] });
        assert_eq!(positioned_container(&values, true), none);
    }
}
