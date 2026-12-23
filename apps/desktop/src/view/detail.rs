//! The selected screen at its own size, beside the inspector.
use super::{
    DuiDesktopView, INSPECTOR_WIDTH,
    paint::paint_dots,
    widgets::{Framed, act, empty_stage, row, small},
};
use crate::{
    i18n,
    model_card::CardModel,
    store::{RunItem, ScreenItem},
};
use gpui_kit::{
    Bounds, Context, Div, MouseButton, Pixels, Stateful, Window, canvas, div, prelude::*, px,
};

/// The height of a screen that has none of its own yet, per width.
const SCREEN_ASPECT: f32 = 0.625;
/// Room below the screen for its status badge, so the badge never covers content.
const BADGE_ROOM: f32 = 36.0;

impl DuiDesktopView {
    pub(super) fn render_detail_stage(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.pal();
        let Some(run) = self.active_run().cloned() else {
            let text = i18n::strings(self.lang).workspace_empty;
            return empty_stage("detail-empty", text, &p);
        };
        let Some(screen) = run.screens.get(self.selected_screen).cloned() else {
            return div().id("detail-no-screen").flex_1().h_full();
        };
        let dots = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                paint_dots(window, bounds, (10.0, 10.0), p.map_grid);
            },
        )
        .size_full();
        let picture = self.full_picture(&run, &screen);
        let stage = div()
            .id("detail-neighborhood-area")
            .relative()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .child(dots)
            .child(div().absolute().inset_0().child(picture))
            .child(self.map_options_button(cx));
        let inspector = (!self.narrow()).then(|| self.render_floating_inspector(&run, &screen, cx));
        div()
            .id("desktop-detail-layout")
            .relative()
            .flex_1()
            .h_full()
            .flex()
            .flex_row()
            .child(stage)
            .children(inspector)
    }

    /// The model card at its logical viewport with all of its content, or the reason there
    /// is none in the middle of the stage.
    fn full_picture(&mut self, run: &RunItem, screen: &ScreenItem) -> Stateful<Div> {
        let p = self.pal();
        let width = self.card_viewport_width(screen);
        let height = ((width as f32) * SCREEN_ASPECT).round().max(1.0) as u32;
        let painted = match self.model_card(run, screen, width, height) {
            CardModel::Painted(painted) if !self.show_capture_evidence => painted,
            CardModel::Painted(_) | CardModel::Unrenderable(_) => {
                let visual = self.card_visual(run, screen, 640.0, 400.0, SCREEN_ASPECT, false);
                return div()
                    .id("full-1x-empty")
                    .size_full()
                    .centered()
                    .child(visual);
            }
        };
        let card = &painted.card;
        let shown_width = card.env.width.min(1280.0).min(self.stage_width());
        let scale = shown_width / card.env.width.max(1.0);
        let badge = if painted.unverified.is_empty() {
            0.0
        } else {
            BADGE_ROOM
        };
        let shown_height = (card.content_height() * scale).min(2400.0) + badge;
        let aspect = height as f32 / width as f32;
        let visual = self.card_visual(run, screen, shown_width, shown_height, aspect, false);
        div()
            .id("full-1x-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .justify_center()
            .items_start()
            .child(
                div()
                    .p_2()
                    .rounded_xl()
                    .framed(p.capture_rim, p.capture_surface)
                    .shadow_lg()
                    .child(visual),
            )
    }

    /// The width the stage leaves a screen, so that it is not clipped: a narrow window gives
    /// it the inspector's room too.
    fn stage_width(&self) -> f32 {
        let (inspector, margins) = if self.narrow() {
            (0.0, 48.0)
        } else {
            (INSPECTOR_WIDTH, 128.0)
        };
        (self.viewport_w - self.rail_width() - inspector - margins).max(240.0)
    }

    fn map_options_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.pal();
        row()
            .id("detail-map-options-btn")
            .absolute()
            .right(px(16.0))
            .bottom(px(14.0))
            .px_3()
            .py_2()
            .rounded_lg()
            .framed(p.glass_line, p.glass)
            .shadow_md()
            .cursor_pointer()
            .gap_2()
            .on_mouse_down(MouseButton::Left, act(cx, Self::toggle_options))
            .child(small("⊶", p.muted_foreground))
            .child(small(i18n::strings(self.lang).map_options, p.foreground))
    }
}
