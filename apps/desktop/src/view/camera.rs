//! The map's camera and the room the panels leave it.
use super::{DuiDesktopView, NARROW_WINDOW_PX};
use crate::{
    layout::{MapLayout, compute_layout},
    options::ViewMode,
};

impl DuiDesktopView {
    pub(super) fn current_layout(&self) -> MapLayout {
        let Some(run) = self.active_run() else {
            return compute_layout(&[], self.selected_width);
        };
        compute_layout(&run.screens, self.selected_width)
    }

    pub(super) fn rail_width(&self) -> f32 {
        if self.rail_collapsed { 52.0 } else { 204.0 }
    }

    /// A phone-width window: the rail starts collapsed and the 1:1 preview takes the
    /// whole centre column instead of sharing it with the inspector.
    pub(super) fn narrow(&self) -> bool {
        self.viewport_w > 0.0 && self.viewport_w < NARROW_WINDOW_PX
    }

    /// Width the inspector takes beside the 1:1 preview.
    pub(super) fn full_1x_inspector_width(&self) -> f32 {
        if self.narrow() { 0.0 } else { 332.0 }
    }

    pub(super) fn inspector_width(&self) -> f32 {
        if self.view_mode == ViewMode::Detail && !self.full_1x_detail {
            332.0
        } else {
            0.0
        }
    }

    pub(super) fn fit_map(&mut self) {
        let layout = self.current_layout();
        let left_inset = self.rail_width() + 56.0;
        let right_inset = self.inspector_width() + 28.0;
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
        let left_inset = self.rail_width();
        let right_inset = self.inspector_width();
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
        let ratio = next / self.zoom;
        self.pan_x = anchor_x - (anchor_x - self.pan_x) * ratio;
        self.pan_y = anchor_y - (anchor_y - self.pan_y) * ratio;
        self.zoom = next;
    }

    pub(super) fn adjust_zoom(&mut self, factor: f32) {
        let left_inset = self.rail_width();
        let right_inset = self.inspector_width();
        let anchor_x = left_inset + ((self.viewport_w - left_inset - right_inset).max(240.0) * 0.5);
        let anchor_y = self.viewport_h * 0.5;
        self.adjust_zoom_at(factor, anchor_x, anchor_y);
    }
}
