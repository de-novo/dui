//! What changed on the selected screen since the run it is compared with.
use super::topic;
use crate::{
    i18n,
    store::{DiffCellEntry, ScreenItem, decode_png_to_render_image},
    view::{
        DuiDesktopView,
        diff::{element_change, screen_change},
        widgets::{column, row, short, small},
    },
};
use gpui_kit::{
    Div, Hsla, ImageSource, RenderImage, Stateful, base::StyledExt, div, img, prelude::*, px,
};
use std::{path::PathBuf, sync::Arc};

/// The most changed elements the box names.
const MOST_ELEMENTS: usize = 6;

impl DuiDesktopView {
    /// The change of the selected width, or of another width when that one did not change.
    fn selected_change(&self, screen: &ScreenItem) -> Option<&DiffCellEntry> {
        if !self.canvas_diff_enabled {
            return None;
        }
        let changes = || self.diff_entries.iter().filter(|e| e.path == screen.path);
        changes()
            .find(|e| e.width_px == self.selected_width)
            .or_else(|| changes().next())
    }

    pub(super) fn change_box(&self, screen: &ScreenItem) -> Option<Stateful<Div>> {
        let change = self.selected_change(screen)?;
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let (_, name) = screen_change(&change.kind, &p, tr);
        let pixels = change
            .diff_percent
            .filter(|percent| *percent > 0.0)
            .map(|percent| small(format!("{percent:.1}% px"), p.foreground).font_semibold());
        let picture = |blob: &Option<PathBuf>| decode_png_to_render_image(blob.as_deref()?);
        let before = picture(&change.before_blob);
        let after = picture(&change.after_blob);
        let overlay = change.overlay.clone();
        let thumbs = row()
            .gap_2()
            .children(before.map(|image| self.change_thumb(tr.before, image, p.glass_line)))
            .children(after.map(|image| self.change_thumb(tr.after, image, p.glass_line)))
            .children(overlay.map(|image| self.change_thumb(tr.overlay_short, image, p.primary)));
        Some(
            topic("inspector-inline-diff", &p)
                .border_color(p.primary)
                .gap_2()
                .child(
                    row()
                        .justify_between()
                        .child(small(name, p.primary).font_bold())
                        .children(pixels),
                )
                .child(thumbs)
                .children(self.changed_elements(change)),
        )
    }

    fn change_thumb(
        &self,
        title: &'static str,
        image: Arc<RenderImage>,
        line: Hsla,
    ) -> Stateful<Div> {
        column()
            .id(title)
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(short(title, self.pal().muted_foreground))
            .child(
                div()
                    .h(px(64.0))
                    .rounded_sm()
                    .overflow_hidden()
                    .border_1()
                    .border_color(line)
                    .child(img(ImageSource::Render(image)).w_full().h_full()),
            )
    }

    fn changed_elements(&self, change: &DiffCellEntry) -> Option<Div> {
        let p = self.pal();
        let elements = &change.render_diff.as_ref()?.changes;
        let shown = elements.iter().take(MOST_ELEMENTS).enumerate();
        let lines = shown.map(|(idx, element)| {
            div()
                .id(("changed-element", idx))
                .px_2()
                .py_1()
                .rounded_sm()
                .border_l_2()
                .border_color(element_change(element.kind, &p))
                .bg(p.background)
                .child(small(element.summary.clone(), p.foreground))
        });
        (!elements.is_empty()).then(|| column().gap_1().children(lines))
    }
}
