//! The selected screen at its own size, beside the inspector.
use super::{
    DuiDesktopView, INSPECTOR_WIDTH,
    paint::paint_dots,
    widgets::{Framed, act, button_named, empty_stage, row, short, sign},
};
use crate::{
    i18n,
    model_card::CardModel,
    store::{RunItem, ScreenItem},
    tokens::Palette,
};
use gpui_kit::{
    AnyElement, Bounds, Context, Div, Pixels, Stateful, Window, canvas, div, prelude::*, px,
};

/// Room below the screen for its status badge, so the badge never covers content.
const BADGE_ROOM: f32 = 36.0;

/// The rim around a screen on the stage.
fn framed_screen(visual: AnyElement, p: &Palette) -> Div {
    div()
        .p_2()
        .rounded_xl()
        .framed(p.capture_rim, p.capture_surface)
        .shadow_lg()
        .child(visual)
}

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
        let picture = self.full_picture(&run, &screen, cx);
        let link_bar = self.link_bar(cx).map(|bar| {
            div()
                .absolute()
                .left(px(16.0))
                .right(px(16.0))
                .bottom(px(58.0))
                .flex()
                .justify_center()
                .child(bar)
        });
        let stage = div()
            .id("detail-neighborhood-area")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(dots)
            .child(div().absolute().inset_0().child(picture))
            .children(link_bar)
            .child(self.stage_buttons(cx));
        let inspector = (!self.narrow()).then(|| self.render_floating_inspector(&run, &screen, cx));
        div()
            .id("desktop-detail-layout")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_row()
            .child(stage)
            .children(inspector)
    }

    /// The model card at its logical viewport with all of its content, or the reason there
    /// is none in the middle of the stage.
    fn full_picture(
        &mut self,
        run: &RunItem,
        screen: &ScreenItem,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.pal();
        let width = self.card_viewport_width(screen);
        let height = crate::layout::viewport_height(width);
        let aspect = height as f32 / width as f32;
        let painted = match self.model_card(run, screen, width, height) {
            CardModel::Painted(painted) if !self.show_capture_evidence => painted,
            CardModel::Painted(_) | CardModel::Unrenderable(_) | CardModel::Waiting(_) => {
                let width = self.stage_width().min(640.0).min(400.0 / aspect);
                let visual = self.card_visual(run, screen, width, width * aspect, aspect, false);
                return div()
                    .id("full-1x-empty")
                    .size_full()
                    .centered()
                    .child(framed_screen(visual, &p));
            }
        };
        let card = &painted.card;
        let shown_width = card.env.width.min(1280.0).min(self.stage_width());
        let scale = shown_width / card.env.width.max(1.0);
        let badge = if painted.badge(i18n::strings(self.lang)).is_none() {
            0.0
        } else {
            BADGE_ROOM
        };
        let shown_height = (card.content_height() * scale).min(2400.0) + badge;
        // The picture has to know which link is chosen.
        let links = self.link_layer(run, screen, aspect, cx);
        let visual = self.card_visual(run, screen, shown_width, shown_height, aspect, false);
        let visual = div().relative().child(visual).children(links);
        div()
            .id("full-1x-scroll")
            .track_scroll(&self.travel.scroll)
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .justify_center()
            .items_start()
            .child(framed_screen(visual.into_any_element(), &p))
    }

    /// The width the stage leaves a screen, so that it is not clipped: a narrow window gives
    /// it the inspector's room too.
    fn stage_width(&self) -> f32 {
        let (inspector, margins) = if self.narrow() {
            (0.0, 66.0)
        } else {
            (INSPECTOR_WIDTH, 128.0)
        };
        (self.viewport_w - self.rail_room() - inspector - margins).max(240.0)
    }

    /// The buttons at the foot of the stage: the map options, and the way back that a narrow
    /// window shows no inspector for.
    fn stage_buttons(&self, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let look = |id| {
            row()
                .id(id)
                .min_w_0()
                .px_3()
                .py_2()
                .rounded_lg()
                .framed(p.glass_line, p.glass)
                .shadow_md()
                .gap_2()
        };
        let back = self.narrow().then(|| {
            let look = look("detail-back-btn")
                .child(sign("←", p.muted_foreground))
                .child(short(tr.back_to_overview, p.foreground));
            let press = act(cx, |this: &mut Self| this.full_1x_detail = false);
            button_named(look, tr.back_to_overview, press)
        });
        let options = look("detail-map-options-btn")
            .child(sign("⊶", p.muted_foreground))
            .child(short(tr.map_options, p.foreground));
        row()
            .absolute()
            .left(px(16.0))
            .right(px(16.0))
            .bottom(px(14.0))
            .gap_2()
            .justify_end()
            .children(back)
            .child(button_named(
                options,
                tr.map_options,
                act(cx, Self::toggle_options),
            ))
    }
}
