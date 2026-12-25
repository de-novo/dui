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
        self.added && self.picture.is_none()
    }
}

impl Screens {
    /// How far each screen is from `shown` in the map.
    fn distances(&self, shown: &str) -> impl Iterator<Item = (usize, &String, &Screen)> {
        let here = self.order.iter().position(|name| name == shown);
        let here = here.unwrap_or(0);
        let screens = self.order.iter().enumerate();
        screens.filter_map(move |(at, name)| Some((at.abs_diff(here), name, self.known.get(name)?)))
    }

    /// The screen to draw next when the server answers `now`: of those that wait, one that needs
    /// no loading, then a new one, then one that somebody changed, otherwise the nearest one to
    /// `shown` in the map. When none waits, one whose picture is not confirmed by an execution.
    pub(in crate::viewer::live) fn next(
        &self,
        shown: &str,
        now: &ServedInputs,
        taken: &BTreeMap<String, Cancel>,
    ) -> Option<(String, Job)> {
        let nothing_waits = !self.is_any_loading();
        self.distances(shown)
            .filter(|(_, name, _)| *name != shown && !taken.contains_key(*name))
            .filter(|(_, _, screen)| {
                screen.condition == Condition::Loading || (nothing_waits && screen.unconfirmed)
            })
            .map(|(distance, name, screen)| {
                let job = screen.job(now);
                let turn = (
                    matches!(job, Job::Load),
                    !screen.is_new(),
                    !screen.loaded,
                    distance,
                );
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
    ) -> Option<String> {
        let waits = self.known.iter().any(|(name, screen)| {
            let is_free = name != shown && !taken.contains_key(name);
            is_free && screen.is_new() && screen.condition == Condition::Loading
        });
        self.distances(shown)
            .filter(|(_, name, screen)| waits && taken.contains_key(*name) && !screen.is_new())
            .max_by_key(|(distance, ..)| *distance)
            .map(|(_, name, _)| name.clone())
    }
}
