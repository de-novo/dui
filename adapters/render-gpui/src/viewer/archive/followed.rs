//! Keeps the cards of a run beside a running server the same as the screens of its sources. A card
//! keeps its number while present. Archived cards also keep their number across removals.

use super::{Archive, WAITING, card::Card, run::RunIndex};
use dui_core::screen_names::screen_path;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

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
    /// A returned route must not pick up a delayed model from its old archive.
    retired: BTreeSet<usize>,
    /// IDs retired in the latest snapshot, before their slots were reused.
    removed: Vec<String>,
    /// The links that the sources had last. The archive can know more, from a router that ran.
    links: BTreeSet<(usize, usize)>,
}

impl Followed {
    pub(super) fn retired(&self, index: usize) -> bool {
        self.retired.contains(&index)
    }

    pub(super) fn is_gone(&self, index: usize) -> bool {
        self.gone.contains(&index)
    }

    /// Reused storage can be behind an earlier free place. Swap the two
    /// empty slots without shifting an occupied row or a selected notice.
    fn place(
        &mut self,
        previous_len: usize,
        selected: Option<usize>,
        arrived: &[usize],
        restored: &BTreeSet<usize>,
    ) {
        if arrived.is_empty() && self.gone.is_empty() {
            return;
        }
        let places = self
            .places
            .get_or_insert_with(|| (0..previous_len).collect());
        if arrived.is_empty() {
            return;
        }
        let new: BTreeSet<_> = arrived
            .iter()
            .copied()
            .filter(|i| !restored.contains(i))
            .collect();
        let mut at = BTreeMap::new();
        let mut holes = Vec::new();
        for (place, &index) in places.iter().enumerate() {
            if selected != Some(index) && (self.gone.contains(&index) || new.contains(&index)) {
                holes.push(place);
            }
            at.insert(index, place);
        }
        let mut holes = holes.into_iter();
        for &index in arrived {
            if restored.contains(&index) && at.contains_key(&index) {
                continue;
            }
            if let Some(place) = holes.next() {
                let old = places[place];
                if let Some(&previous) = at.get(&index) {
                    places[previous] = old;
                    at.insert(old, previous);
                } else {
                    at.remove(&old);
                }
                places[place] = index;
            } else {
                places.push(index);
            }
        }
    }
}

impl Archive {
    /// Takes in the screens and links that the sources have by now, and names the cards that
    /// came. The `selected` card keeps its place also when its screen is gone.
    pub(in crate::viewer) fn follow_map(
        &mut self,
        map: &Value,
        selected: Option<usize>,
    ) -> Result<Vec<usize>, String> {
        // Validate the entire snapshot before retiring any screen. In particular,
        // a missing route list is different from a successful empty analysis.
        let run = RunIndex::new(map);
        let links = run.links()?;
        let mut present = BTreeSet::new();
        let mut screens = Vec::new();
        for screen in run.screens()? {
            let id = screen["id"].as_str().ok_or("Missing screen id")?;
            let route = screen_path(screen).ok_or("Missing screen path")?;
            if id.is_empty() || !present.insert(id) {
                return Err(format!("Invalid or duplicate screen {id}"));
            }
            screens.push((id, route, screen["name"].as_str()));
        }
        let gone: BTreeSet<_> = map["gone"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let previous_len = self.cards.len();
        let mut reusable = self.retire_missing(&present, &gone, selected).into_iter();
        let mut positions: BTreeMap<_, _> = self
            .cards
            .iter()
            .enumerate()
            .filter(|(_, card)| !card.id().is_empty())
            .map(|(index, card)| (card.id().to_owned(), index))
            .collect();
        let mut arrived = Vec::new();
        let mut restored = BTreeSet::new();
        for (id, route, name) in screens {
            if let Some(&index) = positions.get(id) {
                self.cards[index].rename(name, route);
                if self.followed.gone.remove(&index) {
                    self.cards[index].remove_picture(WAITING);
                    restored.insert(index);
                    arrived.push(index);
                }
                continue;
            }
            let card = Card::undrawn(
                id.into(),
                name.unwrap_or(route).into(),
                route.into(),
                None,
                WAITING.to_owned(),
            );
            let index = match reusable.next() {
                Some(index) => {
                    self.cards[index] = card;
                    self.followed.gone.remove(&index);
                    index
                }
                None => {
                    let index = self.cards.len();
                    self.cards.push(card);
                    self.followed.added.insert(index);
                    index
                }
            };
            positions.insert(id.to_owned(), index);
            arrived.push(index);
        }
        self.followed
            .place(previous_len, selected, &arrived, &restored);
        self.follow_links(links, &positions);
        Ok(arrived)
    }

    /// Runtime-only archive routes need explicit removal. A dynamic route
    /// belongs to the current source snapshot alone. Keep only its slot,
    /// unless the user is still looking at the removal notice.
    fn retire_missing(
        &mut self,
        present: &BTreeSet<&str>,
        gone: &BTreeSet<&str>,
        selected: Option<usize>,
    ) -> Vec<usize> {
        let mut reusable = Vec::new();
        let mut retired = Vec::new();
        self.followed.removed.clear();
        for (index, card) in self.cards.iter_mut().enumerate() {
            let added = self.followed.added.contains(&index);
            if present.contains(card.id()) {
                continue;
            }
            if (added || gone.contains(card.id())) && self.followed.gone.insert(index) {
                self.followed.removed.push(card.id().to_owned());
                self.frames.drop_begun(index);
                self.previews.remove(&index);
                for viewport in self.other_viewports.values_mut() {
                    if let Some(model) = viewport.get_mut(index) {
                        *model = Default::default();
                    }
                }
                retired.push(index);
                if !added {
                    self.followed.retired.insert(index);
                }
                card.remove_picture(REMOVED);
            }
            if added && selected != Some(index) {
                card.id = String::new();
                card.name = String::new();
                card.route = String::new();
                reusable.push(index);
            }
        }
        self.unread.retire(&retired);
        reusable
    }

    pub(in crate::viewer) fn take_removed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.followed.removed)
    }

    fn follow_links<'a>(
        &mut self,
        edges: impl Iterator<Item = &'a Value>,
        positions: &BTreeMap<String, usize>,
    ) {
        let mut links = BTreeSet::new();
        let mut presented = Vec::new();
        for link in edges {
            let end = |key: &str| positions.get(link[key].as_str()?).copied();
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
        self.followed.is_gone(card)
    }

    /// A retired dynamic screen may no longer occupy any storage.
    pub(in crate::viewer) fn has_lost(&self, id: &str) -> bool {
        self.cards
            .iter()
            .position(|card| card.id() == id)
            .is_none_or(|card| self.is_gone(card))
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
    fn replacing_dynamic_routes_bounds_the_slots_and_keeps_the_selected_notice() {
        let mut archive = archive();
        archive
            .follow_map(&map(&["x", "y"], &[], &[]), None)
            .expect("added");
        for revision in 0..500 {
            let id = format!("new-{revision}");
            let now = map(&["y", &id], &[("a", &id)], &[]);
            archive.follow_map(&now, Some(3)).expect("changed");
            assert_eq!(shown(&archive), ["a", "b", "c", "-", "y", &id]);
            assert_eq!(archive.cards.len(), 6);
            assert_eq!(archive.edges, [(0, 5)]);
            assert_eq!(archive.cards[3].id(), "x");
            assert_eq!(
                archive.cards[3].frame.as_ref().err().map(String::as_str),
                Some(REMOVED)
            );
        }
        let now = map(&["y", "next"], &[], &[]);
        archive.follow_map(&now, None).expect("selection closed");
        assert_eq!(shown(&archive), ["a", "b", "c", "next", "y", "-"]);
        assert!(
            !archive
                .cards
                .iter()
                .any(|card| card.id() == "x" || card.id().starts_with("new-"))
        );
    }

    #[test]
    fn a_recycled_card_fills_an_earlier_archive_gap_then_yields_its_old_place() {
        let mut archive = archive();
        let initial = map(&["x", "y"], &[("x", "b")], &[]);
        archive.follow_map(&initial, None).expect("added");
        let now = map(&["z", "y"], &[("y", "z")], &["b"]);
        assert_eq!(archive.follow_map(&now, None), Ok(vec![3]));
        assert_eq!(archive.take_removed(), ["b", "x"]);
        assert_eq!(archive.places(), [0, 3, 2, 1, 4]);
        assert_eq!(shown(&archive), ["a", "z", "c", "-", "y"]);
        assert_eq!(archive.edges, [(4, 3)]);

        let back = map(&["z", "y", "b"], &[("y", "b")], &[]);
        assert_eq!(archive.follow_map(&back, None), Ok(vec![1]));
        assert_eq!(shown(&archive), ["a", "z", "c", "b", "y"]);
        assert_eq!(archive.edges, [(4, 1)]);
        assert!(archive.take_removed().is_empty());
    }

    #[test]
    fn a_selected_dynamic_route_can_return_in_place_before_dismissal() {
        let mut archive = archive();
        let first = map(&["x"], &[], &[]);
        archive.follow_map(&first, None).expect("added");
        let without = map(&["y"], &[], &[]);
        archive.follow_map(&without, Some(3)).expect("removed");
        assert_eq!(archive.take_removed(), ["x"]);
        assert_eq!(shown(&archive), ["a", "b", "c", "-", "y"]);
        let back = map(&["y", "x"], &[], &[]);
        assert_eq!(archive.follow_map(&back, Some(3)), Ok(vec![3]));
        assert_eq!(shown(&archive), ["a", "b", "c", "x", "y"]);
        let frame = archive.cards[3].frame.as_ref();
        assert_eq!(frame.err().map(String::as_str), Some(WAITING));
    }

    #[test]
    fn invalid_map_keeps_the_previous_screens_and_links() {
        let mut archive = archive();
        let before = map(&["x"], &[("a", "x")], &[]);
        archive.follow_map(&before, None).expect("added");
        let invalid = json!({"nodes":[{"kind":"screen","id":"z"}],"edges":[],"gone":["a"]});
        assert!(archive.follow_map(&invalid, None).is_err());
        assert_eq!(shown(&archive), ["a", "b", "c", "x"]);
        assert_eq!(archive.edges, [(0, 3)]);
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
