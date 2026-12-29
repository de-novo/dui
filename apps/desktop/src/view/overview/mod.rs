//! The map of all screens: cards at their places, the links between them and the zoom
//! controls. With a screen selected, everything not linked to it is dimmed.
mod card;
mod changes;
mod links;

use super::{
    DuiDesktopView,
    paint::{DOT_GAP, paint_dots},
    widgets::{Framed, act, button_named, column, empty_stage, sign, square},
};
use crate::{
    i18n,
    layout::{LayoutNode, MapLayout, PaintedCardMetrics, compute_layout},
    options::ViewMode,
    store::{DiffCellEntry, RunItem},
    tokens::Palette,
};
use gpui_kit::{
    Bounds, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    ScrollEvent, Stateful, Window, canvas, component::button::Button, div, prelude::*, px,
};
use links::Links;
use std::collections::{BTreeMap, BTreeSet};

/// The place of a card in the window.
#[derive(Clone)]
struct CardBox {
    left: f32,
    top: f32,
    /// The height of the picture on the card.
    frame_height: f32,
    /// The same height in the layout, before the zoom.
    layout_height: f32,
    height: f32,
}

/// What all cards of one drawn map share.
struct MapFrame {
    run: RunItem,
    card: PaintedCardMetrics,
    /// The width of a card in the layout, before the zoom.
    card_width: f32,
    /// The selected screen and its neighbors, when one is selected.
    related: Option<BTreeSet<usize>>,
    open_comments: BTreeMap<String, usize>,
    changes: BTreeMap<String, DiffCellEntry>,
}

impl DuiDesktopView {
    /// `focus_active` marks the selected screen and dims the ones that have no link to it.
    pub(super) fn render_overview_stage(
        &mut self,
        focus_active: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.pal();
        let Some(run) = self.active_run().cloned() else {
            let text = i18n::strings(self.lang).workspace_empty;
            return empty_stage("desktop-stage-empty", text, &p);
        };
        let layout = compute_layout(&run.screens, self.selected_width);
        let card = layout.painted(self.zoom);
        let boxes = self.card_boxes(&layout, &card);
        let selection = focus_active.then_some(self.selected_screen);
        let focus = selection.or(self.hovered_screen);
        let links = Links {
            focus,
            edges: layout.graph.into_visible_edges(focus),
            cards: boxes.clone(),
            card_width: card.width,
            metrics: layout.metrics,
            zoom: self.zoom,
            pan: (self.pan_x, self.pan_y),
            colors: p,
        };
        let related = selection.map(|selected| {
            let neighbors = links.edges.iter().filter_map(|e| e.neighbor(selected));
            neighbors.chain([selected]).collect()
        });
        let changes = self.screen_changes();
        let frame = MapFrame {
            open_comments: self.workspace.open_comments_by_screen(&run.project_id),
            card_width: layout.metrics.card_width,
            run,
            card,
            related,
            changes,
        };
        let mut cards = div().absolute().inset_0();
        for (idx, place) in &boxes {
            if self.in_view(place, frame.card.width) {
                cards = cards.children(self.map_card(&frame, *idx, place, cx));
            }
        }
        self.map_viewport(focus_active, cx)
            .child(self.map_canvas(links, &p))
            .child(cards)
            .children(self.zoom_controls(cx))
    }

    fn card_boxes(
        &self,
        layout: &MapLayout,
        card: &PaintedCardMetrics,
    ) -> BTreeMap<usize, CardBox> {
        let place = |node: &LayoutNode| {
            let (frame_height, height) = card.heights(node);
            let place = CardBox {
                left: self.pan_x + node.x * card.across,
                top: self.pan_y + node.y * card.down,
                frame_height,
                layout_height: node.frame_height,
                height,
            };
            (node.screen_idx, place)
        };
        layout.nodes.iter().map(place).collect()
    }

    /// The left, top, right and bottom of a card on the map.
    pub(super) fn card_sides(&self, idx: usize) -> Option<[f32; 4]> {
        let layout = self.current_layout();
        let card = layout.painted(self.zoom);
        let place = self.card_boxes(&layout, &card).remove(&idx)?;
        let (left, top) = (place.left, place.top);
        Some([left, top, left + card.width, top + place.height])
    }

    /// Only cards in view are built, so a card off screen is never laid out.
    fn in_view(&self, card: &CardBox, width: f32) -> bool {
        card.left + width >= 0.0
            && card.top + card.height >= 0.0
            && card.left <= self.viewport_w
            && card.top <= self.viewport_h
    }

    fn map_canvas(&self, links: Links, p: &Palette) -> impl IntoElement + use<> {
        let first = |pan: f32| (pan % DOT_GAP + DOT_GAP) % DOT_GAP;
        let first = (first(self.pan_x), first(self.pan_y));
        let dots = p.map_grid;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                paint_dots(window, bounds, first, dots);
                links.paint(window, bounds);
            },
        )
        .size_full()
    }

    /// The area that pans, zooms and, on a click beside the cards, leaves the detail view.
    fn map_viewport(&self, focus_active: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("desktop-map-viewport")
            .relative()
            .size_full()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                this.scroll_map(event);
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, _| this.start_drag(event.position)),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.dragging {
                    this.drag_to(event.position);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseUpEvent, _, cx| {
                    if this.end_drag() && focus_active {
                        this.full_1x_detail = false;
                        this.view_mode = ViewMode::Overview;
                        cx.notify();
                    }
                }),
            )
    }

    /// Nothing while the inspector of a narrow window covers the map.
    fn zoom_controls(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if self.narrow() && self.inspector_width() > 0.0 {
            return None;
        }
        let p = self.pal();
        let find = i18n::strings(self.lang).find_screen;
        let tr = i18n::strings(self.lang);
        let button = |id, mark, name, press: fn(&mut Self)| {
            let look = square(id, 28.0)
                .framed(p.glass_line, p.glass)
                .child(sign(mark, p.foreground));
            button_named(look, name, act(cx, press))
        };
        let search = Button::new("find-screen")
            .icon(gpui_kit::component::IconName::Search)
            .accessibility_label(find)
            .tooltip(find)
            .track_focus(&self.search_trigger)
            .w(px(28.0))
            .h(px(28.0))
            .on_click(cx.listener(|this, _, window, cx| this.open_screen_search(window, cx)));
        // The link bar takes the bottom of a narrow window.
        let over_bar = self.narrow() && self.view_mode == ViewMode::Detail;
        let controls = column()
            .id("desktop-zoom-controls")
            .absolute()
            .left(px(self.rail_room() + 12.0))
            .bottom(px(if over_bar { 60.0 } else { 12.0 }))
            .gap_1()
            .child(button("zoom-in", "+", tr.zoom_in, |this| {
                this.adjust_zoom(1.25);
            }))
            .child(button("zoom-out", "−", tr.zoom_out, |this| {
                this.adjust_zoom(0.8);
            }))
            .child(button("zoom-fit", "⊡", tr.zoom_fit, Self::fit_map))
            .child(search)
            .child(button(
                "zoom-1x",
                "1:1",
                tr.zoom_full,
                Self::zoom_one_to_one,
            ));
        Some(controls)
    }
}
