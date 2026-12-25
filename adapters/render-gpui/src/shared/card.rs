//! Scrolls a painted component and finds the box under a pointer.

use super::{
    context::SharedPaintContext,
    layout::SharedLayout,
    painter::{Known, SharedPainter},
    pixel_snapping,
    projection::project,
    style_values::{Rect, frame, keyword},
};
use crate::{RenderEnv, paint_order::Step};
use dui_layout::BoxNode;
use gpui::{App, Pixels, Point, Window};
use std::collections::BTreeMap;

impl SharedPaintContext {
    fn overflow_x<'a>(&'a self, node: &BoxNode) -> Option<&'a str> {
        let values = self.styles.get(&node.id)?;
        keyword(values, "overflowX").or_else(|| keyword(values, "overflow"))
    }

    fn content_right(&self, node: &BoxNode) -> f64 {
        let text = node
            .text_lines
            .iter()
            .map(|line| node.x + line.x + line.width);
        let children = node.children.iter().map(|child| {
            let border = child.x + child.width;
            if matches!(
                self.overflow_x(child),
                Some("auto" | "scroll" | "hidden" | "clip")
            ) {
                border
            } else {
                border.max(self.content_right(child))
            }
        });
        text.chain(children).fold(node.x, f64::max)
    }

    fn scroll_limit(&self, node: &BoxNode) -> f64 {
        let right = node.x + node.width - node.border.right - node.scrollbar.right;
        (self.content_right(node) - right).max(0.)
    }

    pub(crate) fn scroll_card(
        &self,
        root: &BoxNode,
        rect: Rect,
        zoom: f32,
        at: Point<Pixels>,
        delta: Pixels,
    ) -> bool {
        rect.contains(&at)
            && zoom > 0.
            && self.scroll_horizontal(
                root,
                (at - rect.origin) * (1. / zoom),
                f64::from(f32::from(delta) / zoom),
            )
    }

    /// Whether the element of a box has a transform of its own.
    fn transforms(&self, node: &BoxNode) -> bool {
        node.placed_transform.is_some()
            || self
                .styles
                .get(&node.id)
                .is_some_and(crate::transform::has_own)
    }

    /// The box that shows at a point of the painted tree.
    pub(crate) fn hit<'a>(&self, root: &'a BoxNode, at: Point<Pixels>) -> Option<&'a BoxNode> {
        self.hit_in(root, crate::transform::Pointer::new(at))
    }

    fn hit_in<'a>(
        &self,
        node: &'a BoxNode,
        pointer: crate::transform::Pointer,
    ) -> Option<&'a BoxNode> {
        crate::transform::front_to_back(node, |through| {
            let pointer = pointer.enter(node, self.transforms(node))?;
            let at = pointer.local();
            let bounds = frame(node);
            if matches!(
                self.overflow_x(node),
                Some("auto" | "scroll" | "hidden" | "clip")
            ) && at.is_none_or(|at| at.x < bounds.left() || at.x >= bounds.right())
            {
                return None;
            }
            node.children
                .iter()
                .rev()
                .find_map(|child| self.hit_in(child, pointer))
                .or_else(|| (!through && at.is_some_and(|at| bounds.contains(&at))).then_some(node))
        })
    }

    /// Move the deepest proven horizontal scrollport that shows under a pointer.
    /// Return false at a boundary so the surrounding map can handle the gesture.
    pub fn scroll_horizontal(&self, root: &BoxNode, at: Point<Pixels>, delta: f64) -> bool {
        delta != 0.
            && delta.is_finite()
            && self
                .scroll_in(root, crate::transform::Pointer::new(at), delta)
                .is_some()
    }

    fn scroll_in(
        &self,
        node: &BoxNode,
        pointer: crate::transform::Pointer,
        delta: f64,
    ) -> Option<()> {
        crate::transform::front_to_back(node, |through| {
            let pointer = pointer.enter(node, self.transforms(node))?;
            let inside = pointer.local().is_some_and(|at| frame(node).contains(&at));
            // The planes of a 3D context can lie outside the box that holds them.
            if !inside && !crate::transform::holds_planes(node) {
                return None;
            }
            let offset = self
                .scroll_x
                .borrow()
                .get(&node.id)
                .copied()
                .unwrap_or_else(|| crate::viewer_scroll::initial_x(node));
            let content = pointer.scrolled(offset);
            if let Some(done) = node
                .children
                .iter()
                .rev()
                .find_map(|child| self.scroll_in(child, content, delta))
            {
                return Some(done);
            }
            if through || !inside || !matches!(self.overflow_x(node), Some("auto" | "scroll")) {
                return None;
            }
            // The gesture moves along the screen; the content moves along its own x axis.
            let delta = pointer.local_delta(delta)?;
            let limit = self.scroll_limit(node);
            let next = (offset - delta).clamp(0., limit);
            if (next - offset).abs() < 1e-6 {
                return None;
            }
            self.scroll_x.borrow_mut().insert(node.id.clone(), next);
            Some(())
        })
    }

    /// The tree as painted: the initial scroll offsets and sticky positions of layout, then the
    /// viewer's scrolling from there (`viewer_scroll`), without the boxes that are hidden.
    pub(crate) fn scrolled_root(&self, root: &BoxNode) -> BoxNode {
        fn shift(
            context: &SharedPaintContext,
            node: &mut BoxNode,
            offsets: &mut BTreeMap<String, f64>,
            inherited: f64,
        ) {
            let own = offsets
                .get_mut(&node.id)
                .map(|offset| {
                    crate::viewer_scroll::painted_shift(offset, node, context.scroll_limit(node))
                })
                .unwrap_or_default();
            node.x -= inherited;
            for line in &mut node.text_lines {
                line.x -= own;
                if let Some(marker) = &mut line.marker_symbol {
                    marker.x -= own;
                }
            }
            for ellipsis in &mut node.inline_ellipses {
                ellipsis.x -= own;
            }
            // Gaps are absolute, like the box, and scroll with its content.
            for gap in &mut node.gaps {
                gap.x -= inherited + own;
            }
            for child in &mut node.children {
                shift(context, child, offsets, inherited + own);
            }
        }
        // The initial scroll offsets and sticky positions of layout come first; a viewer
        // scroll moves the content from there.
        let mut projected = dui_layout::scrolled(root);
        super::hidden_boxes::drop_hidden(&mut projected, &self.styles);
        let mut offsets = self.scroll_x.borrow_mut();
        if !offsets.is_empty() {
            shift(self, &mut projected, &mut offsets, 0.);
        }
        projected
    }
}

type Steps<'a> = Vec<Step<'a>>;

self_cell::self_cell!(
    /// The boxes of a screen at one place and scale, with the steps that paint them.
    struct Ordered {
        owner: BoxNode,
        #[covariant]
        dependent: Steps,
    }
);

/// What the painter of a screen reads besides its boxes.
#[derive(Clone, Copy)]
pub(crate) struct Screen<'a> {
    pub layout: &'a SharedLayout,
    pub context: &'a SharedPaintContext,
    pub env: &'a RenderEnv,
    pub background: u32,
}

impl<'a> Screen<'a> {
    fn painter(&self, root: &'a BoxNode, scale: f32, known: Known) -> SharedPainter<'a> {
        SharedPainter::new(self.context, self.env, &self.layout.coverage, scale)
            .with_known(known)
            .with_canvas(&root.id, self.background)
    }
}

/// The boxes of a screen at one place and scale, ready to paint.
pub(crate) struct PlacedCard {
    boxes: Boxes,
    scale: f32,
    known: Known,
}

enum Boxes {
    /// Without an order yet.
    Placed(Box<BoxNode>),
    Ordered(Ordered),
    /// While they get their order.
    Taken,
}

impl PlacedCard {
    pub(crate) fn new(
        screen: Screen,
        (origin, scale): (Point<Pixels>, f32),
        window: &Window,
    ) -> Self {
        let context = screen.context;
        let mut root = context.scrolled_root(&screen.layout.tree.root);
        project(&mut root, origin, scale.into());
        let device = f64::from(window.scale_factor());
        let zoomed = (scale - 1.0).abs() > f32::EPSILON;
        if !zoomed {
            pixel_snapping::settle_edges(&mut root, &context.styles, device);
        }
        pixel_snapping::apply(&mut root, &context.styles, device, zoomed);
        Self {
            boxes: Boxes::Placed(Box::new(root)),
            scale,
            known: Known::default(),
        }
    }

    /// Finds the order in which the boxes are painted, which takes time of its own. Returns
    /// whether it was not known yet.
    pub(crate) fn order(&mut self, screen: Screen) -> bool {
        let root = match std::mem::replace(&mut self.boxes, Boxes::Taken) {
            Boxes::Placed(root) => *root,
            done @ (Boxes::Ordered(_) | Boxes::Taken) => {
                self.boxes = done;
                return false;
            }
        };
        self.boxes = Boxes::Ordered(Ordered::new(root, |root| {
            let painter = screen.painter(root, self.scale, Known::default());
            let steps = painter.order_tree(root);
            self.known = painter.into_known();
            steps
        }));
        true
    }

    /// Paints the screen, or the steps whose turn it is.
    pub(crate) fn paint(&mut self, screen: Screen, window: &mut Window, cx: &mut App) {
        self.order(screen);
        let Boxes::Ordered(boxes) = &self.boxes else {
            return;
        };
        let known = std::mem::take(&mut self.known);
        self.known = boxes.with_dependent(|root, steps| {
            let painter = screen.painter(root, self.scale, known);
            painter.paint_tree(root, steps, window, cx);
            painter.into_known()
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::{RValue::Keyword, shared::context::SharedPaintContext};
    use dui_layout::BoxNode;
    use gpui::{Bounds, point, px, size};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    #[test]
    fn horizontal_input_requires_proven_overflow_and_clamps_without_moving_the_port() {
        let root: BoxNode = serde_json::from_value(
            json!({"id":"port","kind":"element","x":10,"y":20,"width":390,"height":60,
            "children":[{"id":"row","kind":"element","x":10,"y":20,"width":760,"height":60}]}),
        )
        .expect("scroll fixture");
        let at = point(px(50.), px(40.));
        for mode in ["hidden", "clip", "visible", "auto", "scroll"] {
            let mut context = SharedPaintContext::default();
            context
                .styles
                .entry("port".into())
                .or_default()
                .insert("overflowX".into(), Keyword(mode.into()));
            assert!(!context.scroll_horizontal(&root, point(px(0.), px(0.)), -100.));
            if !matches!(mode, "auto" | "scroll") {
                assert!(!context.scroll_horizontal(&root, at, -100.));
                continue;
            }
            assert!(context.scroll_horizontal(&root, at, -500.));
            let projected = context.scrolled_root(&root);
            assert_eq!(projected.x, 10.);
            assert_eq!(projected.children[0].x, -360.);
            assert!(!context.scroll_horizontal(&root, at, -1.));
            assert!(context.scroll_horizontal(&root, at, 500.));
            assert_eq!(context.scrolled_root(&root).children[0].x, 10.);
        }
        assert!(!SharedPaintContext::default().scroll_horizontal(&root, at, -1.));
    }

    #[test]
    fn the_painted_frame_starts_at_the_initial_scroll_offset() {
        let root: BoxNode = serde_json::from_value(json!({
            "id":"port","kind":"element","x":0,"y":0,"width":100,"height":40,
            "scrollOffset":{"x":0,"y":30},
            "children":[{"id":"item","kind":"element","x":0,"y":60,"width":100,"height":20,
                "scrollShift":{"x":0,"y":-30}}]
        }))
        .expect("scrolled port");
        let projected = SharedPaintContext::default().scrolled_root(&root);
        assert_eq!(projected.y, 0.);
        assert_eq!(projected.children[0].y, 30.);
    }

    #[test]
    fn viewer_scrolling_starts_at_the_initial_offset_and_reaches_the_start() {
        // A 390px `overflow-x: auto` port with 760px of content, at `scrollLeft = 300` from
        // layout. Chrome lets the user scroll back to 0 and on to the limit of 370.
        let root: BoxNode = serde_json::from_value(json!({
            "id":"port","kind":"element","x":0,"y":0,"width":390,"height":40,
            "scrollOffset":{"x":300,"y":0},
            "children":[{"id":"wide","kind":"element","x":0,"y":0,"width":760,"height":40,
                "scrollShift":{"x":-300,"y":0},
                "children":[{"id":"inner","kind":"element","x":400,"y":0,"width":100,"height":40,
                    "scrollShift":{"x":-300,"y":0},
                    "children":[{"id":"late","kind":"element","x":400,"y":0,"width":300,
                        "height":40,"scrollShift":{"x":-300,"y":0}}]}]}]
        }))
        .expect("scrolled port");
        let mut ctx = SharedPaintContext::default();
        for id in ["port", "inner"] {
            ctx.styles
                .entry(id.into())
                .or_default()
                .insert("overflowX".into(), Keyword("auto".into()));
        }
        let at = |x: f32| point(px(x), px(20.));
        assert_eq!(ctx.scrolled_root(&root).children[0].x, -300.);
        // The nested port is painted at 100..200; the pointer there finds it.
        assert!(ctx.scroll_horizontal(&root, at(150.), -50.));
        assert_eq!(ctx.scroll_x.borrow()["inner"], 50.);
        assert!(!ctx.scroll_x.borrow().contains_key("port"));
        // Back to the start of the outer port, past the initial offset.
        assert!(ctx.scroll_horizontal(&root, at(20.), 300.));
        assert_eq!(ctx.scroll_x.borrow()["port"], 0.);
        assert_eq!(ctx.scrolled_root(&root).children[0].x, 0.);
        assert!(!ctx.scroll_horizontal(&root, at(20.), 10.));
        // And on to its limit.
        assert!(ctx.scroll_horizontal(&root, at(20.), -1000.));
        assert_eq!(ctx.scroll_x.borrow()["port"], 370.);
        assert_eq!(ctx.scrolled_root(&root).children[0].x, -370.);
    }

    #[test]
    fn pointers_follow_the_painted_box() {
        // Chrome, a 400px scroller at `left: 50%` of 1200px with `translateX(-50%)`: its box
        // is at x 600 in layout and 400 on the screen. `elementFromPoint(450, 270)` is in the
        // scroller, `elementFromPoint(900, 270)` is not.
        let node = |transform: Value, extra: Value| {
            let mut node = serde_json::json!({
                "id": "port", "kind": "element", "x": 600, "y": 200, "width": 400, "height": 100,
                "children": [{"id": "wide", "kind": "element", "x": 600, "y": 200,
                    "width": 900, "height": 100, "children": []}],
                "transform": {"local": transform,
                    "page": [[1,0,0],[0,1,0],[0,0,1]],
                    "pageDepth": dui_layout::transform::IDENTITY}
            });
            for (name, value) in extra.as_object().into_iter().flatten() {
                node["transform"][name] = value.clone();
            }
            serde_json::from_value::<BoxNode>(serde_json::json!({
                "id": "root", "kind": "element", "x": 0, "y": 0, "width": 1200, "height": 500,
                "children": [node]
            }))
            .unwrap()
        };
        let context = || {
            let mut context = SharedPaintContext::default();
            context.styles.insert(
                "port".into(),
                std::sync::Arc::new(BTreeMap::from([(
                    "overflowX".into(),
                    crate::RValue::Keyword("auto".into()),
                )])),
            );
            context
        };
        let at = |x: f32, y: f32| point(px(x), px(y));
        let moved = node(
            serde_json::json!([[1, 0, 0, -200], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]),
            Value::Null,
        );
        let paint = context();
        let hit = |tree: &BoxNode, x, y| paint.hit(tree, at(x, y)).map(|node| node.id.clone());
        assert_eq!(hit(&moved, 450., 270.).as_deref(), Some("wide"));
        assert_eq!(hit(&moved, 900., 270.).as_deref(), Some("root"));
        assert!(!paint.scroll_horizontal(&moved, at(900., 270.), -50.));
        assert!(paint.scroll_horizontal(&moved, at(450., 270.), -50.));
        assert_eq!(paint.scroll_x.borrow()["port"], 50.);
        // Under `rotate(180deg)` around the centre the content moves against the gesture,
        // and under `scale(2)` by half of it.
        let turned = node(
            serde_json::json!([[-1, 0, 0, 400], [0, -1, 0, 100], [0, 0, 1, 0], [0, 0, 0, 1]]),
            Value::Null,
        );
        let paint = context();
        assert!(!paint.scroll_horizontal(&turned, at(700., 250.), -50.));
        assert!(paint.scroll_horizontal(&turned, at(700., 250.), 50.));
        assert_eq!(paint.scroll_x.borrow()["port"], 50.);
        let large = node(
            serde_json::json!([[2, 0, 0, -200], [0, 2, 0, -50], [0, 0, 1, 0], [0, 0, 0, 1]]),
            Value::Null,
        );
        let paint = context();
        assert!(paint.scroll_horizontal(&large, at(1150., 250.), -50.));
        assert_eq!(paint.scroll_x.borrow()["port"], 25.);
        // What does not show cannot be hit.
        let away = node(
            serde_json::json!([[-1, 0, 0, 400], [0, 1, 0, 0], [0, 0, -1, 0], [0, 0, 0, 1]]),
            serde_json::json!({"backFaceHidden": true}),
        );
        assert_eq!(
            context()
                .hit(&away, at(700., 250.))
                .map(|node| node.id.clone())
                .as_deref(),
            Some("root")
        );
    }

    #[test]
    fn nested_horizontal_scroll_chains_at_edges_and_tracks_zoom_and_inspection() {
        let mut root: BoxNode = serde_json::from_value(json!({
            "id":"outer","kind":"element","x":0,"y":0,"width":100,"height":40,
            "children":[{"id":"inner","kind":"element","x":0,"y":0,"width":150,"height":40,
                "children":[{"id":"late","kind":"element","x":150,"y":0,"width":100,"height":40}]}]
        }))
        .expect("nested ports");
        let mut ctx = SharedPaintContext::default();
        for id in ["outer", "inner"] {
            ctx.styles
                .entry(id.into())
                .or_default()
                .insert("overflowX".into(), Keyword("auto".into()));
        }
        let other = ctx.clone();
        let card = Bounds {
            origin: point(px(20.), px(10.)),
            size: size(px(200.), px(80.)),
        };
        let at = point(px(170.), px(30.));
        assert!(!ctx.scroll_card(&root, card, 2., point(px(0.), px(0.)), px(-200.)));
        assert!(ctx.scroll_card(&root, card, 2., at, px(-200.)));
        let projected = ctx.scrolled_root(&root);
        assert_eq!(projected.children[0].x, 0.);
        assert_eq!(projected.children[0].children[0].x, 50.);
        assert_eq!(
            ctx.hit(&projected, point(px(75.), px(10.)))
                .expect("visible")
                .id,
            "late"
        );
        assert!(ctx.hit(&projected, point(px(120.), px(10.))).is_none());
        assert_eq!(other.scrolled_root(&root).children[0].children[0].x, 150.);
        assert!(ctx.scroll_card(&root, card, 2., at, px(-100.)));
        assert_eq!(ctx.scrolled_root(&root).children[0].x, -50.);
        assert!(!ctx.scroll_card(&root, card, 2., at, px(-100.)));
        root.width = 300.;
        root.children[0].width = 300.;
        assert_eq!(ctx.scrolled_root(&root).children[0].children[0].x, 150.);
    }
}
