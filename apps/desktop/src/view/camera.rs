//! The map's camera and the room the panels leave it.
use super::{DuiDesktopView, INSPECTOR_WIDTH, NARROW_WINDOW_PX};
use crate::{
    layout::{MapLayout, compute_layout},
    options::ViewMode,
};
use gpui_kit::{Pixels, Point, ScrollDelta, ScrollEvent, Window, component::TITLE_BAR_HEIGHT};

const RAIL_FOLDED: f32 = 52.0;

impl DuiDesktopView {
    pub(super) fn current_layout(&self) -> MapLayout {
        let Some(run) = self.active_run() else {
            return compute_layout(&[], self.selected_width);
        };
        compute_layout(&run.screens, self.selected_width)
    }

    pub(super) fn rail_width(&self) -> f32 {
        if self.rail_collapsed {
            RAIL_FOLDED
        } else {
            204.0
        }
    }

    /// What the rail takes from the stage. An open rail in a narrow window lies over it.
    pub(super) fn rail_room(&self) -> f32 {
        if self.narrow() {
            RAIL_FOLDED
        } else {
            self.rail_width()
        }
    }

    /// A phone-width window: the rail starts collapsed and the 1:1 preview takes the
    /// whole centre column instead of sharing it with the inspector.
    pub(super) fn narrow(&self) -> bool {
        self.viewport_w > 0.0 && self.viewport_w < NARROW_WINDOW_PX
    }

    pub(super) fn inspector_width(&self) -> f32 {
        let uncovered = self.narrow() && self.travel.uncovers_map;
        if self.view_mode == ViewMode::Detail && !self.full_1x_detail && !uncovered {
            INSPECTOR_WIDTH
        } else {
            0.0
        }
    }

    /// What the inspector takes from the map. In a narrow window it covers the whole map,
    /// which keeps its place for when the inspector closes.
    fn inspector_room(&self) -> f32 {
        if self.narrow() {
            0.0
        } else {
            self.inspector_width()
        }
    }

    /// Take over a new window size.
    pub(super) fn fit_window(&mut self, window: &Window) {
        let size = window.viewport_size();
        let width = f32::from(size.width);
        let height = f32::from(size.height - TITLE_BAR_HEIGHT);
        if (width, height) == (self.viewport_w, self.viewport_h) {
            return;
        }
        let was_narrow = self.narrow();
        self.viewport_w = width;
        self.viewport_h = height;
        if self.narrow() && !was_narrow {
            self.rail_collapsed = true;
        }
        if self.auto_fit {
            self.fit_map();
        }
    }

    pub(super) fn fit_map(&mut self) {
        let layout = self.current_layout();
        let left_inset = self.rail_room() + 56.0;
        let right_inset = self.inspector_room() + 28.0;
        let top_inset = 24.0;
        let bottom_inset = 28.0;
        self.auto_fit = true;
        if layout.nodes.is_empty() {
            self.zoom = 0.2;
            self.pan_x = left_inset;
            self.pan_y = top_inset;
            return;
        }
        let avail_w = (self.viewport_w - left_inset - right_inset).max(1.0);
        let avail_h = (self.viewport_h - top_inset - bottom_inset).max(1.0);
        let (zoom, scaled_w, scaled_h) = layout.fit(avail_w, avail_h);
        self.zoom = zoom;
        self.pan_x = left_inset + (avail_w - scaled_w) * 0.5;
        self.pan_y = top_inset + (avail_h - scaled_h) * 0.5;
    }

    pub(super) fn zoom_one_to_one(&mut self) {
        let layout = self.current_layout();
        let left_inset = self.rail_room();
        let right_inset = self.inspector_room();
        let center_x = left_inset + ((self.viewport_w - left_inset - right_inset).max(240.0) * 0.5);
        self.auto_fit = false;
        self.zoom = 1.0;
        if let Some(node) = layout
            .nodes
            .iter()
            .find(|n| n.screen_idx == self.selected_screen)
            .or_else(|| layout.nodes.first())
        {
            let cx_world = node.x + layout.metrics.card_width * 0.5;
            let cy_world = node.y + node.card_height.min(900.0) * 0.5;
            self.pan_x = center_x - cx_world;
            self.pan_y = self.viewport_h * 0.5 - cy_world;
        }
    }

    pub(super) fn adjust_zoom_at(&mut self, factor: f32, anchor_x: f32, anchor_y: f32) {
        self.auto_fit = false;
        let next = (self.zoom * factor).clamp(self.zoom.min(0.02), 3.0);
        let layout = self.current_layout();
        let (was, now) = (layout.painted(self.zoom), layout.painted(next));
        self.pan_x = anchor_x - (anchor_x - self.pan_x) * (now.across / was.across);
        self.pan_y = anchor_y - (anchor_y - self.pan_y) * (now.down / was.down);
        self.zoom = next;
    }

    pub(super) fn adjust_zoom(&mut self, factor: f32) {
        let left_inset = self.rail_room();
        let right_inset = self.inspector_room();
        let anchor_x = left_inset + ((self.viewport_w - left_inset - right_inset).max(240.0) * 0.5);
        let anchor_y = self.viewport_h * 0.5;
        self.adjust_zoom_at(factor, anchor_x, anchor_y);
    }

    /// Scrolling moves the map; with the command or control key it zooms at the pointer.
    pub(super) fn scroll_map(&mut self, event: &ScrollEvent) {
        let (dx, dy) = match event.delta {
            ScrollDelta::Pixels(by) => (f32::from(by.x), f32::from(by.y)),
            ScrollDelta::Lines(by) => (by.x * 24.0, by.y * 24.0),
        };
        if event.modifiers.platform || event.modifiers.control {
            let factor = (1.0 + dy * 0.008).clamp(0.75, 1.35);
            let at = event.position;
            self.adjust_zoom_at(factor, f32::from(at.x), f32::from(at.y));
        } else {
            self.auto_fit = false;
            self.pan_x += dx;
            self.pan_y += dy;
        }
    }

    /// Moves the map just as far as `sides` of something on it are out of view.
    pub(super) fn bring_into_view(&mut self, [left, top, right, bottom]: [f32; 4]) {
        let by = |low: f32, high: f32, least: f32, most: f32| {
            if low < least || high - low > most - least {
                least - low
            } else {
                (most - high).min(0.0)
            }
        };
        let least = self.rail_room() + 56.0;
        let most = self.viewport_w - self.inspector_room() - 28.0;
        let (x, y) = (
            by(left, right, least, most),
            by(top, bottom, 24.0, self.viewport_h - 56.0),
        );
        if (x, y) != (0.0, 0.0) {
            self.auto_fit = false;
            self.pan_x += x;
            self.pan_y += y;
        }
    }

    pub(super) fn start_drag(&mut self, at: Point<Pixels>) {
        self.dragging = true;
        self.drag_moved = false;
        self.drag_last = at;
    }

    pub(super) fn drag_to(&mut self, at: Point<Pixels>) {
        let dx = f32::from(at.x) - f32::from(self.drag_last.x);
        let dy = f32::from(at.y) - f32::from(self.drag_last.y);
        if dx.abs() > 2.0 || dy.abs() > 2.0 {
            self.drag_moved = true;
        }
        if dx != 0.0 || dy != 0.0 {
            self.auto_fit = false;
        }
        self.pan_x += dx;
        self.pan_y += dy;
        self.drag_last = at;
    }

    /// Ends a drag, and says whether it was a click instead.
    pub(super) fn end_drag(&mut self) -> bool {
        let clicked = self.dragging && !self.drag_moved;
        self.dragging = false;
        self.drag_moved = false;
        clicked
    }
}
