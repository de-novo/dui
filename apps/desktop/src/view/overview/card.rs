//! One card of the map: the screen's picture, its name and what is open on it.
use super::{CardBox, MapFrame};
use crate::{
    i18n,
    store::{DiffCellEntry, ScreenItem},
    view::{
        DuiDesktopView, route_short_name,
        widgets::{Seen, column, row, short, small},
    },
};
use gpui_kit::{
    AnyElement, Context, Div, Hsla, MouseButton, TestSupportExt, base::StyledExt, div, prelude::*,
    px,
};

/// A narrower card names its screen alone.
const COUNTS_WIDTH: f32 = 72.0;
/// The least width at which the unverified states stand beside the name.
const STATUS_WIDTH: f32 = 150.0;

impl DuiDesktopView {
    pub(super) fn map_card(
        &mut self,
        frame: &MapFrame,
        idx: usize,
        place: &CardBox,
        cx: &mut Context<Self>,
    ) -> Option<Seen<Div>> {
        let screen = &frame.run.screens[idx];
        let change = frame.changes.get(&screen.path);
        let unchanged = !frame.changes.is_empty() && change.is_none();
        if unchanged && self.canvas_diff_changed_only {
            return None;
        }
        let unrelated = frame.related.as_ref().is_some_and(|r| !r.contains(&idx));
        let picture = self.map_picture(frame, screen, place, change, cx);
        let (heavy, line) = self.card_line(frame, idx, change);
        let line_width = if heavy { 2.0 } else { 1.0 };
        let card = column()
            .id(format!("map-card-{idx}"))
            .absolute()
            .left(px(place.left))
            .top(px(place.top))
            .w(px(frame.card.width))
            .h(px(place.height))
            .p(px((frame.card.padding - line_width).max(0.0)))
            .justify_between()
            .rounded_lg()
            .border(px(line_width))
            .border_color(line)
            .when(unrelated || unchanged, |el| el.opacity(0.22))
            .bg(self.pal().capture_surface)
            .shadow_md()
            .cursor_pointer()
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.hovered_screen = Some(idx);
                } else if this.hovered_screen == Some(idx) {
                    this.hovered_screen = None;
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.open_map_screen(idx, cx);
                }),
            )
            .child(picture)
            .when(frame.card.caption_height > 0.0, |el| {
                el.child(self.card_caption(frame, screen))
            });
        Some(card.test_support())
    }

    /// Whether the card's outline is heavy, and its color: selected, changed, linked or plain.
    fn card_line(
        &self,
        frame: &MapFrame,
        idx: usize,
        change: Option<&DiffCellEntry>,
    ) -> (bool, Hsla) {
        let p = self.pal();
        let related = frame.related.as_ref();
        if related.is_some() && idx == self.selected_screen {
            (true, p.primary)
        } else if let Some(change) = change {
            (true, self.change_mark(change).0)
        } else if related.is_some_and(|r| r.contains(&idx)) {
            (false, p.foreground)
        } else {
            (false, p.capture_rim)
        }
    }

    /// The change picture while two runs are compared, else the screen's own card.
    fn map_picture(
        &mut self,
        frame: &MapFrame,
        screen: &ScreenItem,
        place: &CardBox,
        change: Option<&DiffCellEntry>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = (frame.card.width - frame.card.padding * 2.0).max(1.0);
        let height = place.frame_height;
        let image = change.and_then(|change| self.change_image(change, screen));
        let badge = change.and_then(|change| self.change_badge(change, width));
        if let (Some(change), Some(image)) = (change, image) {
            return self
                .change_picture(change, image, width, height)
                .children(badge)
                .into_any_element();
        }
        let aspect = place.layout_height / frame.card_width.max(1.0);
        // The picture has to know which link is chosen.
        let links = self.link_layer(&frame.run, screen, aspect, cx);
        let visual = self.card_visual(&frame.run, screen, width, height, aspect, true);
        div()
            .relative()
            .w(px(width))
            .h(px(height))
            .child(visual)
            .children(links)
            .children(badge)
            .into_any_element()
    }

    fn card_caption(&self, frame: &MapFrame, screen: &ScreenItem) -> Div {
        let p = self.pal();
        let open = |key: &String| frame.open_comments.get(key).copied().unwrap_or(0);
        let comments = open(&screen.id) + open(&screen.path);
        let cells = screen.cells.iter();
        let unverified = cells.filter(|c| c.status_kind == "unverified").count();
        let label = i18n::strings(self.lang).unverified;
        row()
            .h(px(frame.card.caption_height))
            .pt_1()
            .justify_between()
            .gap_1()
            .overflow_hidden()
            .child(short(route_short_name(&screen.path), p.foreground).font_semibold())
            .child(
                row()
                    .flex_shrink_0()
                    .gap_1()
                    .when(comments > 0 && frame.card.width >= COUNTS_WIDTH, |el| {
                        el.child(small(format!("● {comments}"), p.primary).font_semibold())
                    })
                    .when(unverified > 0 && frame.card.width >= STATUS_WIDTH, |el| {
                        let text = format!("{label} {unverified}");
                        el.child(small(text, p.muted_foreground))
                    }),
            )
    }
}
