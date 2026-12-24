//! Walks a box tree in paint order, with its planes, transforms and groups.

use super::{
    clip_path,
    clips::{overflow_clip, with_clip},
    context::SharedPaintContext,
    control_text, control_value,
    controls::select_is_closed,
    drawing::Part,
    edge_cutout, fragment_parts, group, media_controls, native_controls,
    painter::{SharedPainter, hidden, paints_own_style},
    repeated_copy,
    style_values::{Values, frame, keyword},
    surface_light,
    text_runs::GlyphCoverage,
};
use crate::{
    RenderEnv, hsla,
    paint_order::{Chain, Effect, Painted, Step, Styles},
    turns,
};
use dui_layout::{BoxNode, BoxTree, TextLineFragment};
use gpui::{App, IntoElement, Styled, Window, fill};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Whether a form control keeps its native look. Everything else is painted as a plain CSS
/// box.
pub(super) fn control_native_chrome(
    node: &Value,
    values: &BTreeMap<String, crate::RValue>,
) -> bool {
    native_controls::native(node, values)
        || control_value::is_bar(node) && control_value::native(node, values)
}

pub(super) fn collect_raised(steps: &[Step], out: &mut BTreeSet<String>) {
    for step in steps {
        match step {
            Step::Raised(of, _, _) => {
                out.insert(of.node.id.clone());
            }
            Step::Group(_, _, steps) => collect_raised(steps, out),
            Step::Decoration(..)
            | Step::TableLines(..)
            | Step::Content(..)
            | Step::Outline(..)
            | Step::Foreground(..) => {}
        }
    }
}

impl Styles for SharedPainter<'_> {
    fn style(&self, node: &BoxNode) -> Option<&Values> {
        // A text run lists the values it inherits; none of them places a box.
        paints_own_style(node)
            .then(|| self.context.styles.get(&node.id))
            .flatten()
    }

    fn opacity(&self, node: &BoxNode) -> Option<f32> {
        self.context.opacities.get(&node.id).copied()
    }

    fn affects_descendants(&self, node: &BoxNode) -> bool {
        self.style(node).is_some_and(|values| {
            keyword(values, "backgroundClip") == Some("text")
                || overflow_clip(node, values, frame(node)).is_some()
        })
    }

    fn is_leaf(&self, node: &BoxNode) -> bool {
        // An SVG image already includes its entire subtree, including text runs.
        self.is_image(node)
            || self
                .context
                .nodes
                .get(&node.id)
                .is_some_and(select_is_closed)
            || self
                .style(node)
                .is_some_and(|values| keyword(values, "contentVisibility") == Some("hidden"))
    }

    fn draws_over(&self, node: &BoxNode) -> bool {
        self.drawing_around(node).is_some()
            || !node.scroll_edge_lines.is_empty()
            || node.scroll_indicators.is_some()
            || self.style(node).is_some_and(surface_light::lit)
    }

    fn effect(&self, node: &BoxNode) -> Effect {
        if let Some((known, effect)) = self.effects.borrow().get(&node.id)
            && *known == (std::ptr::from_ref(node), node.transform.is_some())
        {
            return *effect;
        }
        let mut effect = self.base_effect(node);
        // A stacking context with blend modes inside, and a backdrop root with backdrop
        // filters inside, are drawn as CPU groups.
        effect.group |= group::pending_effect(self, node).is_some();
        let known = (std::ptr::from_ref(node), node.transform.is_some());
        self.effects
            .borrow_mut()
            .insert(node.id.clone(), (known, effect));
        effect
    }
}

impl SharedPainter<'_> {
    /// The effects of a box that do not depend on its descendants.
    pub(super) fn base_effect(&self, node: &BoxNode) -> Effect {
        let Some(values) = paints_own_style(node)
            .then(|| self.context.styles.get(&node.id))
            .flatten()
        else {
            // A box of layout alone, such as the copied lines of a repeated box, still has the
            // place and the tint that layout gave it.
            let placed = node.transform.is_some();
            return Effect {
                group: placed || repeated_copy::tint(node).is_some(),
                holds_fixed: placed,
            };
        };
        let mut effect = crate::effects::effect(values, self.env);
        effect.group |= self.context.clips.contains_key(&node.id);
        // Group opacity, mask borders, reflections, blend modes and backdrop filters are
        // drawn by the CPU group.
        effect.group |= group::own_effect(self, node).is_some() || group::layer(self, node);
        // A repeated copy is tinted as a whole.
        effect.group |= repeated_copy::tint(node).is_some();
        // An inline box with line fragments takes no transform (CSS Transforms 1 §3).
        if node.transform.is_some()
            || node.inline_fragments.is_empty() && crate::transform::forms_stacking_context(values)
        {
            effect.group = true;
            effect.holds_fixed = true;
        }
        effect
    }
}

impl<'a> SharedPainter<'a> {
    /// The steps that paint a tree, after a look at what they need to know of all of it.
    pub(super) fn order_tree<'n>(&self, root: &'n BoxNode) -> Vec<Step<'n>> {
        self.find_light_anchors(root);
        self.find_glass(root);
        let steps = crate::paint_order::order(self, root);
        collect_raised(&steps, &mut self.raised.borrow_mut());
        steps
    }

    /// Paints the steps of [`Self::order_tree`].
    pub(super) fn paint_tree(
        &self,
        root: &'a BoxNode,
        steps: &[Step<'a>],
        window: &mut Window,
        cx: &mut App,
    ) {
        self.paint_steps(steps, window, cx);
        turns::step(|| {
            // Blend modes and backdrop filters whose backdrop is the page.
            self.paint_page(root, steps, window, cx);
            self.paint_selection_handles(root, window);
        });
    }

    fn paint_steps(&self, steps: &[Step<'a>], window: &mut Window, cx: &mut App) {
        turns::walk(steps.len(), |at| {
            let step = &steps[at];
            if let Step::Group(of, clips, steps) = step {
                if of.opacity > 0.0 {
                    self.paint_clipped((step, clips), window, cx, &mut |window, cx| {
                        self.paint_planes(of, steps, window, cx)
                    });
                }
            // A pass over one plane of a 3D scene leaves out what lies on the others.
            } else if crate::transform::in_plane() {
                let tmp = web_time::Instant::now();
                turns::step(|| self.paint_step(step, window, cx));
                let tmp = tmp.elapsed().as_secs_f64() * 1e3;
                if tmp > 12.0 {
                    println!("TMP step {tmp:.1} {}", step_name(step));
                }
            }
        });
    }

    fn paint_step(&self, step: &Step<'a>, window: &mut Window, cx: &mut App) {
        match step {
            Step::Decoration(of, clips) => {
                if self.decorates(of) {
                    self.paint_clipped((step, clips), window, cx, &mut |window, cx| {
                        self.paint_decoration(of, window);
                        self.paint_particles(of, window, cx);
                        self.paint_drawing_side(of, Part::Under, window, cx);
                    });
                }
            }
            Step::TableLines(of, clips) => {
                if of.opacity > 0.0 {
                    self.paint_clipped((step, clips), window, cx, &mut |window, _| {
                        self.paint_table_lines(of, window)
                    });
                }
            }
            Step::Content(of, clips, inside) => {
                if of.opacity <= 0.0 {
                    return;
                }
                if self.is_image(of.node) {
                    self.paint_clipped((step, clips), window, cx, &mut |window, cx| {
                        self.paint_image(of, window, cx)
                    });
                }
                if self.has_content(of.node) {
                    self.paint_clipped((step, inside), window, cx, &mut |window, cx| {
                        self.paint_content(of, window, cx)
                    });
                }
            }
            Step::Raised(of, container, clips) => {
                if of.opacity > 0.0 {
                    self.paint_clipped((step, clips), window, cx, &mut |window, cx| {
                        self.paint_inline_box(of.node, of.opacity, window, cx);
                        self.paint_inline_boxes(of.node, of.opacity, window, cx);
                        self.paint_lines(container, Some(&of.node.id), of.opacity, window, cx);
                    });
                }
            }
            Step::Outline(of, clips) => {
                if of.opacity > 0.0 {
                    self.paint_handle_in(of, clips, window);
                }
                if of.opacity > 0.0
                    && self
                        .style(of.node)
                        .is_some_and(|values| values.contains_key("outlineStyle"))
                {
                    self.paint_clipped((step, clips), window, cx, &mut |window, _| {
                        self.paint_outline(of, window)
                    });
                }
            }
            Step::Foreground(of, clips) => {
                if of.opacity > 0.0 {
                    self.paint_clipped((step, clips), window, cx, &mut |window, cx| {
                        self.paint_foreground(of, window);
                        self.paint_drawing_side(of, Part::Over, window, cx);
                        self.paint_light(of, window);
                        self.paint_scroll_edge_lines(of.node, of.opacity, window);
                        self.paint_scroll_indicators(of, window);
                    });
                }
            }
            // Painted by `paint_steps`, step by step.
            Step::Group(..) => {}
        }
    }

    /// The handle that resizes a box, in the clips around it.
    fn paint_handle_in(&self, of: &Painted<'a>, clips: &Chain<'a>, window: &mut Window) {
        if self
            .style(of.node)
            .is_some_and(|values| values.contains_key("resizeHandle"))
        {
            self.within(clips, true, window, &mut |window| {
                self.paint_resize_handle(of, window)
            });
        }
    }

    /// Paints under the clips and glyph backgrounds of the boxes around a step.
    /// Without `round`, the clips keep the corners of their rectangles.
    pub(super) fn within(
        &self,
        chain: &Chain<'a>,
        round: bool,
        window: &mut Window,
        paint: &mut dyn FnMut(&mut Window),
    ) {
        let Some(link) = chain else {
            return paint(window);
        };
        self.within(&link.outer, round, window, &mut |window| {
            let node = link.of.node;
            let values = self.values(node);
            let parts = fragment_parts::background_areas(node, &values);
            let _glyphs = crate::glyph_paint::enter(&node.id, parts, &values, link.of.opacity);
            let clip = overflow_clip(node, &values, crate::transform::local_mask(window));
            match clip.map(|(area, radii)| (area, if round { radii } else { Default::default() })) {
                Some((area, radii)) => match edge_cutout::clip(node, &values) {
                    Some(cut) => with_clip(window, area, radii, &mut |window: &mut Window| {
                        clip_path::with_all(window, std::slice::from_ref(&cut), &mut *paint)
                    }),
                    None => with_clip(window, area, radii, &mut *paint),
                },
                None => paint(window),
            }
        });
    }

    /// Paints a group once, or once for every plane of the 3D scene it is the root of, from
    /// back to front (CSS Transforms 2 §6).
    fn paint_planes(
        &self,
        of: &Painted<'a>,
        steps: &[Step<'a>],
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(order) = crate::transform::depth_order(of.node) else {
            return self.paint_transformed(of, steps, window, cx);
        };
        turns::walk(order.len(), |index| {
            crate::transform::with_plane(of.node, order, index, || {
                self.paint_transformed(of, steps, window, cx);
            });
        });
    }

    fn paint_transformed(
        &self,
        of: &Painted<'a>,
        steps: &[Step<'a>],
        window: &mut Window,
        cx: &mut App,
    ) {
        let node = of.node;
        crate::transform::enter_plane(node, |_| {
            let Some(transform) = &node.transform else {
                return self.paint_group(of, steps, window, cx);
            };
            // A transform layout placed on the box (a wheel row, a lens, a depth alignment
            // or a copy) is its own as well.
            let own = node.placed_transform.is_some()
                || self.style(node).is_some_and(crate::transform::has_own);
            // The text clip of an ancestor leaves out what has a transform of its own
            // (measured in Chrome); its own text clip still applies.
            let _glyphs = own.then(crate::glyph_paint::suspend);
            crate::transform::paint(
                node,
                transform,
                own,
                self.scale,
                window,
                cx,
                |target, scale, window, cx| {
                    if std::ptr::eq(target, node) {
                        return self.paint_group(of, steps, window, cx);
                    }
                    // The boxes moved, so the steps of the old ones no longer apply.
                    let painter = SharedPainter::new(self.context, self.env, self.coverage, scale);
                    let of = Painted {
                        node: target,
                        opacity: of.opacity,
                    };
                    let steps = crate::paint_order::order_inside(&painter, of);
                    collect_raised(&steps, &mut painter.raised.borrow_mut());
                    painter.paint_group(&of, &steps, window, cx);
                },
            );
        });
    }

    /// The effects of one box on everything it holds.
    fn paint_group(&self, of: &Painted<'a>, steps: &[Step<'a>], window: &mut Window, cx: &mut App) {
        let node = of.node;
        let areas = self
            .context
            .clips
            .get(&node.id)
            .map(|clips| group::clip_areas(self, node, clips));
        // A clip shape drawn by the CPU group has its antialiased edge and no row clip.
        if areas.is_some() && self.paint_cpu_group(of, steps, window, cx) {
            return;
        }
        let tried = areas.is_some();
        // A colour filter that never clamps is exact per painted colour; see `color_filter`.
        // The tint of a repeated copy multiplies what its own filter gives.
        let own = self
            .style(node)
            .and_then(|values| crate::effects::matrix(values, self.env));
        let matrix = match (repeated_copy::tint(node), own) {
            (Some(tint), Some(own)) => Some(tint.after(&own)),
            (tint, own) => tint.or(own),
        };
        let mut filtered = |window: &mut Window| {
            // Opacity, a filter or a mask over content may be drawn as one CPU group.
            if !tried && self.paint_cpu_group(of, steps, window, cx) {
                return;
            }
            match matrix {
                Some(matrix) => {
                    // The text inside takes the filter from here, not again from its line.
                    let _applied = crate::glyph_paint::applied(&node.id);
                    crate::color_filter::with(matrix, || self.paint_steps(steps, window, cx))
                }
                None => self.paint_steps(steps, window, cx),
            }
        };
        match areas {
            Some(areas) => clip_path::with_all(window, &areas, &mut filtered),
            None => filtered(window),
        }
    }

    /// The raised inline box of `container` that a text node is in.
    pub(super) fn raised_box(&self, container: &BoxNode, text: Option<&str>) -> Option<String> {
        let raised = self.raised.borrow();
        if raised.is_empty() {
            return None;
        }
        let mut next = text;
        while let Some(id) = next.filter(|id| *id != container.id) {
            if raised.contains(id) {
                return Some(id.to_owned());
            }
            next = self.context.parents.get(id).map(String::as_str);
        }
        None
    }

    fn paint_content(&self, of: &Painted<'a>, window: &mut Window, cx: &mut App) {
        let Painted { node, opacity } = *of;
        self.paint_embedded_document(node, window, cx);
        // An inline box is drawn with the block container that holds its text.
        if node.inline_fragments.is_empty() {
            self.paint_inline_boxes(node, opacity, window, cx);
        }
        self.paint_lines(node, None, opacity, window, cx);
        self.paint_formula_lines(node, opacity, window);
        // Current layouts emit the measured ellipsis in textLines too.
        // Anchor-only trees still need a glyph, at the supplied baseline.
        for anchor in &node.inline_ellipses {
            if node.text_lines.iter().any(|f| {
                f.text == "…"
                    && f.line == anchor.line
                    && f.x == anchor.x
                    && f.baseline == anchor.baseline
            }) {
                continue;
            }
            let fragment = TextLineFragment {
                line: anchor.line,
                text: "…".into(),
                node_id: None,
                list_marker: false,
                right_to_left: false,
                marker_symbol: None,
                turn: None,
                squeeze: None,
                glyphs: Vec::new(),
                x: anchor.x,
                y: anchor.y,
                width: anchor.available,
                height: anchor.height,
                baseline: anchor.baseline,
                style: anchor.style.clone(),
            };
            self.paint_fragment(
                node,
                &fragment,
                super::text_paint::TextPass::default(),
                opacity,
                window,
                cx,
            );
        }
        self.paint_broken_image(node, opacity, window);
        let values = self.values(node);
        if let Some(entry) = self.context.nodes.get(&node.id)
            && media_controls::has_panel(entry)
        {
            if !hidden(&values) {
                self.paint_media_controls((node, opacity), entry, &values, window, cx);
            }
            return;
        }
        let control = matches!(self.tag(node), "input" | "textarea" | "select")
            || self.native(node, &values).is_some();
        if node.text_lines.iter().all(control_text::is_stand_in)
            && control
            && !hidden(&values)
            && let Some(entry) = self.context.nodes.get(&node.id)
        {
            self.paint_control_content((node, opacity), entry, &values, window, cx);
        }
    }
}

/// Element painting the shared-layout box tree. The canvas fills the viewport; every box
/// and text fragment is painted at its exact computed viewport coordinates, in the order
/// [`crate::paint_order`] gives.
pub fn render_shared_tree(
    tree: &BoxTree,
    context: &SharedPaintContext,
    env: &RenderEnv,
    coverage: GlyphCoverage,
    background: u32,
) -> gpui::AnyElement {
    let root = context.scrolled_root(&tree.root);
    let styles = context.clone();
    let env = env.clone();
    let canvas = gpui::canvas(
        move |_, _, _| (),
        move |bounds, _, window, cx| {
            crate::raster::release(window);
            window.paint_quad(fill(bounds, hsla(background)));
            let painter =
                SharedPainter::new(&styles, &env, &coverage, 1.0).with_canvas(&root.id, background);
            painter.paint_tree(&root, &painter.order_tree(&root), window, cx);
            crate::raster::forward(cx);
        },
    );
    canvas.size_full().into_any_element()
}

fn step_name(step: &Step<'_>) -> String {
    let (kind, of) = match step {
        Step::Decoration(of, _) => ("decoration", of),
        Step::TableLines(of, _) => ("lines", of),
        Step::Content(of, _, _) => ("content", of),
        Step::Raised(of, _, _) => ("raised", of),
        Step::Outline(of, _) => ("outline", of),
        Step::Foreground(of, _) => ("foreground", of),
        Step::Group(of, _, _) => ("group", of),
    };
    format!("{kind} {} {:?}", of.node.id, of.node.tag)
}
