//! Which screens have a picture. A picture is much larger than the model it is drawn from, so a
//! viewer holds as many as its memory allows: the selected screen first, then those in view. A
//! screen without one is drawn when it comes into view.

use super::Archive;
use crate::{RenderEnv, memory, model_in_turns::free_left};
use gpui::{Window, WindowTextSystem};
use std::rc::Rc;

/// What stands in place of a screen that is drawn as soon as it is its turn.
pub(in crate::viewer) const WAITING: &str = "Waiting to be drawn";
/// What stands in place of a screen for which there is no memory.
pub(in crate::viewer) const NO_ROOM: &str =
    "Not drawn: the screens in view fill the viewer's memory. Zoom in to see this one";

/// How much a viewer may hold before it draws one more screen. Of the 4 GB of a browser's page
/// this leaves enough to read and lay out the largest one.
const LIMIT: usize = 1 << 30;

/// The rank of all screens that are not in view.
const OUT_OF_VIEW: usize = usize::MAX;

/// What screens are laid out for.
pub struct Surface {
    /// The device pixels in a CSS pixel.
    pub device_scale: f32,
    pub text: Rc<WindowTextSystem>,
}

impl From<&Window> for Surface {
    fn from(window: &Window) -> Self {
        Self {
            device_scale: window.scale_factor(),
            text: window.text_system().clone(),
        }
    }
}

/// The order in which screens get memory.
pub(super) struct Frames {
    /// The screens in view, the most important one first.
    pub(super) in_view: Vec<usize>,
    pub(super) limit: usize,
}

impl Default for Frames {
    fn default() -> Self {
        Self {
            in_view: Vec::new(),
            limit: LIMIT,
        }
    }
}

impl Frames {
    fn rank(&self, card: usize) -> usize {
        let position = self.in_view.iter().position(|shown| *shown == card);
        position.unwrap_or(OUT_OF_VIEW)
    }
}

impl Archive {
    /// Says which screens are in view, the selected one first.
    pub fn show(&mut self, in_view: Vec<usize>) {
        self.frames.in_view = in_view;
    }

    /// Holds at most `bytes` before one more screen is drawn.
    pub fn limit_memory(&mut self, bytes: usize) {
        self.frames.limit = bytes;
    }

    /// Lay the cards out again when the window is on a screen with other pixels.
    pub fn follow_screen(&mut self, env: &RenderEnv, window: &Window) {
        if self.device_scale != window.scale_factor() {
            self.layout(env, window, None);
        }
    }

    pub fn layout(&mut self, env: &RenderEnv, window: &Window, only: Option<usize>) {
        self.lay_out(env, &window.into(), only);
    }

    /// Lays out one screen or all of them. Of all, those whose model was given up keep the
    /// picture they have until it is their turn.
    pub fn lay_out(&mut self, env: &RenderEnv, surface: &Surface, only: Option<usize>) {
        if only.is_none() {
            self.device_scale = surface.device_scale;
        }
        if let Err(reason) = self.select_viewport(env) {
            for card in &mut self.cards {
                card.frame = Err(format!("Unrenderable · {reason}"));
            }
            return;
        }
        match only {
            Some(card) => self.draw(card, env, surface),
            None => {
                for card in 0..self.cards.len() {
                    if self.cards[card].kept.is_some() {
                        self.cards[card].wait_with_picture();
                    } else {
                        self.draw(card, env, surface);
                    }
                }
            }
        }
    }

    /// Takes a new picture of the screen `id`. One that is out of view waits.
    pub fn draw_anew(
        &mut self,
        id: &str,
        executed: Self,
        env: &RenderEnv,
        surface: &Surface,
    ) -> Result<(), String> {
        let index = self.replace_picture(id, executed)?;
        let card = &mut self.cards[index];
        if card.kept.is_some() && self.frames.rank(index) == OUT_OF_VIEW {
            card.wait(WAITING);
            card.put_model_away();
        } else {
            self.lay_out(env, surface, Some(index));
        }
        Ok(())
    }

    /// Draws the first screen in view that waits and for which there is room; whether it did.
    pub fn draw_next(&mut self, env: &RenderEnv, surface: &Surface) -> bool {
        let in_view = self.frames.in_view.iter();
        let next = in_view.copied().find(|&card| {
            let waits = |card: &super::Card| card.waits && card.has_model();
            self.cards.get(card).is_some_and(waits) && self.can_have_room(card)
        });
        if let Some(card) = next {
            self.draw(card, env, surface);
        }
        next.is_some()
    }

    /// Draws a screen, unless more important ones leave no room for it.
    fn draw(&mut self, index: usize, env: &RenderEnv, surface: &Surface) {
        if !self.cards[index].has_model() {
            return;
        }
        free_left(|| false);
        // The most important screen is drawn also when all others gave their pictures up.
        if !self.make_room(index) && self.frames.rank(index) != 0 {
            let card = &mut self.cards[index];
            card.wait(NO_ROOM);
            card.put_model_away();
            return;
        }
        let env = &RenderEnv {
            device_scale: surface.device_scale,
            ..env.clone()
        };
        let card = &mut self.cards[index];
        card.frame = card
            .layout(env, surface)
            .map_err(|error| format!("Unrenderable · {error}"));
        card.waits = false;
        card.put_model_away();
        self.make_room(index);
    }

    /// Whether there is memory for pictures that nobody is waiting to see.
    pub(in crate::viewer) fn has_room_to_spare(&self) -> bool {
        memory::held() <= self.frames.limit / 2
    }

    /// Whether there is memory to draw `card`, or less important pictures that can go for it.
    pub(super) fn can_have_room(&self, card: usize) -> bool {
        self.has_room() || self.least_important(card).is_some()
    }

    fn has_room(&self) -> bool {
        let fits = || memory::held() <= self.frames.limit;
        // What is left of a model must not cost a screen its picture.
        fits() || !free_left(|| false) && fits()
    }

    /// Gives pictures up until there is room to draw `card`; false when only more important
    /// ones are left.
    fn make_room(&mut self, card: usize) -> bool {
        while !self.has_room() {
            let Some(other) = self.least_important(card) else {
                return false;
            };
            let in_view = self.frames.rank(other) != OUT_OF_VIEW;
            self.cards[other].wait(if in_view { NO_ROOM } else { WAITING });
        }
        true
    }

    /// The least important screen after `card` with a picture that can be drawn again.
    fn least_important(&self, card: usize) -> Option<usize> {
        let rank = self.frames.rank(card);
        (0..self.cards.len())
            .filter(|&other| {
                let held = &self.cards[other];
                other != card && held.kept.is_some() && held.frame.is_ok()
            })
            .map(|other| (self.frames.rank(other), other))
            .filter(|(other, _)| *other > rank || *other == OUT_OF_VIEW)
            .max()
            .map(|(_, other)| other)
    }
}
