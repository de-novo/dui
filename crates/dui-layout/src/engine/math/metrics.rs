//! The size of a part of a formula and where the parts of a box go in it (MathML Core §3.1).

/// The margin box of a part, in px. MathML Core also tells the ink of a box from its lines;
/// Chrome keeps one ascent and one descent for both.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Metrics {
    pub(super) width: f64,
    /// How far the box reaches above its baseline.
    pub(super) ascent: f64,
    /// How far the box reaches below its baseline.
    pub(super) descent: f64,
}

/// Where a part goes: its start edge from the start of the content, and its baseline below
/// the baseline of the content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Place {
    pub(super) x: f64,
    pub(super) down: f64,
}

/// The content of a box: its size and the places of its parts, in their order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Arrangement {
    pub(super) size: Metrics,
    pub(super) places: Vec<Place>,
    /// The bar of a fraction.
    pub(super) bar: Option<Bar>,
    /// The content is in the middle of a wider box, not at its start.
    pub(super) centred: bool,
}

/// A bar as wide as the content box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bar {
    pub(super) thickness: f64,
    /// The middle of the bar above the baseline.
    pub(super) up: f64,
}

impl Metrics {
    /// The metrics that hold every part at its place.
    pub(super) fn around(width: f64, parts: &[(Metrics, Place)]) -> Self {
        let most = |edge: &dyn Fn(&(Metrics, Place)) -> f64| {
            parts.iter().map(edge).reduce(f64::max).unwrap_or(0.0)
        };
        Self {
            width,
            ascent: most(&|(part, place)| part.ascent - place.down),
            descent: most(&|(part, place)| part.descent + place.down),
        }
    }
}

/// A length on the grid of 1/64 px that browsers lay out on.
pub(super) fn grid(px: f64) -> f64 {
    (px * 64.0).floor() / 64.0
}
