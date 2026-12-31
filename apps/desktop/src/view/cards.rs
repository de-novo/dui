//! The picture of one screen, from its archived model or its captured evidence.
use super::{
    DuiDesktopView,
    widgets::{Seen, short},
};
use crate::{
    i18n,
    model_card::{CardModel, Waiting},
    options::ViewMode,
    store::{CellItem, RunItem, ScreenItem},
};
use dui_render_gpui::{card::WordsPlace, viewer::live::LiveNotice};
use gpui_kit::{
    AnyElement, Div, Hsla, ImageSource, Role, SharedString, TestSupportExt, base::StyledExt, div,
    img, prelude::*, px,
};

/// The room a badge keeps to the edges of its card.
const BADGE_INSET: f32 = 6.0;
/// A picture narrower than this has room for a dot, but not for a badge's words.
const WORDS_WIDTH: f32 = 76.0;
/// The height at the bottom of a card that its status badge takes.
const STATUS_ROOM: f32 = 38.0;
/// The most height that a line of a notice takes.
const NOTICE_LINE: f32 = 20.0;
/// The least width with room for the dot.
const DOT_WIDTH: f32 = 20.0;

/// The size of the letters that makes the short words of a notice fit a narrow card.
fn short_notice_size(width: f32, text: &str) -> f32 {
    // A Korean or Chinese character takes the room of about two Latin letters.
    let wide: f32 = text
        .chars()
        .map(|c| if c.is_ascii() { 0.5 } else { 1.0 })
        .sum();
    ((width - 8.0) / wide.max(4.5)).clamp(6.0, 12.0)
}

/// A round mark on a card of a width: its words, shortened to the card, or a dot of the same
/// color that carries them for a screen reader.
pub(super) fn badge(
    id: &'static str,
    label: impl Into<SharedString>,
    fill: Hsla,
    text: Hsla,
    width: f32,
) -> Option<Seen<Div>> {
    if width < DOT_WIDTH {
        return None;
    }
    let label = label.into();
    let pill = div().id(id).absolute().rounded_full().bg(fill).shadow_sm();
    if width < WORDS_WIDTH {
        let dot = pill.size(px(8.0)).border_1().border_color(text);
        return Some(dot.role(Role::Label).aria_value(label).test_support());
    }
    let words = pill
        .max_w(px(width - BADGE_INSET * 2.0))
        .px_2()
        .py_0p5()
        .child(short(label, text).font_semibold());
    Some(words.test_support())
}

/// A status badge in the card's bottom-left corner, clear of the screen's top content and of
/// the change badge at the top right.
fn status_badge(
    label: impl Into<SharedString>,
    fill: Hsla,
    text: Hsla,
    width: f32,
) -> Option<Seen<Div>> {
    let inset = badge_inset(width);
    let badge = badge("card-status", label, fill, text, width)?;
    Some(badge.bottom(px(inset)).left(px(inset)))
}

pub(super) fn badge_inset(width: f32) -> f32 {
    if width < WORDS_WIDTH {
        2.0
    } else {
        BADGE_INSET
    }
}

/// How many lines of a reason fit over the status badge of a card.
fn reason_lines(width: f32, height: f32) -> usize {
    const LINE: f32 = 16.0;
    if width < WORDS_WIDTH {
        return 0;
    }
    (((height - STATUS_ROOM) / LINE).max(0.0) as usize).min(3)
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

    /// The model-painted card for a screen at a viewport, drawn once and cached. Until then it
    /// says what it waits for, and this frame asks for it.
    pub(super) fn model_card(
        &mut self,
        run: &RunItem,
        screen: &ScreenItem,
        width: u32,
        height: u32,
    ) -> Result<CardModel, Waiting> {
        if let Some(card) = self.live_card(run, screen, (width, height)) {
            return Ok(card);
        }
        let key = (run.id.clone(), screen.id.clone(), width, height);
        if let Some(card) = self.model_cards.get(&key) {
            return Ok(card.clone());
        }
        self.preparing.want(key, run, screen);
        Err(if self.run_models.contains_key(&run.id) {
            Waiting::ForTurn
        } else {
            Waiting::ForModel
        })
    }

    /// What to say about the picture of a screen, from its card at any height.
    pub(super) fn notice(
        &self,
        run: &RunItem,
        screen: &ScreenItem,
        width: u32,
    ) -> Option<LiveNotice> {
        let from = (run.id.clone(), screen.id.clone(), width, 0);
        let saved = (self.model_cards.range(from..))
            .take_while(|((of, id, wide, _), _)| (of, id, *wide) == (&run.id, &screen.id, width))
            .map(|(_, card)| card);
        let words = self.live_notice(run, screen, width);
        let mut cards = self.live_cards(run, screen, width).chain(saved);
        let painted = cards.find_map(|card| match card {
            CardModel::Painted(painted) => Some(painted),
            CardModel::Unrenderable(_) => None,
        });
        match painted {
            Some(painted) => LiveNotice::over(words, &painted.card),
            None => LiveNotice::without_picture(words),
        }
    }

    /// Why the picture is not what the developer's running server has, over the top of a card
    /// that has room for words, or over the status badge at its bottom.
    fn notice_band(&self, notice: &LiveNotice, width: f32, place: WordsPlace) -> Option<Seen<Div>> {
        let p = self.pal();
        if width < WORDS_WIDTH {
            let text = self.lang.short_notice(notice)?;
            let band = div()
                .id("live-notice")
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .pl(px(3.0))
                .border_l_2()
                .border_color(p.removed)
                .bg(p.background)
                .text_color(p.foreground)
                .text_size(px(short_notice_size(width, text)))
                .whitespace_nowrap()
                .overflow_hidden()
                .child(text);
            return Some(band.test_support());
        }
        let title = self.lang.live_notice(notice);
        let reason = self.lang.live_reason(notice).into_iter();
        let reason = reason.take(place.lines - 1);
        let band = div()
            .id("live-notice")
            .absolute()
            .map(|band| {
                if place.low {
                    band.bottom(px(STATUS_ROOM))
                } else {
                    band.top_0()
                }
            })
            .left_0()
            .right_0()
            .px_2()
            .py_1()
            .border_l_2()
            .border_color(p.removed)
            .bg(p.background)
            .child(short(title, p.foreground).font_semibold())
            .children(reason.map(|line| short(line, p.foreground)));
        Some(band.test_support())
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
            .id("card-picture")
            .test_support()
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
                .children(status_badge(
                    tr.capture_evidence,
                    p.primary,
                    p.primary_foreground,
                    w,
                ))
                .into_any_element();
        }
        let width = self.card_viewport_width(screen);
        let height = ((width as f32) * aspect).round().max(1.0) as u32;
        // The links of a page are mostly at its top. The chosen one is always in sight.
        let selected = self.active_screen().is_some_and(|s| s.id == screen.id);
        let in_detail = selected && self.view_mode == ViewMode::Detail;
        let prefers_low = in_detail && !self.link_is_low();
        let has_link = in_detail && self.chosen_link().is_some();
        let words = self.live_notice(run, screen, width);
        let model = self.model_card(run, screen, width, height);
        let words = match &model {
            Ok(CardModel::Painted(painted)) => LiveNotice::over(words, &painted.card),
            Ok(CardModel::Unrenderable(_)) | Err(_) => LiveNotice::without_picture(words),
        };
        let notice = words.and_then(|notice| {
            let lines = 1 + notice.reason_on_card().len();
            let place = match &model {
                Ok(CardModel::Painted(painted)) if !has_link => {
                    let card = &painted.card;
                    let page = |length: f32| f64::from(length * card.env.width / w.max(1.0));
                    card.words_place(prefers_low, page(h), lines, |lines| {
                        let room = NOTICE_LINE * lines as f32 + 8.0;
                        (page(room), page(room + STATUS_ROOM))
                    })
                }
                Ok(CardModel::Painted(_) | CardModel::Unrenderable(_)) | Err(_) => WordsPlace {
                    lines,
                    low: prefers_low,
                },
            };
            self.notice_band(&notice, w, place)
        });
        match model {
            Ok(CardModel::Painted(painted)) => {
                let badge = painted.badge(tr);
                frame
                    .child(self.visible_picture(&painted))
                    .children(badge.and_then(|words| status_badge(words, p.glass, p.foreground, w)))
                    .children(notice)
                    .into_any_element()
            }
            Err(what) => {
                let words = match what {
                    Waiting::ForModel => tr.reads_map,
                    Waiting::ForTurn => tr.waits_for_turn,
                };
                // Not the white of a page, which would look like an empty screen.
                frame
                    .bg(p.border)
                    .children(status_badge(words, p.glass, p.foreground, w))
                    .into_any_element()
            }
            Ok(CardModel::Unrenderable(reason)) => {
                let lines = reason_lines(w, h);
                let native = screen.native_source.as_ref().filter(|_| lines > 1);
                let source = native.map(|_| screen.missing_preview(compact));
                frame
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .p_2()
                    .pb(px(30.0))
                    .when(lines > 0, |el| {
                        el.child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .line_clamp(lines - usize::from(source.is_some()))
                                .text_ellipsis()
                                .text_xs()
                                .text_center()
                                .text_color(p.muted_foreground)
                                .child(SharedString::from(self.lang.unpainted(&reason))),
                        )
                    })
                    .children(status_badge(tr.unrenderable, p.foreground, p.background, w))
                    .children(source.map(|source| short(source, p.muted_foreground).max_w_full()))
                    .children(notice)
                    .into_any_element()
            }
        }
    }
}
