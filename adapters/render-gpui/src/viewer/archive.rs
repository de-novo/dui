//! The screens of a run as cards that a reviewer can switch between states and viewports.
//!
//! `reading` and `run` make the cards, `declared_states`, `states` and `viewports` add what they can
//! show, and `card` lays out the one that is selected with the help of `projection`.

mod card;
mod controls;
mod declared_states;
mod executed_models;
mod expressions;
mod mock_values;
mod mocked;
mod node_facts;
mod overlay;
mod projection;
mod reading;
mod run;
mod source_inputs;
mod states;
#[cfg(test)]
mod test_support;
mod viewports;

use super::evidence::{CommentList, DiffReport};
use crate::RenderEnv;
pub use card::{Card, Frame, location};
pub use controls::{Choice, ChoiceKind, DeclaredOverlay, ListControl};
pub use executed_models::StateRequest;
use executed_models::ViewportCard;
use gpui::Window;
pub use mocked::{DataMark, MockedData};
pub use source_inputs::{SourceInputTruncation, SourceInputs};
use std::collections::{BTreeMap, BTreeSet};

type ViewportSize = (u32, u32);

#[derive(Default)]
pub struct Archive {
    pub(super) active_viewport: Option<ViewportSize>,
    other_viewports: BTreeMap<ViewportSize, Vec<ViewportCard>>,
    pub(super) deferred: BTreeSet<ViewportSize>,
    pub cards: Vec<Card>,
    pub edges: Vec<(usize, usize)>,
    pub present_edges: Vec<(usize, usize)>,
    pub diff: Option<DiffReport>,
    pub comments: CommentList,
    pub source_inputs_truncation: Option<SourceInputTruncation>,
    /// The device pixels in a CSS pixel that all cards were last laid out for.
    device_scale: f32,
}

impl Archive {
    pub async fn load_images(&mut self, mut read: impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>) {
        let mut cache = super::images::Cache::default();
        for card in &mut self.cards {
            card.images
                .load(&card.component, &mut cache, &mut read)
                .await;
        }
        for card in self.other_viewports.values_mut().flatten() {
            card.images
                .load(&card.component, &mut cache, &mut read)
                .await;
        }
        if let Some(card) = self.cards.first() {
            super::page_font_files::load(&card.metadata, &card.images.base, &mut cache, &mut read)
                .await;
        }
    }

    fn link_declared_overlays(&mut self) {
        let mut overlay_pairs: Vec<(usize, usize)> = self.present_edges.clone();
        for (idx, card) in self.cards.iter().enumerate() {
            if let Some((parent_route, _)) = card.route.split_once("#overlay:")
                && let Some(parent_idx) = self.cards.iter().position(|c| c.route == parent_route)
                && !overlay_pairs.contains(&(parent_idx, idx))
            {
                overlay_pairs.push((parent_idx, idx));
            }
        }
        for (from, to) in overlay_pairs {
            if from == to || self.cards[to].component.is_null() {
                continue;
            }
            let target = &self.cards[to];
            let overlay = DeclaredOverlay {
                id: target.id.clone(),
                name: target.name.clone(),
                route: target.route.clone(),
                component: target.component.clone(),
            };
            if !self.cards[from].overlays.iter().any(|o| o.id == overlay.id) {
                self.cards[from].overlays.push(overlay);
            }
        }
    }

    /// The screens that the application left for another screen of the map, with that screen.
    pub(super) fn ends(&self) -> Vec<(usize, usize)> {
        let at = |route: &str| self.cards.iter().position(|card| card.route == route);
        let ends = self.cards.iter().enumerate();
        ends.filter_map(|(from, card)| Some((from, at(card.ends_at()?)?)))
            .collect()
    }

    /// Draws the one screen `id` as `executed` has it; the position of its card.
    pub(super) fn replace_picture(&mut self, id: &str, executed: Self) -> Result<usize, String> {
        let picture = executed
            .cards
            .into_iter()
            .find(|card| card.id == id)
            .ok_or_else(|| format!("No picture of {id}"))?;
        let index = self
            .cards
            .iter()
            .position(|card| card.id == id)
            .ok_or_else(|| format!("No screen {id}"))?;
        self.cards[index].replace_picture(picture);
        Ok(index)
    }

    pub fn attach_diff(&mut self, diff: DiffReport) {
        self.diff = Some(diff);
    }

    pub fn attach_comments(&mut self, comments: CommentList) {
        self.comments = comments;
    }

    /// Lay the cards out again when the window is on a screen with other pixels.
    pub fn follow_screen(&mut self, env: &RenderEnv, window: &Window) {
        if self.device_scale != window.scale_factor() {
            self.layout(env, window, None);
        }
    }

    pub fn layout(&mut self, env: &RenderEnv, window: &Window, only: Option<usize>) {
        if only.is_none() {
            self.device_scale = window.scale_factor();
        }
        if let Err(reason) = self.select_viewport(env) {
            for card in &mut self.cards {
                card.frame = Err(format!("Unrenderable · {reason}"));
            }
            return;
        }
        let env = &RenderEnv {
            device_scale: window.scale_factor(),
            ..env.clone()
        };
        for (i, card) in self.cards.iter_mut().enumerate() {
            if !card.component.is_null() && only.is_none_or(|n| n == i) {
                card.frame = card
                    .layout(env, window)
                    .map_err(|e| format!("Unrenderable · {e}"));
            }
        }
    }
}
