//! Keeps the cards of a run beside a running server the same as the screens of its sources. A card
//! keeps its number, by which everything else knows it, also when its screen is gone.

use super::{Archive, WAITING, card::Card, run::RunIndex};
use serde_json::Value;
use std::collections::BTreeSet;

/// What stands in place of a screen that the sources do not have any more.
pub(in crate::viewer) const REMOVED: &str = "This screen was removed from the app";

/// How the map differs from the archive.
#[derive(Default)]
pub(super) struct Followed {
    /// Which card stands where, once a screen came or went.
    places: Option<Vec<usize>>,
    /// The cards without a screen in the archive.
    added: BTreeSet<usize>,
    gone: BTreeSet<usize>,
    /// The links that the sources had last. The archive can know more, from a router that ran.
    links: BTreeSet<(usize, usize)>,
}

impl Archive {
    /// Takes in the screens and links that the sources have by now, and names the cards that
    /// came. The `selected` card keeps its place also when its screen is gone.
    pub(in crate::viewer) fn follow_map(
        &mut self,
        map: &Value,
        selected: Option<usize>,
    ) -> Result<Vec<usize>, String> {
        let run = RunIndex::new(map);
        let (mut new, mut back) = (Vec::new(), Vec::new());
        self.remove(map["gone"].as_array().into_iter().flatten());
        for screen in run.screens()? {
            let id = screen["id"].as_str().ok_or("Missing screen id")?;
            let route = screen["label"].as_str().ok_or("Missing screen path")?;
            let name = screen["name"].as_str();
            if let Some(card) = self.position(id) {
                self.cards[card].rename(name, route);
                if self.bring_back(card, selected) {
                    back.push(card);
                }
                continue;
            }
            let name = name.unwrap_or(route);
            // Its picture comes from the server: there is no model to read or to draw here.
            let [id, name, route] = [id, name, route].map(str::to_owned);
            let card = Card::undrawn(id, name, route, None, WAITING.to_owned());
            self.cards.push(card);
            new.push(self.cards.len() - 1);
        }
        for &card in &new {
            self.followed.added.insert(card);
            self.give_place(card, selected);
        }
        self.follow_links(&run)?;
        new.append(&mut back);
        Ok(new)
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.cards.iter().position(|card| card.id == id)
    }

    fn remove<'a>(&mut self, gone: impl Iterator<Item = &'a Value>) {
        for id in gone.filter_map(Value::as_str) {
            if let Some(card) = self.position(id)
                && self.followed.gone.insert(card)
            {
                self.followed
                    .places
                    .get_or_insert_with(|| (0..self.cards.len()).collect());
                self.frames.drop_begun(card);
                self.cards[card].remove_picture(REMOVED);
            }
        }
    }

    /// Shows the screen of a `card` that was gone again. False when it was there all the time.
    fn bring_back(&mut self, card: usize, selected: Option<usize>) -> bool {
        if !self.followed.gone.remove(&card) {
            return false;
        }
        self.cards[card].remove_picture(WAITING);
        // Another one may have its place by now.
        if !self.places().contains(&card) {
            self.give_place(card, selected);
        }
        true
    }

    /// The first place of a screen that is gone, or else one behind all others.
    fn give_place(&mut self, card: usize, selected: Option<usize>) {
        let gone = &self.followed.gone;
        let is_free = |other: &usize| gone.contains(other) && Some(*other) != selected;
        let before = || {
            (0..self.cards.len())
                .filter(|other| *other < card)
                .collect()
        };
        let places = self.followed.places.get_or_insert_with(before);
        match places.iter().position(is_free) {
            Some(free) => places[free] = card,
            None => places.push(card),
        }
    }

    fn follow_links(&mut self, run: &RunIndex<'_>) -> Result<(), String> {
        let mut links = BTreeSet::new();
        let mut presented = Vec::new();
        for link in run.links()? {
            let end = |key: &str| self.position(link[key].as_str()?);
            let (Some(from), Some(to)) = (end("source"), end("target")) else {
                continue;
            };
            links.insert((from, to));
            if link["navigationKind"] == "present" || link["origin"] == "overlay" {
                presented.push((from, to));
            }
        }
        let before = std::mem::replace(&mut self.followed.links, links);
        let now = &self.followed.links;
        for (known, new) in [
            (&mut self.edges, now.iter().copied().collect()),
            (&mut self.present_edges, presented),
        ] {
            known.retain(|link| !before.contains(link) && !now.contains(link));
            known.extend(new);
        }
        Ok(())
    }

    /// The card of each place on the map. A screen that is gone leaves its place empty.
    pub(in crate::viewer) fn places(&self) -> Vec<usize> {
        let all = || (0..self.cards.len()).collect();
        self.followed.places.clone().unwrap_or_else(all)
    }

    /// Moves the cards together where screens are gone.
    pub(in crate::viewer) fn close_gaps(&mut self) {
        if let Some(places) = &mut self.followed.places {
            places.retain(|card| !self.followed.gone.contains(card));
        }
    }

    pub(in crate::viewer) fn is_gone(&self, card: usize) -> bool {
        self.followed.gone.contains(&card)
    }

    /// Whether the screen `id` was on the map and is gone.
    pub(in crate::viewer) fn has_lost(&self, id: &str) -> bool {
        self.position(id).is_some_and(|card| self.is_gone(card))
    }

    /// Whether the archive has no model of the card, whatever the size of the window.
    pub(super) fn is_added(&self, card: usize) -> bool {
        self.followed.added.contains(&card)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(screens: &[&str], links: &[(&str, &str)], gone: &[&str]) -> Value {
        let nodes: Vec<_> = (screens.iter())
            .map(|id| json!({"kind": "screen", "id": id, "label": format!("/{id}"), "name": id}))
            .collect();
        let edges: Vec<_> = (links.iter())
            .map(|(from, to)| json!({"kind": "linksTo", "source": from, "target": to}))
            .collect();
        json!({"nodes": nodes, "edges": edges, "gone": gone})
    }

    /// A map with the screens `a`, `b` and `c`, of which `a` leads to `b`.
    fn archive() -> Archive {
        let run = map(&["a", "b", "c"], &[("a", "b")], &[]);
        let mut archive =
            Archive::from_run(&run, &std::collections::BTreeMap::new()).expect("a run");
        assert_eq!(archive.follow_map(&run, None), Ok(vec![]));
        assert_eq!(archive.places(), [0, 1, 2]);
        archive
    }

    fn shown(archive: &Archive) -> Vec<&str> {
        let places = archive.places().into_iter();
        let shown = places.map(|card| {
            let there = !archive.is_gone(card);
            if there { archive.cards[card].id() } else { "-" }
        });
        shown.collect()
    }

    #[test]
    fn a_new_screen_stands_behind_the_others_with_its_links() {
        let mut archive = archive();
        let now = map(&["a", "new", "b", "c"], &[("a", "b"), ("new", "a")], &[]);
        assert_eq!(archive.follow_map(&now, None), Ok(vec![3]));
        assert_eq!(shown(&archive), ["a", "b", "c", "new"]);
        assert_eq!(archive.edges, [(0, 1), (3, 0)]);
        assert_eq!(archive.cards[3].route, "/new");
        assert_eq!(
            archive.cards[3].frame.as_ref().err().map(String::as_str),
            Some(WAITING)
        );
    }

    #[test]
    fn a_removed_screen_leaves_its_place_empty_for_the_next_new_one() {
        let mut archive = archive();
        assert_eq!(
            archive.follow_map(&map(&["a", "c"], &[], &["b"]), None),
            Ok(vec![])
        );
        assert_eq!(shown(&archive), ["a", "-", "c"]);
        assert_eq!(archive.edges, []);
        assert_eq!(
            archive.cards[1].frame.as_ref().err().map(String::as_str),
            Some(REMOVED)
        );
        let renamed = map(&["a", "n", "c", "m"], &[("a", "n")], &["b"]);
        assert_eq!(archive.follow_map(&renamed, None), Ok(vec![3, 4]));
        assert_eq!(shown(&archive), ["a", "n", "c", "m"]);
        assert_eq!(archive.edges, [(0, 3)]);
    }

    #[test]
    fn a_removed_screen_that_is_selected_keeps_its_place() {
        let mut archive = archive();
        let renamed = map(&["a", "n", "c"], &[], &["b"]);
        assert_eq!(archive.follow_map(&renamed, Some(1)), Ok(vec![3]));
        assert_eq!(archive.places(), [0, 1, 2, 3]);
        assert_eq!(shown(&archive), ["a", "-", "c", "n"]);
    }

    #[test]
    fn a_screen_that_is_back_has_its_card_and_waits_for_a_picture() {
        let mut archive = archive();
        assert_eq!(
            archive.follow_map(&map(&["a", "c"], &[], &["b"]), None),
            Ok(vec![])
        );
        let back = map(&["a", "b", "c"], &[("a", "b")], &[]);
        assert_eq!(archive.follow_map(&back, None), Ok(vec![1]));
        assert_eq!(shown(&archive), ["a", "b", "c"]);
        assert_eq!(archive.edges, [(0, 1)]);
        assert_eq!(
            archive.cards[1].frame.as_ref().err().map(String::as_str),
            Some(WAITING)
        );
    }

    #[test]
    fn a_screen_of_the_archive_stays_until_the_sources_say_that_it_is_gone() {
        let mut archive = archive();
        archive.edges.push((2, 0));
        archive.cards[1].name = "Orders".into();
        let mut now = map(&["a", "b"], &[("a", "b")], &[]);
        now["nodes"][1]["name"] = Value::Null;
        assert_eq!(archive.follow_map(&now, None), Ok(vec![]));
        assert_eq!(shown(&archive), ["a", "b", "c"]);
        // Nor is a link gone that only the router had, nor a name that nobody gave again.
        assert_eq!(archive.edges, [(2, 0), (0, 1)]);
        assert_eq!(archive.cards[1].name, "Orders");
    }

    #[test]
    fn the_gaps_close_when_the_map_is_arranged_anew() {
        let mut archive = archive();
        assert_eq!(
            archive.follow_map(&map(&["a", "c"], &[], &["b"]), None),
            Ok(vec![])
        );
        archive.close_gaps();
        assert_eq!(shown(&archive), ["a", "c"]);
        assert_eq!(
            archive.follow_map(&map(&["a", "b", "c"], &[], &[]), None),
            Ok(vec![1])
        );
        assert_eq!(shown(&archive), ["a", "c", "b"]);
    }
}
