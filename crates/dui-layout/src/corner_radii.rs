//! The border radii of a box as declared: a horizontal and a vertical one for each corner
//! (CSS Backgrounds 3 §4.1).

use dui_core::source_model::{StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;

/// The properties of each corner, in the order of `border-radius`.
const CORNERS: [[P; 2]; 4] = [
    [P::BorderTopLeftRadius, P::BorderTopLeftRadiusY],
    [P::BorderTopRightRadius, P::BorderTopRightRadiusY],
    [P::BorderBottomRightRadius, P::BorderBottomRightRadiusY],
    [P::BorderBottomLeftRadius, P::BorderBottomLeftRadiusY],
];

/// Every property that gives a corner its radii.
pub(crate) fn properties() -> impl Iterator<Item = P> {
    [P::BorderRadius, P::CornerRadiusBasis]
        .into_iter()
        .chain(CORNERS.into_iter().flatten())
}

/// The declared radii of the four corners; a corner without one is square.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CornerRadii {
    corners: [[Option<V>; 2]; 4],
    /// A percentage is of the shorter side of the box, not of the side its radius lies on.
    of_short_side: bool,
}

impl CornerRadii {
    pub(crate) fn of(values: &BTreeMap<P, V>) -> Self {
        let uniform = values.get(&P::BorderRadius);
        let own = |property| {
            let same = |value: &&V| !matches!(value, V::Keyword { value } if value == "auto");
            values.get(&property).filter(same)
        };
        let basis = values.get(&P::CornerRadiusBasis);
        Self {
            corners: CORNERS.map(|[x, y]| {
                let horizontal = own(x).or(uniform);
                [horizontal.cloned(), own(y).or(horizontal).cloned()]
            }),
            of_short_side: matches!(basis, Some(V::Keyword { value }) if value == "short-side"),
        }
    }

    /// The radii in pixels against a box of `width` and `height`, which percentages count
    /// from: `length` gives a value in pixels against one side. `None` when one is unresolved.
    pub(crate) fn resolve(
        &self,
        (width, height): (f64, f64),
        length: impl Fn(&V, f64) -> Option<f64>,
    ) -> Option<[(f64, f64); 4]> {
        let length = |value: &Option<V>, side| match value {
            None => Some(0.0),
            Some(value) => length(value, side)
                .filter(|length| length.is_finite())
                .map(|length| length.max(0.0)),
        };
        let (width, height) = if self.of_short_side {
            (width.min(height), width.min(height))
        } else {
            (width, height)
        };
        let mut out = [(0.0, 0.0); 4];
        for (slot, [x, y]) in out.iter_mut().zip(&self.corners) {
            *slot = (length(x, width)?, length(y, height)?);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::LengthUnit;

    #[test]
    fn a_corner_without_a_vertical_radius_is_round() {
        let length = |value, unit| V::Length { value, unit };
        let pixels = |value: &V, side: f64| match value {
            V::Length {
                value,
                unit: LengthUnit::Percent,
            } => Some(value * side / 100.0),
            V::Length { value, .. } => Some(*value),
            _ => None,
        };
        let auto = V::Keyword {
            value: "auto".into(),
        };
        let mut values = BTreeMap::from([
            (P::BorderRadius, length(4.0, LengthUnit::Px)),
            (P::BorderTopLeftRadius, length(30.0, LengthUnit::Px)),
            (P::BorderTopLeftRadiusY, length(10.0, LengthUnit::Percent)),
            (P::BorderTopRightRadiusY, auto),
        ]);
        assert_eq!(
            CornerRadii::of(&values).resolve((100.0, 50.0), pixels),
            Some([(30.0, 5.0), (4.0, 4.0), (4.0, 4.0), (4.0, 4.0)])
        );
        // The same share of the shorter side is round on both axes.
        values.insert(P::BorderTopLeftRadius, length(10.0, LengthUnit::Percent));
        values.insert(
            P::CornerRadiusBasis,
            V::Keyword {
                value: "short-side".into(),
            },
        );
        assert_eq!(
            CornerRadii::of(&values).resolve((100.0, 50.0), pixels),
            Some([(5.0, 5.0), (4.0, 4.0), (4.0, 4.0), (4.0, 4.0)])
        );
    }
}
