//! The boxes that a transform only moves and scales, at the place where they are painted. A
//! card is painted in several runs; every run after the first finds them here with their
//! order, because working it out again could take a run all the time it has.

use super::{
    paint_tree::collect_raised,
    painter::{Known, SharedPainter},
};
use crate::{
    paint_order::{Painted, Step, order_inside},
    transform::Moved,
};
use dui_layout::BoxNode;
use std::collections::BTreeMap;

type Steps<'a> = Vec<Step<'a>>;

self_cell::self_cell!(
    /// Boxes at one place and scale, with the steps that paint them.
    pub(super) struct Ordered {
        owner: BoxNode,
        #[covariant]
        dependent: Steps,
    }
);

/// The groups moved so far, by the id of their box.
pub(super) type MovedGroups = BTreeMap<String, MovedGroup>;

pub(super) struct MovedGroup {
    /// The box it is a copy of, where it is moved to and the scale of the painter there.
    of: (*const BoxNode, Moved, f32),
    boxes: Ordered,
    known: Known,
}

impl SharedPainter<'_> {
    /// Calls `paint` with the box of a group where `to` moves it, the steps inside it and the
    /// painter for them.
    pub(super) fn with_moved(
        &self,
        of: &Painted,
        to: Moved,
        paint: impl for<'n> FnOnce(&SharedPainter<'n>, &Painted<'n>, &[Step<'n>]),
    ) {
        let scale = self.scale * to.scale as f32;
        let place = (std::ptr::from_ref(of.node), to, scale);
        let kept = self.moved.borrow_mut().remove(&of.node.id);
        let MovedGroup { boxes, known, .. } = kept
            .filter(|kept| kept.of == place)
            .unwrap_or_else(|| self.move_group(of, place));
        let known = boxes.with_dependent(|node, steps| {
            let painter =
                SharedPainter::new(self.context, self.env, self.coverage, scale).with_known(known);
            let of = Painted {
                node,
                opacity: of.opacity,
            };
            paint(&painter, &of, steps);
            painter.into_known()
        });
        let group = MovedGroup {
            of: place,
            boxes,
            known,
        };
        self.moved.borrow_mut().insert(of.node.id.clone(), group);
    }

    fn move_group(&self, of: &Painted, place: (*const BoxNode, Moved, f32)) -> MovedGroup {
        let (_, to, scale) = place;
        let mut known = Known::default();
        // The boxes moved, so the steps of the old ones do not apply.
        let boxes = Ordered::new(to.boxes(of.node), |node| {
            let painter = SharedPainter::new(self.context, self.env, self.coverage, scale);
            let of = Painted {
                node,
                opacity: of.opacity,
            };
            let steps = order_inside(&painter, of);
            collect_raised(&steps, &mut painter.raised.borrow_mut());
            known = painter.into_known();
            steps
        });
        MovedGroup {
            of: place,
            boxes,
            known,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        RenderEnv,
        shared::{context::SharedPaintContext, text_runs::GlyphCoverage},
    };
    use serde_json::json;

    /// Where the boxes and the steps of a moved group are kept, with the place of its child.
    fn seen(painter: &SharedPainter, node: &BoxNode, x: f64) -> (usize, usize, f64) {
        let mut seen = None;
        let of = Painted { node, opacity: 1.0 };
        let to = Moved {
            scale: 1.0,
            x,
            y: 0.0,
        };
        painter.with_moved(&of, to, |_, of, steps| {
            assert!(!steps.is_empty());
            seen = Some((
                std::ptr::from_ref(of.node) as usize,
                steps.as_ptr() as usize,
                of.node.children[0].x,
            ));
        });
        seen.expect("the group is painted")
    }

    #[test]
    fn the_runs_of_a_picture_order_a_moved_group_once() {
        let node: BoxNode = serde_json::from_value(json!({
            "id":"group","kind":"element","x":0,"y":0,"width":100,"height":40,
            "children":[{"id":"child","kind":"element","x":10,"y":0,"width":50,"height":20}]
        }))
        .expect("boxes");
        let context = SharedPaintContext::default();
        let (env, coverage) = (RenderEnv::default(), GlyphCoverage::default());
        let painter = |known| SharedPainter::new(&context, &env, &coverage, 1.0).with_known(known);

        let first = painter(Known::default());
        let made = seen(&first, &node, 30.0);
        assert_eq!(made.2, 40.0);
        // The next run has another painter, which knows what this one found out.
        let next = painter(first.into_known());
        assert_eq!(seen(&next, &node, 30.0), made);
        // At another place it is another group.
        assert_eq!(seen(&next, &node, 70.0).2, 80.0);
    }
}
