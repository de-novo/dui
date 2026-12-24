//! Where a box on its way is drawn: moved, and maybe scaled, from its place in the layout.

use crate::motion::moment::LaidOutBox;
use crate::source_model::animation::{GeometryFit, GeometryScale};
use crate::source_model::{
    Length, LengthUnit, ScaleAxes, ScaleOperation, StyleValue as V, TransformOperation,
    TranslateAxes, TranslateOperation,
};

/// A point `x` of the laid-out screen is drawn at `x · scale + offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub scale: (f64, f64),
    pub offset: (f64, f64),
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            scale: (1.0, 1.0),
            offset: (0.0, 0.0),
        }
    }
}

impl Placement {
    /// The laid-out box `from` drawn at the size of `scale` with its corner at `at`.
    pub fn onto(from: &LaidOutBox, scale: (f64, f64), at: (f64, f64)) -> Self {
        Self {
            scale,
            offset: (at.0 - from.x * scale.0, at.1 - from.y * scale.1),
        }
    }

    /// The place of a node that is drawn like this in a parent drawn at `parent`.
    pub fn carried(self, parent: Self) -> Self {
        let one = |scale: f64, offset: f64, outer: f64, moved: f64| {
            (scale * outer, offset * outer + moved)
        };
        let x = one(self.scale.0, self.offset.0, parent.scale.0, parent.offset.0);
        let y = one(self.scale.1, self.offset.1, parent.scale.1, parent.offset.1);
        Self {
            scale: (x.0, y.0),
            offset: (x.1, y.1),
        }
    }

    /// The same place seen from a parent that is drawn elsewhere itself. A parent without a
    /// size shows nothing, whatever its content does.
    pub fn within(self, parent: Self) -> Self {
        let one = |scale: f64, offset: f64, outer: f64, moved: f64| {
            if outer == 0.0 {
                (1.0, 0.0)
            } else {
                (scale / outer, (offset - moved) / outer)
            }
        };
        let x = one(self.scale.0, self.offset.0, parent.scale.0, parent.offset.0);
        let y = one(self.scale.1, self.offset.1, parent.scale.1, parent.offset.1);
        Self {
            scale: (x.0, y.0),
            offset: (x.1, y.1),
        }
    }

    /// The transform list `under` seen from this place. `origin` is the point of the laid-out
    /// screen that transforms of the node turn around.
    pub fn over(self, under: V, origin: (f64, f64)) -> V {
        let V::Transforms { mut operations } = under else {
            return under;
        };
        let (x, y) = self.scale;
        if self.scale != (1.0, 1.0) {
            operations.push(TransformOperation::Scale(ScaleOperation {
                scale: ScaleAxes { x, y, z: None },
            }));
        }
        operations.push(TransformOperation::Translate(TranslateOperation {
            translate: TranslateAxes {
                x: length(self.offset.0 - (1.0 - x) * origin.0),
                y: length(self.offset.1 - (1.0 - y) * origin.1),
                z: None,
            },
        }));
        V::Transforms { operations }
    }
}

/// How large content of the size `full` is drawn in a box of the size `into`, and how far
/// its corner lies from the corner of the box.
pub fn fitted(
    scaled: &GeometryScale,
    full: (f64, f64),
    into: (f64, f64),
) -> ((f64, f64), (f64, f64)) {
    let across = if full.0 > 0.0 { into.0 / full.0 } else { 1.0 };
    let down = if full.1 > 0.0 { into.1 / full.1 } else { 1.0 };
    let scale = match scaled.fit {
        GeometryFit::Width => (across, across),
        GeometryFit::Height => (down, down),
        GeometryFit::Fill => (across, down),
        GeometryFit::Contain => (across.min(down), across.min(down)),
        GeometryFit::Cover => (across.max(down), across.max(down)),
        GeometryFit::ScaleDown => (across.min(down).min(1.0), across.min(down).min(1.0)),
        GeometryFit::None => (1.0, 1.0),
    };
    let rest = (into.0 - full.0 * scale.0, into.1 - full.1 * scale.1);
    (scale, (rest.0 * scaled.x, rest.1 * scaled.y))
}

fn length(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Px,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::geometry;
    use crate::motion::moment::BoxChange;
    use crate::motion::timing::Progress;
    use crate::source_model::animation::GeometryTransition;
    use serde_json::json;

    const FULL: LaidOutBox = LaidOutBox {
        x: 60.0,
        y: 80.0,
        width: 100.0,
        height: 120.0,
    };

    /// Where the point `x` of the laid-out screen is drawn across.
    fn across(place: Placement, x: f64) -> f64 {
        x * place.scale.0 + place.offset.0
    }

    #[test]
    fn a_box_within_a_scaled_one_is_drawn_where_it_belongs() {
        let parent = Placement::onto(&FULL, (0.5, 0.25), (10.0, 20.0));
        let inner = LaidOutBox { x: 80.0, ..FULL };
        let own = Placement::onto(&inner, (1.5, 1.0), (7.0, 9.0));
        let seen = own.within(parent);
        assert_eq!(across(parent, across(seen, 80.0)), 7.0);
        assert_eq!(across(parent, across(seen, 180.0)), 157.0);
        assert_eq!(parent.within(parent), Placement::default());
        assert_eq!(seen.carried(parent), own);
        let hidden = Placement::onto(&FULL, (0.0, 1.0), (0.0, 0.0));
        assert_eq!(own.within(hidden).scale.0, 1.0);
    }

    #[test]
    fn content_that_covers_its_box_is_cut_at_it() {
        let transition: GeometryTransition = serde_json::from_value(json!({
            "changes": "both", "clip": true, "keepsPlace": true,
            "scaled": { "fit": "cover", "x": 0.5, "y": 0.5 }
        }))
        .expect("a transition");
        let from = LaidOutBox {
            x: 0.0,
            y: 0.0,
            width: 40.0,
            height: 30.0,
        };
        let change = BoxChange { from, to: FULL };
        // The content is 40 wide and 48 high: 9 of them lie above the box and 9 below it.
        let start = Progress {
            value: 0.0,
            iteration: 0,
            before: false,
            ended: false,
            duration_ms: 1.0,
        };
        let styles = geometry::size(&transition, &change, &start, false, |_| None).expect("styles");
        let clip = serde_json::to_value(&styles[0].1).expect("a clip");
        let inset = &clip["clips"][0]["shape"]["inset"];
        let sides = ["top", "right", "bottom", "left"]
            .map(|side| inset[side]["value"].as_f64().unwrap_or(f64::NAN));
        for (side, expected) in sides.into_iter().zip([22.5, 0.0, 22.5, 0.0]) {
            assert!((side - expected).abs() < 1e-9, "{sides:?}");
        }
        let arrived = Progress {
            value: 1.0,
            ended: true,
            ..start
        };
        let styles = geometry::size(&transition, &change, &arrived, false, |_| None);
        assert_eq!(styles, Ok(Vec::new()));
    }
}
