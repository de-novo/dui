//! Finds the box that holds a positioned element.

use super::{
    context::Context,
    own_geometry::definite_independent_length,
    proof::ContainingBlock,
    style_values::{style_value, value_unresolved},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

impl<'a> Context<'a> {
    // CSS Transforms 2 §10 applies to all containing-block queries. A flat
    // back face cannot capture a fixed descendant or change its offset parent.
    fn property_may_contain_positioned(&self, id: &str, property: &str) -> bool {
        dui_css::property_effects::classify(property).contains_positioned
            && !(matches!(
                property,
                "backface-visibility" | "-webkit-backface-visibility"
            ) && self.flat_backface_context(id))
    }

    /// Whether a declaration that decides if this element contains positioned descendants
    /// (its `position`, or a property that makes it a containing block) is not known.
    pub(super) fn containing_block_role_unknown(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        entry.element.style.iter().any(|declaration| {
            matches!(
                declaration.property,
                sm::StyleProperty::Position
                    | sm::StyleProperty::Transform
                    | sm::StyleProperty::BackdropBlur
                    | sm::StyleProperty::Filter
                    | sm::StyleProperty::WillChange
                    | sm::StyleProperty::PerspectiveDistance
                    | sm::StyleProperty::TransformDepthMode
                    | sm::StyleProperty::Containment
                    | sm::StyleProperty::ContentVisibility
            ) && value_unresolved(&declaration.value)
        }) || entry.element.unresolved_style.iter().any(|unresolved| {
            let property = unresolved
                .text
                .split_once(':')
                .map_or("", |(property, _)| property.trim());
            property.is_empty()
                || property.eq_ignore_ascii_case("position")
                || self.property_may_contain_positioned(id, property)
        })
    }

    /// The containing block an absolutely or fixed positioned box is placed and sized
    /// against when no static position is involved: CSS 2.1 §10.3.7/§10.6.4 use the static
    /// position only for an axis whose two insets are both `auto`. With a definite inset on
    /// each axis, the box depends on its containing block and its own subtree alone.
    /// `None` when the box is not out of flow, an axis uses its static position, or an
    /// ancestor may be a containing block for a reason the model does not prove.
    pub(super) fn out_of_flow_containing_block(&self, id: &str) -> Option<ContainingBlock> {
        let position = self.position(id);
        if !matches!(position, "absolute" | "fixed") {
            return None;
        }
        let entry = self.elements.get(id)?;
        let inset = |property| definite_independent_length(style_value(entry.element, property));
        let horizontal = inset(sm::StyleProperty::Left) || inset(sm::StyleProperty::Right);
        let vertical = inset(sm::StyleProperty::Top) || inset(sm::StyleProperty::Bottom);
        if !horizontal || !vertical {
            return None;
        }
        let mut ancestor = entry.parent.clone();
        while let Some(current) = ancestor {
            if self.containing_block_role_unknown(&current) {
                return None;
            }
            // CSS 2.1 §10.1: an absolutely positioned box is contained by its nearest
            // positioned ancestor; a fixed one only by the viewport, unless an ancestor
            // contains positioned descendants by other means (a transform, a filter, ...).
            if position == "absolute" && self.position(&current) != "static" {
                return Some(ContainingBlock::Element(current));
            }
            if self.may_contain_positioned(&current) {
                return None;
            }
            ancestor = self
                .elements
                .get(&current)
                .and_then(|entry| entry.parent.clone());
        }
        Some(ContainingBlock::Viewport)
    }

    /// The element may be the containing block of positioned descendants for a reason the
    /// box tree does not show (a transform, a backdrop filter, or an unmodeled property the
    /// spec table cannot rule out), so it could be the `offsetParent` in Chrome.
    pub(super) fn may_contain_positioned(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return true;
        };
        // The causes the layout knows, from the same function it uses (will-change,
        // containment, ...). Each declaration counts alone, also a conditional one. The root
        // element's exception for filters is not taken: it only makes the answer careful.
        let holds = |declaration: &sm::StyleDeclaration| {
            let values = BTreeMap::from([(declaration.property, declaration.value.clone())]);
            let holds = dui_layout::containing_block::positioned_container(
                &values,
                &BTreeMap::new(),
                dui_layout::containing_block::HolderKind::Atomic,
            );
            holds.fixed || (holds.absolute && declaration.property != sm::StyleProperty::Position)
        };
        self.fact(id).is_none_or(|fact| fact.moved)
            || entry.element.style.iter().any(holds)
            || self
                .boxes
                .get(id)
                .is_some_and(|node| node.contains_positioned.fixed)
            || entry.element.style.iter().any(|declaration| {
                matches!(
                    declaration.property,
                    sm::StyleProperty::Transform
                        | sm::StyleProperty::BackdropBlur
                        | sm::StyleProperty::Filter
                )
            })
            || entry
                .element
                .unmodeled_style
                .iter()
                .any(|unmodeled| self.property_may_contain_positioned(id, &unmodeled.css_property))
    }
}

#[cfg(test)]
mod tests {
    use crate::layout_reads::{
        proof::Taint,
        tests::{dependency_context, display, element, fact, keyword_style, location, px_style},
    };
    use dui_core::source_model as sm;
    use dui_layout::{LayoutFacts, NodeLayoutFacts};

    fn positioned_fact(display: &str, position: &str) -> NodeLayoutFacts {
        NodeLayoutFacts {
            display: Some(display.to_owned()),
            position: Some(position.to_owned()),
            ..Default::default()
        }
    }

    /// `<shell flex>` holding a fixed `<panel>` (with a `<list>` inside) and a later
    /// `<content>` whose geometry is unknown, as in an app shell with a fixed side panel.
    fn fixed_panel_document(
        insets: &[sm::StyleProperty],
        shell_transform: bool,
    ) -> (sm::Node, LayoutFacts) {
        let mut panel = element(
            "panel",
            "aside",
            vec![sm::Node::Element(element("list", "div", Vec::new()))],
        );
        for inset in insets {
            px_style(&mut panel, *inset, 0.0);
        }
        let mut shell = element(
            "shell",
            "div",
            vec![
                sm::Node::Element(panel),
                sm::Node::Element(element("content", "div", Vec::new())),
            ],
        );
        display(&mut shell, "flex");
        if shell_transform {
            keyword_style(
                &mut shell,
                sm::StyleProperty::Transform,
                "transform",
                "scale(1)",
            );
        }
        let root = sm::Node::Element(element("root", "body", vec![sm::Node::Element(shell)]));
        let mut facts = LayoutFacts::new();
        for (id, display) in [
            ("root", "block"),
            ("shell", "flex"),
            ("list", "block"),
            ("content", "block"),
        ] {
            facts.insert(id.to_owned(), fact(display));
        }
        facts.insert("panel".to_owned(), positioned_fact("flex", "fixed"));
        (root, facts)
    }

    #[test]
    fn fixed_box_with_definite_insets_depends_only_on_the_viewport() {
        use sm::StyleProperty::{Bottom, Left, Top};
        let (root, facts) = fixed_panel_document(&[Top, Bottom, Left], false);
        let context = dependency_context(&root, &facts);
        assert!(!context.unknown_affects_read("content", "panel", Taint::LayoutScope));
        assert!(!context.unknown_affects_read("content", "list", Taint::LayoutScope));
        // The panel still sizes its own content; being out of flow, it moves nothing else.
        assert!(context.unknown_affects_read("panel", "list", Taint::LayoutScope));
        assert!(!context.unknown_affects_read("panel", "content", Taint::LayoutScope));

        // An axis without a definite inset uses the static position, which in-flow
        // siblings can move.
        let (root, facts) = fixed_panel_document(&[Top, Bottom], false);
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("content", "list", Taint::LayoutScope));

        // A transformed ancestor is the containing block of fixed descendants, and the
        // unknown content can size it.
        let (root, facts) = fixed_panel_document(&[Top, Bottom, Left], true);
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("content", "list", Taint::LayoutScope));
    }

    #[test]
    fn absolute_box_with_definite_insets_follows_its_containing_block() {
        // <root block><frame relative flex><badge absolute top/right/> <late unknown/></frame>
        // <after unknown/></root>: the badge is placed against the frame, which the late
        // unknown can size; content after the frame cannot move or size the frame.
        let mut badge = element("badge", "span", Vec::new());
        px_style(&mut badge, sm::StyleProperty::Top, 0.0);
        px_style(&mut badge, sm::StyleProperty::Right, 0.0);
        let mut frame = element(
            "frame",
            "div",
            vec![
                sm::Node::Element(badge),
                sm::Node::Element(element("late", "div", Vec::new())),
            ],
        );
        display(&mut frame, "flex");
        let root = sm::Node::Element(element(
            "root",
            "main",
            vec![
                sm::Node::Element(frame),
                sm::Node::Element(element("after", "div", Vec::new())),
            ],
        ));
        let mut facts = LayoutFacts::new();
        facts.insert("root".to_owned(), fact("block"));
        facts.insert("frame".to_owned(), positioned_fact("flex", "relative"));
        facts.insert("badge".to_owned(), positioned_fact("block", "absolute"));
        facts.insert("late".to_owned(), fact("block"));
        facts.insert("after".to_owned(), fact("block"));
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("late", "badge", Taint::LayoutScope));
        assert!(!context.unknown_affects_read("after", "badge", Taint::LayoutScope));

        // Without a positioned ancestor the initial containing block (viewport-sized)
        // contains it, so no other box can move or size it.
        let mut badge = element("badge", "span", Vec::new());
        px_style(&mut badge, sm::StyleProperty::Top, 0.0);
        px_style(&mut badge, sm::StyleProperty::Left, 0.0);
        let mut frame = element(
            "frame",
            "div",
            vec![
                sm::Node::Element(element("late", "div", Vec::new())),
                sm::Node::Element(badge),
            ],
        );
        display(&mut frame, "flex");
        let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(frame)]));
        let mut facts = LayoutFacts::new();
        facts.insert("root".to_owned(), fact("block"));
        facts.insert("frame".to_owned(), fact("flex"));
        facts.insert("badge".to_owned(), positioned_fact("block", "absolute"));
        facts.insert("late".to_owned(), fact("block"));
        let context = dependency_context(&root, &facts);
        assert!(!context.unknown_affects_read("late", "badge", Taint::LayoutScope));

        // An unresolved position on an ancestor leaves the containing block unproven.
        let mut badge = element("badge", "span", Vec::new());
        px_style(&mut badge, sm::StyleProperty::Top, 0.0);
        px_style(&mut badge, sm::StyleProperty::Left, 0.0);
        let mut frame = element(
            "frame",
            "div",
            vec![
                sm::Node::Element(element("late", "div", Vec::new())),
                sm::Node::Element(badge),
            ],
        );
        display(&mut frame, "flex");
        frame.style.push(sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::Position,
            value: sm::StyleValue::Unresolved {
                reason: "test".to_owned(),
                text: "position:var(--p)".to_owned(),
                refinement: None,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: "position:var(--p)".to_owned(),
                location: location(),
            },
        });
        let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(frame)]));
        let context = dependency_context(&root, &facts);
        assert!(context.unknown_affects_read("late", "badge", Taint::LayoutScope));
    }
}
