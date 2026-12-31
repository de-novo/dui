//! Decides which unknown boxes can change the box or the axis of a read.

use super::{
    ancestry::Relation,
    animation,
    context::Context,
    elements::horizontal_axis,
    proof::{ContainingBlock, DependencyAxis, Proof, Taint},
    style_values::{display_unresolved, float_value_is_none, style_value},
};
use dui_core::source_model as sm;

/// Two items of the same box.
struct ItemPair<'a> {
    parent: &'a str,
    unknown_item: &'a str,
    read_item: &'a str,
}

impl<'a> Context<'a> {
    pub(super) fn dependency_unknown(&self, id: &str) -> Option<String> {
        self.unknowns.iter().find_map(|(unknown, (reason, taint))| {
            self.unknown_affects_read(unknown, id, *taint)
                .then(|| reason.clone())
        })
    }

    /// The reason of another box than this one that can change it.
    pub(super) fn dependency_unknown_outside(&self, id: &str) -> Option<&str> {
        self.unknowns
            .iter()
            .find(|(unknown, (_, taint))| {
                unknown.as_str() != id && self.unknown_affects_read(unknown, id, *taint)
            })
            .map(|(_, (reason, _))| reason.as_str())
    }

    fn block_level(display: &str) -> bool {
        matches!(
            display,
            "block" | "flow-root" | "list-item" | "table" | "flex" | "grid" | "table-caption"
        )
    }

    fn flex_grid(display: &str) -> bool {
        matches!(display, "flex" | "inline-flex" | "grid" | "inline-grid")
    }

    fn table_context(display: &str) -> bool {
        display.starts_with("table") || display == "inline-table"
    }

    pub(super) fn in_flow(&self, id: &str) -> bool {
        !matches!(self.position(id), "absolute" | "fixed")
    }

    /// Whether a `float` declaration may participate in layout. Floats do not apply to
    /// absolutely positioned boxes or flex/grid items (CSS 2.1 §9.5, Flexbox §3, Grid §4),
    /// and `none` creates no float. Other values stay conservative because a float can
    /// shorten line boxes beside it and therefore is not ordered like a normal block box.
    pub(super) fn may_float(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        let modeled = match self.style_keyword(id, sm::StyleProperty::Float) {
            Some(value) => !value.eq_ignore_ascii_case("none"),
            None => self
                .fact(id)
                .and_then(|fact| fact.float.as_deref())
                .is_some(),
        };
        let unresolved = self.boxes.get(id).is_some_and(|node| {
            node.unresolved.iter().any(|reason| {
                dui_layout::unresolved_entry_property(reason) == Some(sm::StyleProperty::Float)
            })
        });
        let unmodeled = entry.element.unmodeled_style.iter().any(|unmodeled| {
            unmodeled.css_property == "float" && !float_value_is_none(&unmodeled.text)
        });
        (modeled || unresolved || unmodeled) && !self.float_inapplicable(id)
    }

    fn flattened_contents(&self, id: &str) -> bool {
        self.fact(id).is_none()
            && !self.boxes.contains_key(id)
            && self.style_keyword(id, sm::StyleProperty::Display) == Some("contents")
    }

    // A display:contents node contributes no box. Its DOM children may be
    // items of a flex/grid grandparent, or blocks next to an outside sibling.
    // Follow only wrappers that the engine actually removed, then check the
    // two branches against the order in that same layout tree.
    fn flattened_block_order(
        &self,
        parent: &str,
        read_chain: &[String],
        unknown_chain: &[String],
    ) -> Option<bool> {
        use sm::StyleProperty as P;
        let mut container = parent;
        while self.flattened_contents(container) {
            container = self.elements.get(container)?.parent.as_deref()?;
        }
        let node = self.boxes.get(container)?;
        if !matches!(self.display(container), Some("block" | "flow-root"))
            || !horizontal_axis(&self.elements, container)
            || display_unresolved(Some(node))
            || [P::ColumnCount, P::ColumnWidth]
                .into_iter()
                .any(|p| style_value(self.elements[container].element, p).is_some())
        {
            return None;
        }
        let index = |chain: &[String]| {
            let end = chain.iter().position(|id| id == container)?;
            let item = chain[..end]
                .iter()
                .rev()
                .find(|id| !self.flattened_contents(id))?;
            if self.box_parents.get(item)?.as_str() != container
                || !self.display(item).is_some_and(Self::block_level)
                || display_unresolved(self.boxes.get(item).copied())
                || !self.in_flow(item)
                || self.may_float(item)
            {
                return None;
            }
            node.children.iter().position(|child| child.id == *item)
        };
        Some(index(read_chain)? < index(unknown_chain)?)
    }

    /// Whether an unknown box in the `unknown_item` subtree can affect the `read_item`
    /// subtree when the two are sibling children of `parent`. Block flow is ordered: a
    /// later in-flow block sibling cannot move an earlier one (CSS 2.1 §9.4.1 and §10).
    /// Flex and grid items are interdependent in both directions through the container's
    /// sizing and distribution algorithms (Flexbox §9, Grid §11/§12). Inline, table,
    /// out-of-flow and unknown cases stay conservative.
    fn sibling_dependency(&self, parent: &str, unknown_item: &str, read_item: &str) -> bool {
        let Some(parent_display) = self.display_value(parent) else {
            return true;
        };
        if Self::flex_grid(parent_display) {
            return true;
        }
        if Self::table_context(parent_display) {
            return true;
        }
        let Some(unknown_display) = self.display_value(unknown_item) else {
            return true;
        };
        let Some(read_display) = self.display_value(read_item) else {
            return true;
        };
        if Self::block_level(unknown_display)
            && Self::block_level(read_display)
            && self.in_flow(unknown_item)
            && self.in_flow(read_item)
            && !self.may_float(unknown_item)
            && !self.may_float(read_item)
        {
            let siblings = self.children.get(parent).map_or(&[][..], Vec::as_slice);
            let unknown_index = siblings.iter().position(|id| id == unknown_item);
            let read_index = siblings.iter().position(|id| id == read_item);
            return unknown_index
                .zip(read_index)
                .is_none_or(|(unknown_index, read_index)| unknown_index < read_index);
        }
        !self.inline_leaves_block(parent, unknown_item, read_item, false)
    }

    /// Inline-size-only sibling dependency. Flex, grid, and table formatting mix
    /// sibling contributions along the inline axis, so they stay dependent. In
    /// normal block flow, in-flow non-floating block-level siblings size their
    /// inline axis from the containing block alone: the dependency an earlier
    /// sibling imposes on a later one is strictly vertical and never reaches an
    /// inline size. Anything else — floats, inline-level or out-of-flow items —
    /// stays conservative.
    fn sibling_inline_size_dependency(
        &self,
        parent: &str,
        unknown_item: &str,
        read_item: &str,
    ) -> bool {
        let Some(parent_display) = self.display_value(parent) else {
            return true;
        };
        if Self::flex_grid(parent_display) || Self::table_context(parent_display) {
            return true;
        }
        let Some(unknown_display) = self.display_value(unknown_item) else {
            return true;
        };
        let Some(read_display) = self.display_value(read_item) else {
            return true;
        };
        let both_blocks = Self::block_level(unknown_display)
            && Self::block_level(read_display)
            && self.in_flow(unknown_item)
            && self.in_flow(read_item)
            && !self.may_float(unknown_item)
            && !self.may_float(read_item);
        !both_blocks && !self.inline_leaves_block(parent, unknown_item, read_item, true)
    }

    /// Layout dependency test. After isolating fixed scroll viewports in collect_unknowns,
    /// remaining ancestors and descendants stay dependent: the
    /// containing-block chain sizes and positions descendants, and content can size an
    /// auto-sized ancestor. Outside that chain, block-flow dependencies follow sibling
    /// order at every ancestor level; flex/grid/table/inline formatting contexts stay
    /// conservative. Absolutely positioned boxes do not move boxes outside their own
    /// subtree (their static-position dependencies still apply when they are the read,
    /// because dependency direction is evaluated towards that read).
    pub(super) fn unknown_affects_read(&self, unknown: &str, read: &str, taint: Taint) -> bool {
        if self.held_apart(unknown, read) {
            return false;
        }
        self.unknown_affects_size(unknown, read, taint)
            || !matches!(taint, Taint::None | Taint::Subtree | Taint::OwnWidth)
                && self.unknown_shifts(unknown, read)
    }

    fn held_apart(&self, unknown: &str, read: &str) -> bool {
        let ancestry = self.ancestry();
        ancestry
            .place(unknown)
            .zip(ancestry.place(read))
            .is_some_and(|(unknown, read)| self.held_away_from(unknown, read))
    }

    /// The same without what only moves the read together with everything around it.
    pub(super) fn unknown_affects_size(&self, unknown: &str, read: &str, taint: Taint) -> bool {
        self.unknown_affects_read_axis(unknown, read, taint, DependencyAxis::Full)
    }

    /// Whether `read` moves or gets another width because the size of `unknown` moves or widens
    /// a box around both.
    fn unknown_shifts(&self, unknown: &str, read: &str) -> bool {
        let ancestry = self.ancestry();
        let (Some(unknown_place), Some(place)) = (ancestry.place(unknown), ancestry.place(read))
        else {
            return false;
        };
        // A box out of the flow with a definite inset on each axis starts at its containing
        // block, which can be further out than what moves.
        let apart = ancestry
            .upwards(place)
            .take_while(|item| !ancestry.holds(*item, unknown_place));
        for item in apart.filter(|item| ancestry.is_out_of_flow(*item)) {
            match self.out_of_flow_containing_block(ancestry.id(item)) {
                Some(ContainingBlock::Viewport) => return false,
                Some(ContainingBlock::Element(block)) => {
                    return self.unknown_shifts(unknown, &block);
                }
                None => {}
            }
        }
        self.shifted_by(unknown, read, place)
    }

    pub(super) fn unknown_affects_read_axis(
        &self,
        unknown: &str,
        read: &str,
        taint: Taint,
        axis: DependencyAxis,
    ) -> bool {
        if unknown == read {
            return true;
        }
        let ancestry = self.ancestry();
        let (Some(unknown_place), Some(read_place)) =
            (ancestry.place(unknown), ancestry.place(read))
        else {
            return false;
        };
        if self.held_away_from(unknown_place, read_place) {
            return false;
        }
        if matches!(taint, Taint::Subtree | Taint::OwnWidth) {
            return ancestry.holds(unknown_place, read_place);
        }
        if let Some(root) = ancestry
            .upwards(unknown_place)
            .find(|place| ancestry.is_out_of_flow(*place))
            && !ancestry.holds(root, read_place)
        {
            return false;
        }
        let fork = match ancestry.relation(unknown_place, read_place) {
            Relation::Nested => return true,
            Relation::Fork {
                parent,
                first,
                second,
            } => Some((parent, first, second)),
            Relation::Apart => None,
        };
        // The unknown lies outside each of these. One that is out of flow with a definite inset
        // on each axis is moved and sized by nothing but its containing block.
        for item in ancestry.upwards(read_place) {
            if ancestry.is_out_of_flow(item) {
                match self.out_of_flow_containing_block(ancestry.id(item)) {
                    Some(ContainingBlock::Viewport) => return false,
                    Some(ContainingBlock::Element(block)) => {
                        return self.unknown_affects_read_axis(unknown, &block, taint, axis);
                    }
                    None => {}
                }
            }
            if fork.is_some_and(|(_, _, read_item)| read_item == item) {
                break;
            }
        }
        // Only where the two part can the one move the other: further in they have no box in
        // common, and further out they are in the same item.
        fork.is_some_and(|(parent, unknown_item, read_item)| {
            let pair = ItemPair {
                parent: ancestry.id(parent),
                unknown_item: ancestry.id(unknown_item),
                read_item: ancestry.id(read_item),
            };
            self.item_affects_item(&pair, unknown, read, taint, axis)
        })
    }

    /// Whether `unknown` in the one item of a box can affect `read` in the other.
    fn item_affects_item(
        &self,
        pair: &ItemPair<'_>,
        unknown: &str,
        read: &str,
        taint: Taint,
        axis: DependencyAxis,
    ) -> bool {
        let ItemPair {
            parent,
            unknown_item,
            read_item,
        } = *pair;
        if [parent, unknown_item, read_item]
            .into_iter()
            .any(|item| self.flattened_contents(item))
        {
            return self.flattened_block_order(parent, &self.chain(read), &self.chain(unknown))
                != Some(true);
        }
        // Only skip the edge between distinct items. An unknown on
        // either item itself, the grid or a shared ancestor still counts.
        if taint == Taint::LayoutScope
            && unknown_item != unknown
            && (self.independent_grids.contains(parent)
                || self.fixed_row_in_column(parent, unknown_item, unknown))
        {
            return false;
        }
        if taint == Taint::InlineContainment
            && self.independent_panel_width(parent, unknown_item, unknown, read_item)
        {
            return false;
        }
        if unknown_item != unknown && self.later_flow_row(parent, unknown_item, read_item) {
            return false;
        }
        if unknown_item != unknown && self.stands_in_fixed_cell(parent, read_item) {
            return false;
        }
        match axis {
            DependencyAxis::Full => self.sibling_dependency(parent, unknown_item, read_item),
            DependencyAxis::InlineSize => {
                self.sibling_inline_size_dependency(parent, unknown_item, read_item)
            }
        }
    }

    /// Record every element with an own unknown. Proof evaluation then tests the
    /// formatting-context dependency of each read rather than tainting the document root.
    pub(super) fn collect_unknowns(&mut self) {
        let ids = self.elements.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            let local = self.local_proof(&id);
            let transform_animation = self
                .animation_effects
                .get(&id)
                .copied()
                .unwrap_or(animation::AnimationLayoutEffect::Inert)
                == animation::AnimationLayoutEffect::Transform
                && matches!(local.proof, Proof::Proven | Proof::Unproven(_))
                && self.boxes.contains_key(&id);
            let reason = match local.proof {
                Proof::Unproven(reason) => Some(reason),
                Proof::NoBox => Some("display: contents children are not laid out".to_owned()),
                Proof::Hidden | Proof::Proven => None,
            };
            if let Some(reason) = reason
                && !matches!(local.taints, Taint::None | Taint::ScrollContents)
            {
                self.unknowns
                    .entry(id.clone())
                    .or_insert((reason, local.taints));
            }
            if transform_animation {
                self.unknowns.entry(id).or_insert((
                    "CSS animation transform keyframes make the visual rectangle unproven"
                        .to_owned(),
                    Taint::Subtree,
                ));
            }
        }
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

    #[test]
    fn modeled_float_keeps_later_sibling_dependency_conservative() {
        let facts = LayoutFacts::new();
        let mut second = element("second", "div", Vec::new());
        keyword_style(&mut second, sm::StyleProperty::Float, "float", "left");
        let root = sm::Node::Element(element(
            "root",
            "main",
            vec![
                sm::Node::Element(element("first", "div", Vec::new())),
                sm::Node::Element(second),
            ],
        ));
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("second", "first", Taint::LayoutScope));

        let mut second = element("second", "div", Vec::new());
        keyword_style(&mut second, sm::StyleProperty::Float, "float", "none");
        let root = sm::Node::Element(element(
            "root",
            "main",
            vec![
                sm::Node::Element(element("first", "div", Vec::new())),
                sm::Node::Element(second),
            ],
        ));
        let context = dependency_context(&root, &facts);
        assert!(!context.unknown_affects_read("second", "first", Taint::LayoutScope));
    }

    #[test]
    fn block_dependency_is_ordered_and_flex_dependency_is_not() {
        let facts = LayoutFacts::new();
        let root = sm::Node::Element(element(
            "root",
            "main",
            vec![
                sm::Node::Element(element("first", "div", Vec::new())),
                sm::Node::Element(element("second", "div", Vec::new())),
            ],
        ));
        let context = dependency_context(&root, &facts);
        assert!(!context.unknown_affects_read("second", "first", Taint::LayoutScope));
        assert!(context.unknown_affects_read("first", "second", Taint::LayoutScope));

        let mut flex = element(
            "flex",
            "div",
            vec![
                sm::Node::Element(element("first", "div", Vec::new())),
                sm::Node::Element(element("second", "div", Vec::new())),
            ],
        );
        display(&mut flex, "flex");
        let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(flex)]));
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("second", "first", Taint::LayoutScope));
    }

    #[test]
    fn only_proven_full_width_flex_lines_isolate_a_later_descendant() {
        use sm::{LengthUnit::Percent, StyleProperty as P};
        for (wrap, constraint, dependent) in [
            ("wrap", "", false),
            ("nowrap", "", true),
            ("wrap-reverse", "", true),
            ("wrap", "order", true),
            ("wrap", "height", true),
            ("wrap", "cap", true),
            ("wrap", "margin", true),
            ("wrap", "basis", true),
            ("wrap", "partial", true),
        ] {
            let mut first = element("first", "section", vec![]);
            let mut later = element(
                "later",
                "section",
                vec![sm::Node::Element(element("unknown", "div", vec![]))],
            );
            for item in [&mut first, &mut later] {
                let width = if constraint == "partial" { 50.0 } else { 100.0 };
                length_style(item, P::Width, "width", width, Percent);
            }
            match constraint {
                "order" => {
                    keyword_style(&mut later, P::Order, "order", "1");
                    later.style.last_mut().expect("order").value =
                        sm::StyleValue::Number { value: 1.0 };
                }
                "cap" => px_style(&mut later, P::MaxWidth, 100.0),
                "margin" => px_style(&mut later, P::MarginStart, -40.0),
                "basis" => px_style(&mut later, P::FlexBasis, 0.0),
                _ => {}
            }
            let mut row = element(
                "row",
                "main",
                vec![sm::Node::Element(first), sm::Node::Element(later)],
            );
            display(&mut row, "flex");
            keyword_style(&mut row, P::Wrap, "flex-wrap", wrap);
            if constraint == "height" {
                px_style(&mut row, P::Height, 320.0);
            }
            let root = sm::Node::Element(element("root", "html", vec![sm::Node::Element(row)]));
            let mut facts = LayoutFacts::new();
            for id in ["root", "row", "first", "later", "unknown"] {
                facts.insert(
                    id.to_owned(),
                    fact(if id == "row" { "flex" } else { "block" }),
                );
            }
            let children = vec![
                test_box("first", "section", 0.0, 0.0, 320.0, 64.0, vec![]),
                test_box("later", "section", 0.0, 64.0, 320.0, 64.0, vec![]),
            ];
            let row_box = test_box("row", "main", 0.0, 0.0, 320.0, 128.0, children);
            let tree = test_box("root", "html", 0.0, 0.0, 320.0, 128.0, vec![row_box]);
            let mut ctx = dependency_context(&root, &facts);
            collect_boxes(&tree, None, &mut ctx.boxes, &mut ctx.box_parents);
            ctx.collect_unknowns();
            ctx.unknowns.insert(
                "unknown".into(),
                ("unresolved descendant".into(), Taint::LayoutScope),
            );
            ctx.flow_rows = ctx.ordered_flow_rows();
            assert_eq!(
                ctx.unknown_affects_read("unknown", "first", Taint::LayoutScope),
                dependent,
                "{wrap} {constraint}"
            );
            assert!(ctx.unknown_affects_read("unknown", "later", Taint::LayoutScope));
            assert!(ctx.unknown_affects_read("later", "first", Taint::LayoutScope));
            assert!(ctx.unknown_affects_read("first", "unknown", Taint::LayoutScope));
        }
    }

    #[test]
    fn only_clipped_columns_with_fixed_rows_isolate_a_control() {
        use sm::{Node::Element, StyleProperty as P};
        for gap in [
            "none",
            "auto-height",
            "auto-basis",
            "overflow",
            "wrap",
            "baseline",
            "min-height",
        ] {
            let mut row = element(
                "row",
                "div",
                vec![Element(element("control", "div", vec![]))],
            );
            display(&mut row, "flex");
            if gap != "auto-height" {
                px_style(&mut row, P::Height, 60.);
            }
            if gap == "min-height" {
                keyword_style(&mut row, P::MinHeight, "min-height", "min-content");
            }
            let header = element("header", "header", vec![Element(row)]);
            let mut panel = element(
                "panel",
                "div",
                vec![Element(header), Element(element("main", "main", vec![]))],
            );
            display(&mut panel, "flex");
            keyword_style(&mut panel, P::Direction, "flex-direction", "column");
            if gap != "auto-basis" {
                length_style(
                    &mut panel,
                    P::FlexBasis,
                    "flex-basis",
                    0.,
                    sm::LengthUnit::Percent,
                );
            }
            if gap == "wrap" {
                keyword_style(&mut panel, P::Wrap, "flex-wrap", "wrap");
            }
            if gap == "baseline" {
                keyword_style(&mut panel, P::AlignItems, "align-items", "baseline");
            }
            let mut root = element("root", "html", vec![Element(panel)]);
            display(&mut root, "flex");
            let root = Element(root);
            let mut facts = LayoutFacts::new();
            for id in ["root", "panel", "row", "header", "control", "main"] {
                let mut item = fact(if matches!(id, "root" | "panel" | "row") {
                    "flex"
                } else {
                    "block"
                });
                if id == "panel" && gap != "overflow" {
                    item.overflow_x = Some("hidden".into());
                    item.overflow_y = Some("hidden".into());
                }
                facts.insert(id.into(), item);
            }
            let control = test_box("control", "div", 0., 0., 100., 28., vec![]);
            let row = test_box("row", "div", 0., 0., 300., 60., vec![control]);
            let header = test_box("header", "header", 0., 0., 300., 60., vec![row]);
            let main = test_box("main", "main", 0., 60., 300., 100., vec![]);
            let panel = test_box("panel", "div", 0., 0., 300., 160., vec![header, main]);
            let tree = test_box("root", "html", 0., 0., 300., 160., vec![panel]);
            let mut ctx = dependency_context(&root, &facts);
            collect_boxes(&tree, None, &mut ctx.boxes, &mut ctx.box_parents);
            ctx.collect_unknowns();
            assert_eq!(
                ctx.unknown_affects_read("control", "main", Taint::LayoutScope),
                gap != "none",
                "{gap}"
            );
            assert!(ctx.unknown_affects_read("row", "main", Taint::LayoutScope));
            assert!(ctx.unknown_affects_read("control", "header", Taint::LayoutScope));
        }
    }
}
