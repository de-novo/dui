//! The marks of a run comparison on the map's cards.
use crate::{
    i18n,
    store::{DiffCellEntry, ScreenItem},
    view::{
        CanvasDiffVisualMode, DuiDesktopView,
        cards::{badge, badge_inset},
        diff::{element_change, screen_change},
        widgets::Seen,
    },
};
use dui_core::diff::RenderElementChange;
use gpui_kit::{Div, Hsla, ImageSource, RenderImage, TestSupportExt, div, img, prelude::*, px};
use std::{collections::BTreeMap, sync::Arc};

/// The most changed elements outlined on one card.
const MOST_BOXES: usize = 24;

impl DuiDesktopView {
    /// The change to show for each changed screen: of the selected width if it has one, and
    /// with a pixel overlay before one without. Empty unless runs are compared.
    pub(super) fn screen_changes(&mut self) -> BTreeMap<String, DiffCellEntry> {
        let mut changes: BTreeMap<String, DiffCellEntry> = BTreeMap::new();
        if !self.canvas_diff_enabled {
            return changes;
        }
        self.ensure_diff_loaded();
        let rank = |e: &DiffCellEntry| (e.width_px == self.selected_width, e.overlay.is_some());
        for entry in &self.diff_entries {
            if changes
                .get(&entry.path)
                .is_none_or(|shown| rank(entry) > rank(shown))
            {
                changes.insert(entry.path.clone(), entry.clone());
            }
        }
        changes
    }

    /// The captured picture the compare mode asks for, or the screen's own when it is missing.
    pub(super) fn change_image(
        &mut self,
        change: &DiffCellEntry,
        screen: &ScreenItem,
    ) -> Option<Arc<RenderImage>> {
        let blob = match self.canvas_diff_mode {
            CanvasDiffVisualMode::Overlay if change.overlay.is_some() => {
                return change.overlay.clone();
            }
            CanvasDiffVisualMode::Before => &change.before_blob,
            CanvasDiffVisualMode::Overlay
            | CanvasDiffVisualMode::After
            | CanvasDiffVisualMode::Render => &change.after_blob,
        };
        if let Some(image) = blob
            .as_deref()
            .and_then(|path| self.images.get_or_decode(path))
        {
            return Some(image);
        }
        let own = self.cell_for_width(screen)?.blob_path.clone()?;
        self.images.get_or_decode(&own)
    }

    /// The color and the words of a changed card's badge.
    pub(super) fn change_mark(&self, change: &DiffCellEntry) -> (Hsla, String) {
        let (color, name) = screen_change(&change.kind, &self.pal(), i18n::strings(self.lang));
        if matches!(change.kind.as_str(), "added" | "removed") {
            return (color, name.to_owned());
        }
        let elements = change.render_diff.as_ref().map_or(0, |d| d.changes.len());
        let text = if elements > 0 {
            format!("{name} · {}", self.lang.changed_elements(elements))
        } else {
            match change.diff_percent {
                Some(percent) if percent > 0.0 => format!("{name} · {percent:.1}%"),
                _ => name.to_owned(),
            }
        };
        (color, text)
    }

    /// The change's name on a picture of a width.
    pub(super) fn change_badge(&self, change: &DiffCellEntry, width: f32) -> Option<Seen<Div>> {
        let (color, text) = self.change_mark(change);
        let inset = badge_inset(width);
        let words = self.pal().primary_foreground;
        let badge = badge("card-change", text, color, words, width)?;
        Some(badge.top(px(inset)).right(px(inset)))
    }

    /// A captured picture with an outline around each changed element.
    pub(super) fn change_picture(
        &self,
        change: &DiffCellEntry,
        image: Arc<RenderImage>,
        width: f32,
        height: f32,
    ) -> Seen<Div> {
        let elements = match &change.render_diff {
            Some(diff) if self.canvas_diff_mode == CanvasDiffVisualMode::Render => {
                diff.changes.as_slice()
            }
            _ => &[],
        };
        let outlines = elements
            .iter()
            .take(MOST_BOXES)
            .filter_map(|element| self.element_outline(change, element, width, height));
        div()
            .id("card-picture")
            .test_support()
            .relative()
            .w(px(width))
            .h(px(height))
            .rounded_sm()
            .overflow_hidden()
            .bg(self.pal().background)
            .child(img(ImageSource::Render(image)).w(px(width)).h(px(height)))
            .children(outlines)
    }

    fn element_outline(
        &self,
        change: &DiffCellEntry,
        element: &RenderElementChange,
        width: f32,
        height: f32,
    ) -> Option<Div> {
        let rect = element.after_rect.or(element.before_rect)?;
        if rect.width <= 0 || rect.height <= 0 {
            return None;
        }
        // From the capture's pixels to the card's.
        let across = |v: i32| v as f32 / change.capture_width.max(1) as f32 * width;
        let down = |v: i32| v as f32 / change.capture_height.max(1) as f32 * height;
        let left = across(rect.x.max(0)).clamp(0.0, width);
        let top = down(rect.y.max(0)).clamp(0.0, height);
        let color = element_change(element.kind, &self.pal());
        Some(
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(across(rect.width).clamp(2.0, (width - left).max(2.0))))
                .h(px(down(rect.height).clamp(2.0, (height - top).max(2.0))))
                .rounded_xs()
                .border_2()
                .border_color(Hsla { a: 0.95, ..color })
                .bg(Hsla { a: 0.18, ..color }),
        )
    }
}
