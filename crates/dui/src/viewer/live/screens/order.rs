//! Which screen is drawn next, and which one gives its place to it.

use super::{Screen, Screens};
use crate::{
    served_inputs::ServedInputs,
    viewer::live::{Cancel, Condition, kept::Job},
};
use std::collections::BTreeMap;

impl Screen {
    /// Somebody made it just now and has not seen it yet.
    fn is_new(&self) -> bool {
        self.added.is_some() && self.picture.is_none()
    }

    fn waits_new(&self) -> bool {
        self.is_new() && self.condition == Condition::Loading
    }
}

impl Screens {
    /// A new route has no last good picture. Do not starve its first load
    /// when unrelated pages keep receiving changes from the server.
    pub(in crate::viewer::live) fn first_load(&self, name: &str) -> Option<u64> {
        self.known
            .get(name)
            .filter(|screen| screen.waits_new())?
            .added
    }

    /// How far each screen is from `shown` in the map.
    fn distances(&self, shown: &str) -> impl Iterator<Item = (usize, &String, &Screen)> {
        let here = self.order.iter().position(|name| name == shown);
        let here = here.unwrap_or(0);
        let screens = self.order.iter().enumerate();
        screens.filter_map(move |(at, name)| Some((at.abs_diff(here), name, self.known.get(name)?)))
    }

    /// The screen to draw next when the server answers `now`: the new ones, then of
    /// those that wait one that needs no loading, then one that somebody changed, otherwise the nearest one to
    /// `shown` in the map. When none waits, one whose picture is not confirmed by an execution.
    /// Beside a new one no other loads, and `is_busy` leaves only the new ones: the shown screen
    /// has not had its turn.
    pub(in crate::viewer::live) fn next(
        &self,
        shown: &str,
        now: &ServedInputs,
        taken: &BTreeMap<String, Cancel>,
        is_busy: bool,
    ) -> Option<(String, Job)> {
        let nothing_waits = !self.is_any_loading();
        let is_first = |(name, screen): (&String, &Screen)| name != shown && screen.waits_new();
        let only_new = is_busy || self.known.iter().any(is_first);
        self.distances(shown)
            .filter(|(_, name, _)| *name != shown && !taken.contains_key(*name))
            .filter(|(_, _, screen)| !only_new || screen.waits_new())
            .filter(|(_, _, screen)| {
                screen.condition == Condition::Loading || (nothing_waits && screen.unconfirmed)
            })
            .map(|(distance, name, screen)| {
                let job = screen.job(now);
                let turn = (matches!(job, Job::Load), !screen.loaded, distance);
                (turn, name, job)
            })
            .min_by_key(|(turn, ..)| *turn)
            .map(|(_, name, job)| (name.clone(), job))
    }

    /// The one of the `taken` screens that ends for a new one that waits: the farthest from
    /// `shown`. It is drawn later.
    pub(in crate::viewer::live) fn giving_way(
        &self,
        shown: &str,
        taken: &BTreeMap<String, Cancel>,
        checking_routes: bool,
    ) -> Option<String> {
        let waits = checking_routes
            || self.known.iter().any(|(name, screen)| {
                let is_free = name != shown && !taken.contains_key(name);
                is_free && screen.waits_new()
            });
        self.distances(shown)
            .filter(|(_, name, screen)| waits && taken.contains_key(*name) && !screen.is_new())
            .max_by_key(|(distance, ..)| *distance)
            .map(|(_, name, _)| name.clone())
    }
}
