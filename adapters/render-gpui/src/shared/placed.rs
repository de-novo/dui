//! Whether the part of the tree being painted is moved or turned.

use super::{
    clip_path, corner_shape,
    style_values::{Values, keyword},
};
use crate::RenderEnv;
use serde_json::Value;

/// What the transforms and clips around an element do to paint that is exact only on an
/// upright plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Placed {
    /// The painter warps the paint: a transform does more than move and scale equally.
    warped: bool,
    /// Lengths change with their direction: a skew, unequal scales or a 3D transform.
    distorted: bool,
    /// The edges of a box are not parallel to those of the screen.
    turned: bool,
    /// An overflow clip has such edges.
    turned_clip: bool,
}

impl Placed {
    /// The state inside the transform list of an element.
    fn transformed(mut self, values: &Values) -> Self {
        for operation in crate::transform::operations(values) {
            if let Some(translate) = operation.get("translate") {
                let deep = translate.get("z").is_some();
                self.warped |= deep;
                self.distorted |= deep;
                self.turned |= deep;
            } else if operation.get("translateInContainer").is_some() {
                // A plain move, whose length layout knows.
            } else if let Some(scale) = operation.get("scale") {
                let even = scale.get("z").is_none() && scale.get("x") == scale.get("y");
                let mirrored = scale
                    .get("x")
                    .and_then(Value::as_f64)
                    .is_none_or(|x| x <= 0.0);
                self.warped |= !even || mirrored;
                self.distorted |= !even;
            } else if let Some(rotate) = operation.get("rotate") {
                let quarters = rotate
                    .get("degrees")
                    .and_then(Value::as_f64)
                    .is_some_and(|degrees| degrees % 90.0 == 0.0);
                self.warped = true;
                self.turned |= !quarters;
            } else if operation.get("offset").is_some() {
                // The offset transform of a motion path is a translation and a rotation.
                self.warped = true;
                self.turned = true;
            } else {
                self.warped = true;
                self.distorted = true;
                self.turned = true;
            }
        }
        self
    }
}

thread_local! {
    /// What is around the element being analysed.
    static PLACED: std::cell::Cell<Placed> = const {
        std::cell::Cell::new(Placed { warped: false, distorted: false, turned: false, turned_clip: false })
    };
}

/// Report what the transforms of an element and its ancestors do to paint that has no exact
/// form under them, then enter its subtree. Returns the state to restore.
pub(crate) fn enter_transform(
    values: &Values,
    env: &RenderEnv,
    report: &mut crate::RenderReport,
) -> Placed {
    let outer = PLACED.with(std::cell::Cell::get);
    let mut placed = outer.transformed(values);
    let clips = ["overflowX", "overflowY", "overflow"]
        .iter()
        .any(|name| keyword(values, name).is_some_and(|s| s != "visible"));
    placed.turned_clip |= placed.turned && clips;
    // Broken borders and outlines are filled shapes, which every transform and clip keeps
    // exact. Broken text decorations are strokes, which GPUI draws with one width and cuts
    // only at the edges of a rectangle.
    if keyword(values, "textDecorationStyle")
        .is_some_and(|s| matches!(s, "dashed" | "dotted" | "wavy"))
    {
        if placed.distorted {
            report.push(crate::unsupported(
                "textDecorationStyle",
                "stroked lines under a distorting transform keep one width",
            ));
        } else if placed.turned_clip {
            report.push(crate::unsupported(
                "textDecorationStyle",
                "stroked lines are cut at the bounding box of a rotated clip, not at its edges",
            ));
        }
    }
    if placed.warped
        && let Some(reason) = clip_path::warped(values, env)
    {
        report.push(crate::unsupported("clipShape", reason));
    }
    if placed.warped && clips {
        for name in corner_shape::PROPERTIES {
            let concave = corner_shape::concave(corner_shape::curve(values, name));
            if concave {
                report.push(crate::unsupported(
                    name,
                    "under a rotation or a distorting transform a concave corner clips by its convex hull",
                ));
            }
        }
    }
    PLACED.with(|state| state.set(placed));
    outer
}

/// Takes what is around the element being analysed, to put it back with [`leave_transform`].
pub(crate) fn leave_placed() -> Placed {
    PLACED.take()
}

pub(crate) fn leave_transform(outer: Placed) {
    PLACED.with(|state| state.set(outer));
}

#[cfg(test)]
mod tests {
    use super::{PLACED, Placed, enter_transform, leave_transform};
    use crate::{RenderEnv, shared::style_values::Values};
    use serde_json::Value;

    #[test]
    fn stroked_text_lines_are_reported_where_they_are_not_exact() {
        let reported = |operation: Value, clips: bool| {
            let mut parent = Values::new();
            parent.insert(
                "transform".into(),
                crate::RValue::Transforms(serde_json::json!({ "operations": [operation] })),
            );
            if clips {
                parent.insert("overflowX".into(), crate::RValue::Keyword("hidden".into()));
            }
            let mut child = Values::new();
            child.insert(
                "textDecorationStyle".into(),
                crate::RValue::Keyword("wavy".into()),
            );
            let mut report = crate::RenderReport::default();
            let outer = enter_transform(&parent, &RenderEnv::default(), &mut report);
            assert!(report.unrenderable.is_empty());
            let inner = enter_transform(&child, &RenderEnv::default(), &mut report);
            leave_transform(inner);
            leave_transform(outer);
            assert_eq!(PLACED.with(std::cell::Cell::get), Placed::default());
            report.unrenderable.len()
        };
        let rotate = |degrees: f64| serde_json::json!({ "rotate": { "degrees": degrees } });
        let skew = serde_json::json!({ "skew": { "x": 20, "y": 0 } });
        assert_eq!(reported(skew, false), 1);
        // A rotation keeps the width of a stroke, but a rotated clip has slanted edges.
        assert_eq!(reported(rotate(20.0), false), 0);
        assert_eq!(reported(rotate(45.0), true), 1);
        assert_eq!(reported(rotate(90.0), true), 0);
        let double = serde_json::json!({ "scale": { "x": 2, "y": 2 } });
        assert_eq!(reported(double, true), 0);
    }
}
