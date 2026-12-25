//! Owns where each element stands in the document, for a question that is asked of many pairs.

use super::elements::ElementEntry;
use std::collections::BTreeMap;

/// An element by its number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place(usize);

struct Position<'a> {
    id: &'a str,
    parent: Option<Place>,
    depth: usize,
    out_of_flow: bool,
}

/// How two elements stand to each other.
#[derive(Debug, PartialEq)]
pub(super) enum Relation {
    /// One of them is the other one or holds it.
    Nested,
    /// The first ancestor that they share, and its children that hold the one and the other.
    Fork {
        parent: Place,
        first: Place,
        second: Place,
    },
    /// They share no ancestor.
    Apart,
}

pub(super) struct Ancestry<'a> {
    places: BTreeMap<&'a str, Place>,
    positions: Vec<Position<'a>>,
}

impl<'a> Ancestry<'a> {
    /// The places of `elements`. `out_of_flow` says which of them their parent does not lay out
    /// in its flow.
    pub(super) fn of(
        elements: &BTreeMap<String, ElementEntry<'a>>,
        out_of_flow: impl Fn(&str) -> bool,
    ) -> Self {
        let entries = || elements.values().map(|entry| entry.element.id.as_str());
        let places: BTreeMap<_, _> = entries()
            .enumerate()
            .map(|(number, id)| (id, Place(number)))
            .collect();
        let mut positions: Vec<_> = elements
            .values()
            .map(|entry| Position {
                id: entry.element.id.as_str(),
                parent: entry
                    .parent
                    .as_deref()
                    .and_then(|parent| places.get(parent).copied()),
                depth: 0,
                out_of_flow: out_of_flow(&entry.element.id),
            })
            .collect();
        for number in 0..positions.len() {
            let mut depth = 0;
            let mut above = positions[number].parent;
            while let Some(place) = above {
                depth += 1;
                above = positions[place.0].parent;
            }
            positions[number].depth = depth;
        }
        Self { places, positions }
    }

    pub(super) fn place(&self, id: &str) -> Option<Place> {
        self.places.get(id).copied()
    }

    pub(super) fn id(&self, place: Place) -> &'a str {
        self.positions[place.0].id
    }

    pub(super) fn is_out_of_flow(&self, place: Place) -> bool {
        self.positions[place.0].out_of_flow
    }

    /// `place` and its ancestors, from the inside out.
    pub(super) fn upwards(&self, place: Place) -> impl Iterator<Item = Place> {
        std::iter::successors(Some(place), |place| self.positions[place.0].parent)
    }

    /// Whether `outer` is `inner` or one of its ancestors.
    pub(super) fn holds(&self, outer: Place, inner: Place) -> bool {
        self.at_depth(inner, self.positions[outer.0].depth) == Some(outer)
    }

    pub(super) fn relation(&self, first: Place, second: Place) -> Relation {
        let depth = |place: Place| self.positions[place.0].depth;
        let level = depth(first).min(depth(second));
        let (Some(mut first), Some(mut second)) =
            (self.at_depth(first, level), self.at_depth(second, level))
        else {
            return Relation::Apart;
        };
        if first == second {
            return Relation::Nested;
        }
        while let (Some(above_first), Some(above_second)) = (
            self.positions[first.0].parent,
            self.positions[second.0].parent,
        ) {
            if above_first == above_second {
                return Relation::Fork {
                    parent: above_first,
                    first,
                    second,
                };
            }
            (first, second) = (above_first, above_second);
        }
        Relation::Apart
    }

    fn at_depth(&self, place: Place, depth: usize) -> Option<Place> {
        let below = self.positions[place.0].depth.checked_sub(depth)?;
        self.upwards(place).nth(below)
    }
}

#[cfg(test)]
mod tests {
    use super::{Ancestry, Relation};
    use crate::{measurement_elements, tests::element};
    use dui_core::source_model::Node;

    #[test]
    fn a_pair_is_nested_or_parts_at_the_first_shared_ancestor() {
        let leaf = |id: &str| Node::Element(element(id, "div", Vec::new()));
        let list = element("list", "div", vec![leaf("z"), leaf("a")]);
        let root = Node::Element(element(
            "root",
            "main",
            vec![Node::Element(list), leaf("m")],
        ));
        let index = measurement_elements(&root, None, None, None);
        let ancestry = Ancestry::of(&index.elements, |id| id == "a");
        let place = |id| ancestry.place(id).expect("an element of the document");
        let relation = |first, second| ancestry.relation(place(first), place(second));
        assert_eq!(relation("root", "a"), Relation::Nested);
        assert_eq!(relation("a", "list"), Relation::Nested);
        assert_eq!(relation("z", "z"), Relation::Nested);
        assert_eq!(
            relation("a", "m"),
            Relation::Fork {
                parent: place("root"),
                first: place("list"),
                second: place("m"),
            }
        );
        assert_eq!(
            relation("z", "a"),
            Relation::Fork {
                parent: place("list"),
                first: place("z"),
                second: place("a"),
            }
        );
        assert!(ancestry.holds(place("list"), place("a")));
        assert!(!ancestry.holds(place("a"), place("list")));
        assert!(!ancestry.holds(place("m"), place("a")));
        assert!(ancestry.is_out_of_flow(place("a")) && !ancestry.is_out_of_flow(place("z")));
        assert_eq!(ancestry.place("absent"), None);
    }
}
