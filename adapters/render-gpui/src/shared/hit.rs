//! Finds the box under a pointer.
//!
//! The box in front takes the pointer, so the search goes through the order of painting
//! backwards (CSS 2.2 Appendix E): in each stacking context the positioned layer by
//! `zIndex`, then the flow, then what has a negative `zIndex`, then the box itself. Within
//! the flow the later box is in front, whether a float or a block.

use super::{context::SharedPaintContext, painter::paints_own_style, style_values::frame};
use crate::{
    paint_order::{Effect, Raised, lays_out_items, raised},
    transform::{Pointer, forms_stacking_context, front_to_back},
};
use dui_layout::BoxNode;
use gpui::{Pixels, Point};

/// A box of the positioned layer, and the pointer as it reaches the box.
struct Layered<'a> {
    node: &'a BoxNode,
    place: Raised,
    pointer: Pointer,
}

/// Whether a box has a point. The box around an inline box that goes on over several lines
/// also has the words before and after it. In the positioned layer it is in front of them, so
/// there only its part on each line counts.
fn holds(node: &BoxNode, in_front: bool, at: Point<Pixels>) -> bool {
    let parts = &node.inline_fragments;
    let bounds = frame(node);
    bounds.contains(&at)
        && (!in_front
            || parts.is_empty()
            || parts.iter().any(|part| {
                let (x, y) = (
                    f64::from(at.x - bounds.left()),
                    f64::from(at.y - bounds.top()),
                );
                x >= part.x && x < part.x + part.width && y >= part.y && y < part.y + part.height
            }))
}

impl SharedPaintContext {
    /// The box that shows at a point of the painted tree.
    pub(crate) fn hit<'a>(&self, root: &'a BoxNode, at: Point<Pixels>) -> Option<&'a BoxNode> {
        self.hit_at(root, at).map(|(node, _)| node)
    }

    /// The box under a pointer, and the pointer on the plane of that box.
    pub(crate) fn hit_at<'a>(
        &self,
        root: &'a BoxNode,
        at: Point<Pixels>,
    ) -> Option<(&'a BoxNode, Point<Pixels>)> {
        let place = Raised {
            level: (None, 0),
            context: true,
        };
        self.hit_in(root, Pointer::new(at), Some(place))
    }

    /// Where the positioned layer has a box. `item` is whether its parent lays out flex or
    /// grid items.
    fn raised(&self, node: &BoxNode, item: bool) -> Option<Raised> {
        let effect = Effect {
            group: node.transform.is_some() || self.clips.contains_key(&node.id),
            holds_fixed: node.contains_positioned.fixed,
        };
        let values = paints_own_style(node)
            .then(|| self.styles.get(&node.id))
            .flatten();
        let Some(values) = values else {
            // A box of layout alone, such as a copy that layout moved.
            return effect.group.then_some(Raised {
                level: (None, 0),
                context: true,
            });
        };
        let group = effect.group
            || values.contains_key("maskLayers")
            || node.inline_fragments.is_empty() && forms_stacking_context(values);
        raised(values, item, Effect { group, ..effect })
    }

    /// The pointer on the plane of a box, `None` when nothing in the box can be hit.
    fn reach(&self, node: &BoxNode, pointer: Pointer) -> Option<Pointer> {
        let pointer = pointer.enter(node, self.transforms(node))?;
        let bounds = frame(node);
        let cut = matches!(
            self.overflow_x(node),
            Some("auto" | "scroll" | "hidden" | "clip")
        ) && pointer
            .local()
            .is_none_or(|at| at.x < bounds.left() || at.x >= bounds.right());
        (!cut).then_some(pointer)
    }

    /// The children of a box, each with its place in the positioned layer.
    fn placed<'a>(
        &self,
        node: &'a BoxNode,
    ) -> impl DoubleEndedIterator<Item = (&'a BoxNode, Option<Raised>)> {
        let items = lays_out_items(self.styles.get(&node.id));
        let children = node.children.iter();
        children.map(move |child| (child, self.raised(child, items)))
    }

    /// The positioned layer of the stacking context around a box, in tree order.
    fn layered<'a>(&self, node: &'a BoxNode, pointer: Pointer, out: &mut Vec<Layered<'a>>) {
        for (child, place) in self.placed(node) {
            if let Some(place) = place {
                out.push(Layered {
                    node: child,
                    place,
                    pointer,
                });
            }
            if place.is_none_or(|place| !place.context)
                && let Some(pointer) = self.reach(child, pointer)
            {
                self.layered(child, pointer, out);
            }
        }
    }

    /// `place` is that of the box in the positioned layer. What is raised inside a box that is
    /// no stacking context is found by the one around it.
    fn hit_in<'a>(
        &self,
        node: &'a BoxNode,
        pointer: Pointer,
        place: Option<Raised>,
    ) -> Option<(&'a BoxNode, Point<Pixels>)> {
        front_to_back(node, |through| {
            let pointer = self.reach(node, pointer)?;
            let mut layered = Vec::new();
            if place.is_some_and(|place| place.context) {
                self.layered(node, pointer, &mut layered);
                layered.sort_by_key(|layer| layer.place.level);
            }
            let split = layered.partition_point(|layer| layer.place.level < (None, 0));
            let (behind, before) = layered.split_at(split);
            let layer =
                |layer: &Layered<'a>| self.hit_in(layer.node, layer.pointer, Some(layer.place));
            let mut flow = self.placed(node).rev().filter(|(_, place)| place.is_none());
            (before.iter().rev().find_map(layer))
                .or_else(|| flow.find_map(|(child, _)| self.hit_in(child, pointer, None)))
                .or_else(|| behind.iter().rev().find_map(layer))
                .or_else(|| {
                    let at = pointer.local()?;
                    (!through && holds(node, place.is_some(), at)).then_some((node, at))
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::point;
    use serde_json::json;

    #[test]
    fn only_a_positioned_inline_box_is_hit_by_its_lines_alone() {
        // `<a><span style="display: block">` has parts without a width before and after the
        // block, and Chrome 159 still answers with the link beside the block.
        let root: BoxNode = serde_json::from_value(json!({
            "id": "root", "kind": "element", "x": 0, "y": 0, "width": 100, "height": 40,
            "children": [{"id": "link", "kind": "element", "x": 0, "y": 0, "width": 60,
                "height": 20, "inlineFragments": [
                    {"line": 0, "x": 0, "y": 0, "width": 0, "height": 0},
                    {"line": 1, "x": 0, "y": 20, "width": 0, "height": 0}
                ]}]
        }))
        .expect("boxes");
        let mut context = SharedPaintContext::default();
        let hit = |context: &SharedPaintContext| {
            let at = point(gpui::px(40.), gpui::px(10.));
            context.hit(&root, at).map(|node| node.id.clone())
        };
        assert_eq!(hit(&context).as_deref(), Some("link"));
        let relative = [(
            "position".to_owned(),
            crate::RValue::Keyword("relative".into()),
        )];
        let relative = std::sync::Arc::new(relative.into());
        context.styles.insert("link".into(), relative);
        assert_eq!(hit(&context).as_deref(), Some("root"));
    }
}
