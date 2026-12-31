//! The saved models of a run and the cards drawn from them. Both can take many seconds, so the
//! window is there first: models are read on another thread, and cards are drawn one after the
//! other in short steps between the frames.
use super::{
    DuiDesktopView,
    widgets::{Framed as _, row, small},
};
use crate::{
    i18n,
    model_card::{self, BegunCard, CardModel, ReadScreen, RunModel, Unpainted},
    store::{RunItem, ScreenItem},
};
use dui_render_gpui::viewer::rest::{a_while, idle};
use gpui_kit::{
    AsyncWindowContext, Context, Div, WeakEntity, Window, component::TITLE_BAR_HEIGHT, prelude::*,
    px,
};
use std::{path::PathBuf, time::Duration};

/// How soon the saved cards go on after a picture of the server that somebody waited for.
const LIVE_CHECK: Duration = Duration::from_millis(50);

/// The run, the screen and the viewport of a card.
pub(super) type CardKey = (String, String, u32, u32);

/// A card that a frame has to show and that is not drawn yet.
#[derive(Clone)]
struct Wanted {
    key: CardKey,
    path: String,
    run_dir: Option<PathBuf>,
}

#[derive(Default)]
pub(super) struct Preparing {
    /// What the last frame waited for, in the order of the map.
    wanted: Vec<Wanted>,
    /// Whether somebody works on it.
    busy: bool,
    /// Goes up when what is being made has to be made from something newer.
    generation: u64,
}

impl Preparing {
    pub(super) fn begin_frame(&mut self) {
        self.wanted.clear();
    }

    pub(super) fn want(&mut self, key: CardKey, run: &RunItem, screen: &ScreenItem) {
        if self.wanted.iter().all(|wanted| wanted.key != key) {
            self.wanted.push(Wanted {
                key,
                path: screen.path.clone(),
                run_dir: run.run_dir.clone(),
            });
        }
    }

    /// Whatever is being read or drawn now is not used any more.
    pub(super) fn start_anew(&mut self) {
        self.generation += 1;
    }

    #[cfg(test)]
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    /// As if somebody were at work who never ends.
    #[cfg(test)]
    pub(super) fn occupy(&mut self) {
        self.busy = true;
    }
}

impl DuiDesktopView {
    fn next_wanted(&self) -> Option<&Wanted> {
        let selected = self.active_screen().map(|screen| &screen.id);
        let missing = |wanted: &&Wanted| !self.model_cards.contains_key(&wanted.key);
        let mut left = self.preparing.wanted.iter().filter(missing);
        let first = left.clone().next();
        left.find(|wanted| Some(&wanted.key.1) == selected)
            .or(first)
    }

    /// The card to draw next of those that the last frame waited for: the selected screen, then
    /// in the order of the map.
    #[cfg(test)]
    pub(super) fn next_card(&self) -> Option<CardKey> {
        self.next_wanted().map(|wanted| wanted.key.clone())
    }

    /// The screen of the first card that the last frame showed without its picture.
    pub fn waits_for(&self) -> Option<&str> {
        let wanted = self.preparing.wanted.first()?;
        Some(&wanted.path)
    }

    /// What the cards of this frame wait for, for all of them: most are too small for words.
    pub(super) fn waiting_line(&self) -> Option<Div> {
        let wanted = &self.preparing.wanted;
        let run = &wanted.first()?.key.0;
        let words = if self.run_models.contains_key(run) {
            self.lang.cards_wait(wanted.len())
        } else {
            i18n::strings(self.lang).reads_map.to_owned()
        };
        let p = self.pal();
        let line = row()
            .px_3()
            .py_1()
            .rounded_full()
            .framed(p.glass_line, p.glass)
            .shadow_md()
            .child(small(words, p.foreground));
        let place = row().absolute().left_0().right_0().justify_center();
        Some(place.top(TITLE_BAR_HEIGHT + px(10.0)).child(line))
    }

    /// Goes to work on what this frame waits for, unless somebody is at it.
    pub(super) fn prepare_cards(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preparing.busy || self.preparing.wanted.is_empty() {
            return;
        }
        self.preparing.busy = true;
        cx.spawn_in(window, async move |view, cx| {
            // This frame reaches the screen before the first step.
            idle(cx).await;
            while prepare_next(&view, cx).await.is_some() {
                // The window shows what is new before the next one.
                idle(cx).await;
            }
        })
        .detach();
    }

    /// Keeps the models of a run, unless something newer has to be read by now.
    pub(super) fn keep_model(&mut self, generation: u64, run: String, model: RunModel) {
        if self.preparing.generation == generation {
            self.run_models.insert(run, model);
        }
    }
}

/// Reads the models of the run of the next card, or draws it. Nothing is left to do, or no
/// window is there, after `None`.
async fn prepare_next(
    view: &WeakEntity<DuiDesktopView>,
    cx: &mut AsyncWindowContext,
) -> Option<()> {
    let next = view.update(cx, |view, _| {
        let wanted = view.next_wanted().cloned();
        view.preparing.busy = wanted.is_some();
        let wanted = wanted?;
        let model = view.run_models.get(&wanted.key.0).cloned();
        Some((wanted, model, view.preparing.generation))
    });
    let (wanted, model, generation) = next.ok()??;
    let executor = cx.background_executor().clone();
    let Some(model) = model else {
        let dir = wanted.run_dir;
        let model = executor.spawn(async move { model_card::load_run_model(dir.as_deref()) });
        let model = model.await;
        return (view.update(cx, |view, cx| {
            view.keep_model(generation, wanted.key.0, model);
            cx.notify();
        }))
        .ok();
    };
    let (id, path) = (wanted.key.1.clone(), wanted.path);
    let screen = executor.spawn(async move { model_card::read_screen(&model, &id, &path) });
    draw(view, wanted.key, screen.await, generation, cx).await
}

/// Draws one card in steps, and stops when it has to be made from something newer.
pub(super) async fn draw(
    view: &WeakEntity<DuiDesktopView>,
    key: CardKey,
    screen: Result<ReadScreen, Unpainted>,
    generation: u64,
    cx: &mut AsyncWindowContext,
) -> Option<()> {
    let viewport = (key.2, key.3);
    let begun = view.update(cx, |view, _| {
        let (scale, text) = (view.card_scale, view.card_text.clone());
        screen.map(|screen| BegunCard::new(screen, viewport, scale, text))
    });
    let mut begun = begun.ok()?;
    loop {
        idle(cx).await;
        while view.update(cx, |view, _| view.awaits_live()).ok()? {
            cx.background_executor().timer(LIVE_CHECK).await;
        }
        let ended = view.update(cx, |view, cx| {
            if view.preparing.generation != generation {
                return true;
            }
            let card = match &mut begun {
                Ok(begun) => begun.go_on(a_while()),
                Err(reason) => Some(CardModel::Unrenderable(reason.clone())),
            };
            let Some(card) = card else { return false };
            view.model_cards.insert(key.clone(), card);
            cx.notify();
            true
        });
        if ended.ok()? {
            return Some(());
        }
    }
}
