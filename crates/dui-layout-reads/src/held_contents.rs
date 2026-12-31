//! Finds the scroll containers that keep what is not known of their contents to themselves.

use super::{ancestry::Place, context::Context, elements::horizontal_axis};
use dui_core::source_model as sm;

impl Context<'_> {
    /// Whether `unknown` is in a scroll container that `read` is not in, and nothing outside that
    /// container depends on what is in it. The container itself is not such a read: how far it
    /// scrolls follows its contents.
    pub(super) fn held_away_from(&self, unknown: Place, read: Place) -> bool {
        let ancestry = self.ancestry();
        let holder = self.holders.borrow().get(ancestry.id(unknown)).copied();
        let holder = holder.unwrap_or_else(|| {
            let found = ancestry
                .upwards(unknown)
                .skip(1)
                .find(|place| self.holds_contents(ancestry.id(*place)));
            self.holders
                .borrow_mut()
                .insert(ancestry.id(unknown).to_owned(), found);
            found
        });
        holder.is_some_and(|holder| !ancestry.holds(holder, read))
    }

    /// The layout proves that the border box of the scroll container does not count its contents.
    /// What is left are the ways around its edges: a positioned box that a box further out
    /// contains, and a baseline that a box further out aligns.
    fn holds_contents(&self, id: &str) -> bool {
        self.fact(id)
            .is_some_and(|fact| fact.scroller_holds_contents)
            && horizontal_axis(&self.elements, id)
            && self.keeps_positioned_boxes(id)
            && self.baseline_is_not_used(id)
    }

    fn keeps_positioned_boxes(&self, id: &str) -> bool {
        let mut pending: Vec<(&str, bool)> = vec![(id, false)];
        while let Some((current, contained)) = pending.pop() {
            if self.containing_block_role_unknown(current)
                || current != id && !self.stays_inside(current, contained)
            {
                return false;
            }
            let contained = contained || self.position(current) != "static";
            let children = self.children.get(current).into_iter().flatten();
            pending.extend(children.map(|child| (child.as_str(), contained)));
        }
        true
    }

    /// `contained` says whether a box around it, no further out than the scroll container, is
    /// positioned.
    fn stays_inside(&self, id: &str, contained: bool) -> bool {
        let position_modeled = self.elements.get(id).is_some_and(|entry| {
            !entry
                .element
                .unmodeled_style
                .iter()
                .any(|style| matches!(style.css_property.as_str(), "position" | "all"))
        });
        position_modeled
            && match self.position(id) {
                "static" | "relative" | "sticky" => true,
                "absolute" => contained,
                _ => false,
            }
    }

    fn baseline_is_not_used(&self, id: &str) -> bool {
        use sm::StyleProperty as P;
        let by_baseline = |id: &str, property| {
            self.style_keyword(id, property)
                .is_some_and(|value| value.contains("baseline"))
        };
        let mut item = id;
        while self.in_flow(item)
            && let Some(container) = self
                .elements
                .get(item)
                .and_then(|entry| entry.parent.as_deref())
        {
            let aligned = match self.display_value(container) {
                Some("flex" | "inline-flex" | "grid" | "inline-grid") => {
                    by_baseline(item, P::AlignSelf)
                        || by_baseline(item, P::JustifySelf)
                        || by_baseline(container, P::AlignItems)
                        || by_baseline(container, P::JustifyItems)
                }
                _ => !matches!(
                    self.display_value(item),
                    Some("block" | "flow-root" | "list-item" | "flex" | "grid")
                ),
            };
            if aligned {
                return false;
            }
            item = container;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        proof::Taint,
        tests::{dependency_context, element, fact, keyword_style},
    };
    use dui_core::source_model::{Node::Element, StyleProperty as P};
    use dui_layout::LayoutFacts;

    /// Whether an unknown box in a scroll container changes what is beside the container, the
    /// container itself and what is in it.
    fn reaches(held: bool, badge: &str, scroller: &str, align: &str) -> [bool; 3] {
        let mut holder = element(
            "scroller",
            "div",
            vec![
                Element(element("message", "p", vec![])),
                Element(element("badge", "span", vec![])),
            ],
        );
        keyword_style(&mut holder, P::Position, "position", scroller);
        let mut row = element(
            "row",
            "div",
            vec![Element(holder), Element(element("beside", "div", vec![]))],
        );
        keyword_style(&mut row, P::AlignItems, "align-items", align);
        let root = Element(element("root", "main", vec![Element(row)]));
        let mut facts = LayoutFacts::new();
        for (id, display) in [
            ("root", "block"),
            ("row", "flex"),
            ("scroller", "block"),
            ("beside", "block"),
            ("message", "block"),
            ("badge", "block"),
        ] {
            let mut fact = fact(display);
            fact.scroller_holds_contents = held && id == "scroller";
            fact.position = match id {
                "scroller" => Some(scroller.to_owned()),
                "badge" => Some(badge.to_owned()),
                _ => None,
            };
            facts.insert(id.to_owned(), fact);
        }
        let context = dependency_context(&root, &facts);
        ["beside", "scroller", "badge"]
            .map(|read| context.unknown_affects_read("message", read, Taint::LayoutScope))
    }

    #[test]
    fn what_scrolls_in_a_box_of_its_own_size_changes_nothing_outside() {
        assert_eq!(
            reaches(true, "static", "static", "stretch"),
            [false, true, true]
        );
        assert_eq!(
            reaches(true, "absolute", "relative", "stretch")[..2],
            [false, true]
        );
        // The size follows the contents, a label leaves the box, or a baseline is aligned.
        for (held, badge, scroller, align) in [
            (false, "static", "static", "stretch"),
            (true, "absolute", "static", "stretch"),
            (true, "fixed", "relative", "stretch"),
            (true, "static", "static", "baseline"),
        ] {
            assert!(
                reaches(held, badge, scroller, align)[0],
                "{held} {badge} {scroller} {align}"
            );
        }
    }
}
