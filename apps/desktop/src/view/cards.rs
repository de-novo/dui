//! The picture of one screen, from its archived model or its captured evidence.
use super::DuiDesktopView;
use crate::{
    i18n,
    model_card::{self, CardModel},
    store::{CellItem, RunItem, ScreenItem},
};
use gpui_kit::{
    AnyElement, Hsla, ImageSource, SharedString, base::StyledExt, component::label::Label, div,
    img, prelude::*, px,
};

/// A small status pill pinned to a card frame's bottom-left corner, clear of the
/// screen's top content and of the diff badge (top-right).
fn card_badge(label: impl Into<SharedString>, bg: Hsla, fg: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .bottom(px(6.0))
        .left(px(6.0))
        .whitespace_nowrap()
        .px_2()
        .py_0p5()
        .rounded_full()
        .bg(bg)
        .shadow_sm()
        .child(
            Label::new(label.into())
                .text_xs()
                .font_semibold()
                .text_color(fg),
        )
}

impl DuiDesktopView {
    pub(super) fn cell_for_width<'a>(&self, screen: &'a ScreenItem) -> Option<&'a CellItem> {
        screen
            .cells
            .iter()
            .find(|c| c.width_px == self.selected_width && c.blob_path.is_some())
            .or_else(|| {
                screen
                    .cells
                    .iter()
                    .find(|c| c.width_px == self.selected_width)
            })
            .or_else(|| screen.cells.iter().find(|c| c.blob_path.is_some()))
            .or_else(|| screen.cells.first())
    }

    /// Logical viewport width a screen's card is laid out at: the shown cell's width,
    /// else the selected width.
    pub(super) fn card_viewport_width(&self, screen: &ScreenItem) -> u32 {
        self.cell_for_width(screen)
            .map(|c| c.width_px)
            .filter(|w| *w > 0)
            .unwrap_or(self.selected_width)
            .max(1)
    }

    /// The model-painted card for a screen at a viewport, laid out once and cached.
    pub(super) fn model_card(
        &mut self,
        run: &RunItem,
        screen: &ScreenItem,
        width: u32,
        height: u32,
    ) -> CardModel {
        let key = (run.id.clone(), screen.id.clone(), width, height);
        if let Some(card) = self.model_cards.get(&key) {
            return card.clone();
        }
        let run_model = self
            .run_models
            .entry(run.id.clone())
            .or_insert_with(|| model_card::load_run_model(run.run_dir.as_deref()))
            .clone();
        let card = model_card::card_for_screen(
            &run_model,
            &screen.id,
            &screen.path,
            (width, height),
            self.card_text.clone(),
        );
        self.model_cards.insert(key, card.clone());
        card
    }

    /// The default card picture: drawn from the archived model by the GPUI renderer's card.
    /// A captured PNG appears only while capture evidence is switched on. A screen
    /// without a paintable model shows its `unrenderable` reason, never a PNG.
    pub(super) fn card_visual(
        &mut self,
        run: &RunItem,
        screen: &ScreenItem,
        w: f32,
        h: f32,
        aspect: f32,
        compact: bool,
    ) -> AnyElement {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let frame = div()
            .relative()
            .w(px(w))
            .h(px(h))
            .rounded_sm()
            .overflow_hidden()
            .bg(p.background);
        if self.show_capture_evidence
            && let Some(ri) = self
                .cell_for_width(screen)
                .and_then(|c| c.blob_path.clone())
                .and_then(|path| self.images.get_or_decode(&path))
        {
            return frame
                .child(img(ImageSource::Render(ri)).w(px(w)).h(px(h)))
                .child(card_badge(
                    tr.capture_evidence,
                    p.primary,
                    p.primary_foreground,
                ))
                .into_any_element();
        }
        let width = self.card_viewport_width(screen);
        let height = ((width as f32) * aspect).round().max(1.0) as u32;
        match self.model_card(run, screen, width, height) {
            CardModel::Painted(painted) => {
                let gaps = painted.unverified.len();
                frame
                    .child(painted.card.clone().element())
                    .when(gaps > 0, |el| {
                        el.child(card_badge(
                            format!("{} · {gaps}", tr.unverified),
                            p.glass,
                            p.foreground,
                        ))
                    })
                    .into_any_element()
            }
            CardModel::Unrenderable(reason) => {
                let source = screen
                    .native_source
                    .as_ref()
                    .map(|_| screen.missing_preview(compact));
                frame
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .p_2()
                    .pb(px(30.0))
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .line_clamp(3)
                            .text_xs()
                            .text_center()
                            .text_color(p.muted_foreground)
                            .child(SharedString::from(reason)),
                    )
                    .child(card_badge(tr.unrenderable, p.foreground, p.background))
                    .when_some(source, |el, source| {
                        el.child(
                            div()
                                .max_w_full()
                                .overflow_hidden()
                                .line_clamp(1)
                                .child(Label::new(source).text_xs().text_color(p.muted_foreground)),
                        )
                    })
                    .into_any_element()
            }
        }
    }
}
