//! The items of a grid whose size and place no other item can change.
//!
//! Such an item stands at the start of the first row, in columns that are as wide as they say
//! (CSS Grid §7.2 and §11). The contents of another item can widen a later column or make the
//! row higher. Neither reaches it.

use super::{
    context::Context,
    elements::horizontal_axis,
    grid::{auto_placed_span, fixed, percentage},
    proof::Proof,
    style_values::{keyword_is_auto, style_value},
};
use dui_core::source_model as sm;
use sm::{LengthUnit, StyleProperty as P, StyleValue as V};

/// Tracks or an item that begin where their room begins, however much of it is left.
fn begins_at_the_start(value: Option<&V>) -> bool {
    match value {
        None => true,
        Some(V::Keyword { value }) => matches!(value.as_str(), "normal" | "stretch" | "start"),
        Some(_) => false,
    }
}

impl Context<'_> {
    /// Whether the contents of the other items of `grid` leave the box of `item` as it is.
    pub(super) fn stands_in_fixed_cell(&self, grid: &str, item: &str) -> bool {
        self.first_row_columns_are_fixed(grid, item)
            && self.has_its_own_height(grid, item)
            && !self.may_stick(item)
    }

    fn is_proven(&self, id: &str) -> bool {
        self.local_proofs
            .get(id)
            .is_some_and(|local| local.proof == Proof::Proven)
    }

    /// Whether `item` is in the first row, and its columns and all before them have a fixed width.
    fn first_row_columns_are_fixed(&self, grid: &str, item: &str) -> bool {
        let owner = self.elements[grid].element;
        let style = |property| style_value(owner, property);
        if self.display(grid) != Some("grid")
            || !self.is_proven(grid)
            || !horizontal_axis(&self.elements, grid)
            || !matches!(
                self.style_keyword(grid, P::WritingDirection),
                None | Some("ltr")
            )
            || !begins_at_the_start(style(P::JustifyContent))
            || !begins_at_the_start(style(P::AlignContent))
            || [
                P::GridAutoFlow,
                P::GridAutoColumns,
                P::GridAutoRows,
                P::GridTemplateRows,
                P::GridTemplateAreas,
                P::GridColumnMinimum,
            ]
            .into_iter()
            .any(|property| style(property).is_some())
        {
            return false;
        }
        let Some(V::Tracks { tracks }) = style(P::GridTemplateColumns) else {
            return false;
        };
        let mut before = 0;
        for child in &owner.children {
            if self.no_anonymous_item(grid, child) {
                continue;
            }
            let sm::Node::Element(other) = child else {
                return false;
            };
            if (self.local_proofs.get(&other.id)).is_some_and(|p| p.proof == Proof::Hidden) {
                continue;
            }
            // An item that names a row or a column can take the place of another one.
            let is_placed_in_order = self.is_proven(&other.id)
                && self.in_flow(&other.id)
                && self.box_parents.get(&other.id).map(String::as_str) == Some(grid)
                && [P::Order, P::GridRowStart, P::GridRowEnd, P::GridRowSpan]
                    .into_iter()
                    .all(|property| style_value(other, property).is_none());
            let Some(span) = auto_placed_span(other, tracks.len()).filter(|_| is_placed_in_order)
            else {
                return false;
            };
            if other.id == item {
                let end = before + span;
                return end <= tracks.len() && tracks[..end].iter().all(fixed);
            }
            before += span;
            if before >= tracks.len() {
                return false;
            }
        }
        false
    }

    /// Whether the height of the row neither moves the item nor gives it a height.
    fn has_its_own_height(&self, grid: &str, item: &str) -> bool {
        let style = |property| style_value(self.elements[item].element, property);
        let own = style(P::AlignSelf).filter(|value| !keyword_is_auto(Some(value)));
        let align = own.or_else(|| style_value(self.elements[grid].element, P::AlignItems));
        matches!(align, Some(V::Keyword { value }) if value == "start")
            && ![P::Height, P::MinHeight, P::MaxHeight]
                .into_iter()
                .any(|property| percentage(style(property)))
            && [P::MarginTop, P::MarginBottom]
                .into_iter()
                .all(|margin| style(margin).is_none() || !keyword_is_auto(style(margin)))
    }

    /// Whether the item can be held at an edge of the window. How far it goes then depends on
    /// the height of its row.
    fn may_stick(&self, item: &str) -> bool {
        if self.position(item) != "sticky" {
            return false;
        }
        let style = |property| style_value(self.elements[item].element, property);
        let is_below = match (style(P::Top), self.boxes.get(item)) {
            (None, Some(_)) => true,
            (
                Some(V::Length {
                    unit: LengthUnit::Px,
                    value,
                }),
                Some(node),
            ) => node.y > *value,
            _ => false,
        };
        let has_another_edge = [P::Bottom, P::Left, P::Right]
            .into_iter()
            .any(|edge| !keyword_is_auto(style(edge)));
        !is_below || has_another_edge || self.inside_scrollport(item)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        indexing::collect_boxes,
        proof::Taint,
        tests::{
            dependency_context, display, element, fact, keyword_style, length_style, px_style,
            test_box,
        },
    };
    use dui_core::source_model as sm;
    use dui_layout::LayoutFacts;
    use sm::{Node::Element, StyleProperty as P, StyleValue as V};

    fn set(element: &mut sm::Element, property: P, value: V) {
        px_style(element, property, 0.0);
        element.style.last_mut().expect("a declaration").value = value;
    }

    /// A menu beside a panel with an unknown box, as on a page of settings. Whether the unknown
    /// box can change the menu, a link in it and the panel.
    fn affected(change: &str) -> [bool; 3] {
        let mut menu = element(
            "menu",
            "nav",
            vec![Element(element("link", "a", Vec::new()))],
        );
        let mut panel = element(
            "panel",
            "div",
            vec![Element(element("unknown", "textarea", Vec::new()))],
        );
        match change {
            "stretched menu" => keyword_style(&mut menu, P::AlignSelf, "align-self", "stretch"),
            "centered menu" => keyword_style(&mut menu, P::AlignSelf, "align-self", "center"),
            "height of the row" => {
                length_style(
                    &mut menu,
                    P::Height,
                    "height",
                    100.0,
                    sm::LengthUnit::Percent,
                );
            }
            "menu at the end" => keyword_style(&mut menu, P::MarginTop, "margin-top", "auto"),
            "sticky" | "held at the top" => {
                keyword_style(&mut menu, P::Position, "position", "sticky");
                px_style(
                    &mut menu,
                    P::Top,
                    if change == "sticky" { 10.0 } else { 80.0 },
                );
            }
            "order" => set(&mut panel, P::Order, V::Number { value: -1.0 }),
            "named row" => set(&mut panel, P::GridRowStart, V::Number { value: 1.0 }),
            _ => {}
        }
        let mut items = vec![Element(menu), Element(panel)];
        if change == "menu after the panel" {
            items.reverse();
        }
        let mut grid = element("grid", "div", items);
        display(&mut grid, "grid");
        if change != "row of one height" {
            keyword_style(&mut grid, P::AlignItems, "align-items", "start");
        }
        if change == "centered rows" {
            keyword_style(&mut grid, P::AlignContent, "align-content", "center");
        }
        let wide = serde_json::json!({"fr": 1});
        let narrow = serde_json::json!({"unit": "rem", "value": 13});
        let tracks = match change {
            "column by its contents" => serde_json::json!(["auto", wide]),
            "one column" => serde_json::json!([narrow]),
            "equal columns" => serde_json::json!([wide, wide]),
            _ => serde_json::json!([narrow, wide]),
        };
        let tracks =
            serde_json::from_value(serde_json::json!({"kind": "tracks", "tracks": tracks}));
        set(&mut grid, P::GridTemplateColumns, tracks.expect("tracks"));
        let root = Element(element("root", "html", vec![Element(grid)]));
        let mut facts = LayoutFacts::new();
        for id in ["root", "grid", "menu", "link", "panel", "unknown"] {
            let mut item = fact(if id == "grid" { "grid" } else { "block" });
            if id == "menu" && matches!(change, "sticky" | "held at the top") {
                item.position = Some("sticky".into());
            }
            facts.insert(id.to_owned(), item);
        }
        let link = test_box("link", "a", 0.0, 40.0, 208.0, 32.0, Vec::new());
        let unknown = test_box("unknown", "textarea", 208.0, 40.0, 600.0, 64.0, Vec::new());
        let menu = test_box("menu", "nav", 0.0, 40.0, 208.0, 32.0, vec![link]);
        let panel = test_box("panel", "div", 208.0, 40.0, 600.0, 64.0, vec![unknown]);
        let grid = test_box("grid", "div", 0.0, 40.0, 808.0, 64.0, vec![menu, panel]);
        let tree = test_box("root", "html", 0.0, 0.0, 808.0, 920.0, vec![grid]);
        let mut context = dependency_context(&root, &facts);
        collect_boxes(&tree, None, &mut context.boxes, &mut context.box_parents);
        context.collect_unknowns();
        ["menu", "link", "panel"]
            .map(|read| context.unknown_affects_read("unknown", read, Taint::LayoutScope))
    }

    #[test]
    fn an_unknown_box_leaves_a_menu_in_a_fixed_column_as_it_is() {
        for change in ["", "sticky"] {
            assert_eq!(affected(change), [false, false, true], "{change}");
        }
    }

    #[test]
    fn an_unknown_box_reaches_an_item_whose_place_or_size_follows_its_row_or_column() {
        for change in [
            "stretched menu",
            "centered menu",
            "height of the row",
            "menu at the end",
            "held at the top",
            "order",
            "named row",
            "menu after the panel",
            "row of one height",
            "centered rows",
            "column by its contents",
            "one column",
            "equal columns",
        ] {
            assert_eq!(affected(change), [true; 3], "{change}");
        }
    }
}
