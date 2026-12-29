//! Keeps the map the same as the screens of a running app: a new one gets a card, one that is gone
//! leaves its place empty, and nothing else moves.

use super::{Viewer, archive::Card, camera::Camera, live::LiveRoutes};
use gpui::Window;
use serde_json::Value;

impl Viewer {
    /// Takes in the screens and links that the sources have by now.
    pub(super) fn take_map(&mut self, map: &Value, window: &Window) -> LiveRoutes {
        let arrived = match self.archive.follow_map(map, self.selected) {
            Ok(arrived) => arrived,
            Err(reason) => {
                self.error = Some(format!("The map of the app cannot be read: {reason}"));
                return LiveRoutes::default();
            }
        };
        let changes = LiveRoutes {
            arrived: arrived
                .iter()
                .map(|&i| self.archive.cards[i].id().to_owned())
                .collect(),
            removed: self.archive.take_removed(),
        };
        self.visible = if self.filter.is_empty() {
            self.archive.places()
        } else {
            let mut visible = std::mem::take(&mut self.visible);
            let known: std::collections::BTreeSet<_> = visible.iter().copied().collect();
            let is_new = |card: &usize| !known.contains(card);
            let wanted = |card: &usize| self.matches(&self.archive.cards[*card]);
            let new: Vec<_> = arrived.into_iter().filter(is_new).filter(wanted).collect();
            visible.extend(new);
            visible
        };
        for id in &changes.removed {
            self.live.forget(id);
        }
        let columns = self.overview.unwrap_or(self.camera).columns;
        self.columns = (columns > 0).then_some(columns);
        if self.camera.fitted {
            self.fit(window);
        }
        changes
    }

    /// Use the same card rectangles as painting and hit testing, including
    /// the selected placeholder. A slot outlives the picture that occupied it.
    pub(super) fn map_places(&self) -> Value {
        let rect_at = self.card_rects();
        self.shown()
            .map(|(place, index)| {
                let rect = rect_at(place);
                let card = &self.archive.cards[index];
                serde_json::json!({
                    "screen": card.id(), "route": card.route, "place": place,
                    "removed": self.archive.is_gone(index),
                    "bounds": [f32::from(rect.origin.x), f32::from(rect.origin.y),
                        f32::from(rect.size.width), f32::from(rect.size.height)]
                })
            })
            .collect()
    }

    pub(super) fn matches(&self, card: &Card) -> bool {
        let query = self.filter.to_lowercase();
        card.name.to_lowercase().contains(&query) || card.route.to_lowercase().contains(&query)
    }

    /// The place and the number of each card on the map. One whose screen is gone stays as long as
    /// it is selected, and says so.
    pub(super) fn shown(&self) -> impl Iterator<Item = (usize, usize)> {
        let shown = self.visible.iter().copied().enumerate();
        shown.filter(|(_, card)| {
            self.selected == Some(*card)
                || (!self.archive.is_gone(*card)
                    && (self.filter.is_empty() || self.matches(&self.archive.cards[*card])))
        })
    }

    /// The camera that shows the whole map. As long as the app only gains and loses screens, each
    /// card keeps its row and column.
    pub(super) fn fitted_camera(&self) -> Camera {
        let count = self.visible.len();
        if let Some(columns) = self.columns.filter(|columns| *columns <= count) {
            return Camera::with_columns(self.area, self.viewport(), count, columns);
        }
        let links: std::collections::BTreeSet<_> = self.archive.edges.iter().copied().collect();
        let linked: Vec<_> = self
            .visible
            .windows(2)
            .map(|ids| links.contains(&(ids[0], ids[1])) || links.contains(&(ids[1], ids[0])))
            .collect();
        Camera::fit(self.area, self.viewport(), count, &linked)
    }

    /// Arranges the cards anew.
    pub(super) fn arrange(&mut self, window: &Window) {
        self.columns = None;
        self.fit(window);
    }
}
