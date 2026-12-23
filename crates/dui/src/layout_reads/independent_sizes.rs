//! Proves the size of a box whose place is not proven.

use super::{
    animation,
    context::Context,
    elements::{horizontal_axis, literal_text},
    own_geometry::{may_transform_overflow, own_geometry_unknowns, zero_border_edges},
    proof::{Proof, Taint},
    rects::{EPSILON, finite, resize_dimensions},
    style_values::{keyword_is_auto, keyword_or_initial, style_value},
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use serde_json::{Value, json};

impl<'a> Context<'a> {
    /// Bound the max-content demand of a single unwrapped row, including
    /// nested auto-sized rows. Only the outer row may supply spare space.
    fn row_has_intrinsic_slack(&self, root: &BoxNode) -> bool {
        use sm::{LengthUnit as U, StyleProperty as P, StyleValue as V};
        let [row] = root.children.as_slice() else {
            return false;
        };
        let mut stack = vec![row];
        let mut demand = 0.;
        let mut budget = 128;
        while let Some(node) = stack.pop() {
            if budget == 0 {
                return false;
            }
            budget -= 1;
            if node.kind == "text" {
                let [line] = node.text_lines.as_slice() else {
                    return false;
                };
                if f64::from(line.width as f32) != node.width {
                    return false;
                }
                demand += line.width;
                continue;
            }
            let Some(entry) = self.elements.get(&node.id) else {
                return false;
            };
            let el = entry.element;
            if [
                P::MarginStart,
                P::MarginEnd,
                P::PaddingStart,
                P::PaddingEnd,
                P::MinWidth,
                P::Grow,
            ]
            .into_iter()
            .any(|p| {
                !matches!(
                    style_value(el, p),
                    None | Some(V::Length { value: 0., .. } | V::Number { value: 0. })
                )
            }) || !keyword_is_auto(style_value(el, P::FlexBasis))
                || node.border.left != 0.
                || node.border.right != 0.
            {
                return false;
            }
            if node.children.is_empty() {
                let Some(V::Length { value, unit: U::Px }) = style_value(el, P::Width) else {
                    return false;
                };
                if *value != node.width {
                    return false;
                }
                demand += value;
                continue;
            }
            if self.display(&node.id) != Some("flex")
                || !keyword_is_auto(style_value(el, P::Width))
                || keyword_or_initial(el, P::Direction, "row") != Some("row")
                || keyword_or_initial(el, P::Wrap, "nowrap") != Some("nowrap")
                || node.children.len() > budget
            {
                return false;
            }
            let gap = match style_value(el, P::ColumnGap) {
                None => 0.,
                Some(V::Length { value, unit: U::Px }) => *value,
                _ => return false,
            };
            demand += gap * (node.children.len() - 1) as f64;
            stack.extend(&node.children);
        }
        demand < row.width && (demand as f32) < (row.width as f32)
    }

    /// An absolutely positioned block with definite inline size and auto
    /// block size establishes its own formatting context. Its normal-flow
    /// contents determine height independently of the containing block's
    /// origin (CSS 2.1 §10.6.4). Never infer the origin from this proof.
    pub(super) fn independent_rect_size(
        &self,
        id: &str,
        verify: &mut impl FnMut(&str, &BoxNode, bool) -> bool,
    ) -> Option<Value> {
        use sm::{LengthUnit as U, StyleProperty as P, StyleValue as V};
        let root = *self.boxes.get(id)?;
        let el = self.elements.get(id)?.element;
        if self.position(id) != "absolute"
            || self.display(id) != Some("block")
            || !matches!(style_value(el, P::Width), Some(V::Length { value, unit: U::Px })
                if *value > 0.0 && (*value - root.width).abs() <= EPSILON)
            || !keyword_is_auto(style_value(el, P::Height))
            || !keyword_is_auto(style_value(el, P::Bottom))
            || el.style.iter().any(|d| {
                matches!(
                    d.value,
                    V::Length {
                        unit: U::Percent,
                        ..
                    }
                )
            })
            || self.chain(id).iter().any(|key| {
                self.local_proofs.get(key).is_none_or(|local| {
                    matches!(local.taints, Taint::Subtree | Taint::ScrollContents)
                }) || self.animation_effects.get(key)
                    == Some(&animation::AnimationLayoutEffect::Transform)
            })
            || !horizontal_axis(&self.elements, id)
            || self
                .chain(id)
                .iter()
                .any(|key| may_transform_overflow(self.elements[key].element))
        {
            return None;
        }
        let slack = self.row_has_intrinsic_slack(root);
        let mut pending = vec![root];
        let mut budget = 128usize;
        while let Some(node) = pending.pop() {
            budget = budget.checked_sub(1)?;
            let key = node.id.as_str();
            let element = self.elements.get(key)?.element;
            if self.local_proofs.get(key)?.proof != Proof::Proven
                || !finite(node)
                || !matches!(self.display(key), Some("block" | "flex"))
                || !matches!(
                    element.tag.as_str(),
                    "div" | "section" | "aside" | "header" | "footer" | "article" | "main"
                )
                || (key != id && !self.in_flow(key))
                || self.may_float(key)
                || self.may_scroll(key)
                || self.effective_zoom(key)? != 1.
                || may_transform_overflow(element)
                || self.query_containers.contains(key)
                || !node.text_lines.is_empty()
                || element.generated_text.is_some()
                || !keyword_is_auto(style_value(element, P::AspectRatio))
                || element.style.iter().any(|d| {
                    d.when.is_some()
                        || matches!(d.property, P::MinHeight | P::MaxHeight | P::MaxWidth)
                        || matches!(d.property, P::Width | P::Height)
                            && !keyword_is_auto(Some(&d.value))
                            && !matches!(d.value, V::Length { unit: U::Px, .. })
                })
                || element.children.len() != node.children.len()
                || node.children.len() > budget
            {
                return None;
            }
            for child in &node.children {
                if child.kind == "text" {
                    let text = element.children.iter().find_map(|n| match n {
                        sm::Node::Text(t) if t.id == child.id => literal_text(&t.parts),
                        _ => None,
                    })?;
                    if child.text_lines.is_empty()
                        || child.unresolved.iter().any(|reason| {
                            dui_layout::unresolved_entry_property(reason)
                                .is_none_or(dui_layout::property_affects_geometry)
                        })
                        || !finite(child)
                        || !verify(&text, child, slack)
                    {
                        return None;
                    }
                } else {
                    if self.box_parents.get(&child.id)? != key {
                        return None;
                    }
                    pending.push(child);
                }
            }
        }
        Some(json!({"sizeOnly":true,"rectSize":{"width":root.width,"height":root.height}}))
    }

    /// A lone, full-size row item with a zero main-axis minimum cannot shrink
    /// below its basis when the basis exactly fills the row (Flexbox §9.7).
    /// A fixed row height also resolves the cross-axis percentage. Only prove
    /// observer sizes: earlier siblings may still move the entire subtree.
    pub(super) fn independent_row_resize(&mut self, id: &str) -> Option<Value> {
        use sm::{LengthUnit as U, StyleProperty as P, StyleValue as V};
        let parent = |key: &str| self.elements.get(key)?.parent.clone();
        let row = parent(id)?;
        let block = parent(&row)?;
        let column = parent(&block)?;
        let item = self.elements.get(id)?.element;
        let flex = self.elements.get(&row)?.element;
        let wrapper = self.elements.get(&block)?.element;
        let outer = self.elements.get(&column)?.element;
        let full = |el, p| {
            matches!(
                style_value(el, p),
                Some(V::Length {
                    value: 100.,
                    unit: U::Percent
                })
            )
        };
        let zero = |el, p| {
            matches!(
                style_value(el, p),
                None | Some(V::Length { value: 0., .. }) | Some(V::Number { value: 0. })
            )
        };
        let px = |el, p| match style_value(el, p) {
            Some(V::Length { value, unit: U::Px }) if *value >= 0. => Some(*value),
            None => Some(0.),
            _ => None,
        };
        let stretch = |value| matches!(value, Some("normal" | "stretch"));
        if self.display(&column) != Some("flex")
            || !matches!(
                keyword_or_initial(outer, P::Direction, "row"),
                Some("column" | "column-reverse")
            )
            || keyword_or_initial(outer, P::Wrap, "nowrap") != Some("nowrap")
            || !match keyword_or_initial(wrapper, P::AlignSelf, "auto") {
                Some("auto") => stretch(keyword_or_initial(outer, P::AlignItems, "normal")),
                other => stretch(other),
            }
            || !keyword_is_auto(style_value(wrapper, P::Width))
            || !full(flex, P::Width)
            || !full(item, P::Width)
            || !full(item, P::Height)
            || !matches!(
                style_value(item, P::MinWidth),
                Some(V::Length { value: 0., .. }) | Some(V::Number { value: 0. })
            )
            || !keyword_is_auto(style_value(item, P::FlexBasis))
            || keyword_or_initial(flex, P::Direction, "row") != Some("row")
            || keyword_or_initial(flex, P::Wrap, "nowrap") != Some("nowrap")
            || !horizontal_axis(&self.elements, id)
            || self.effective_zoom(&column)? != 1.
        {
            return None;
        }
        let mut width = self.proven_container_inline_width(&column)?;
        let height = px(flex, P::Height)?;
        for (key, owner, display, el) in [
            (block.as_str(), column.as_str(), "block", wrapper),
            (row.as_str(), block.as_str(), "flex", flex),
            (id, row.as_str(), "block", item),
        ] {
            let node = *self.boxes.get(key)?;
            if self.local_proofs.get(key)?.proof != Proof::Proven
                || self.box_parents.get(key)? != owner
                || self.display(key) != Some(display)
                || !matches!(
                    el.tag.as_str(),
                    "div" | "section" | "article" | "main" | "aside" | "header" | "footer"
                )
                || !self.in_flow(key)
                || may_transform_overflow(el)
                || self.may_float(key)
                || self.may_scroll(key)
                || self.effective_zoom(key)? != 1.
                || !finite(node)
                || !zero_border_edges(el, node)
                || !matches!(
                    keyword_or_initial(el, P::BoxSizing, "content-box"),
                    Some("border-box")
                )
                || !keyword_is_auto(style_value(el, P::AspectRatio))
                || !zero(el, P::MarginStart)
                || !zero(el, P::MarginEnd)
                || !zero(el, P::MinWidth)
                || !zero(el, P::MinHeight)
                || style_value(el, P::MaxWidth).is_some()
                || style_value(el, P::MaxHeight).is_some()
                || el.style.iter().any(|d| d.when.is_some())
                || (node.width - width).abs() > EPSILON
            {
                return None;
            }
            let inset = px(el, P::PaddingStart)? + px(el, P::PaddingEnd)?;
            if key != block
                && (inset != 0.
                    || !zero(el, P::PaddingTop)
                    || !zero(el, P::PaddingBottom)
                    || (node.height - height).abs() > EPSILON)
            {
                return None;
            }
            width -= inset;
        }
        if width <= 0.
            || height <= 0.
            || self
                .boxes
                .get(&row)?
                .children
                .iter()
                .any(|child| child.id != id && self.display(&child.id) != Some("none"))
        {
            return None;
        }
        Some(json!({"sizeOnly":true,"resize":resize_dimensions(self.boxes.get(id)?,1.)}))
    }

    // The position of an item can depend on a container's intrinsic size even
    // when its own border and content sizes cannot. Restrict this proof to an
    // empty, non-flexing item with explicit, integral border-box dimensions.
    pub(super) fn independent_size(&self, id: &str) -> Option<Value> {
        use sm::{StyleProperty as P, StyleValue as V};
        if self.query_containers.is_empty() || self.local_proofs.get(id)?.proof != Proof::Proven {
            return None;
        }
        let entry = self.elements.get(id)?;
        let element = entry.element;
        let node = *self.boxes.get(id)?;
        let zoom = self.effective_zoom(id)?;
        let width = node.width / zoom;
        let height = node.height / zoom;
        let parent = entry.parent.as_deref()?;
        let style = |property| style_value(element, property);
        let fixed = |property, size: f64| {
            matches!(
                style(property),
                Some(V::Length { value, unit: sm::LengthUnit::Px })
                    if (*value - size).abs() <= EPSILON && size > 0.0 && size.fract() == 0.0
            )
        };
        if !element.children.is_empty()
            || self.fact(id)?.inline_item.is_some()
            || self.box_parents.get(id).map(String::as_str) != Some(parent)
            || !matches!(self.display(id), Some("flex" | "inline-flex"))
            || !matches!(self.display(parent), Some("flex" | "inline-flex"))
            || !matches!(self.position(id), "static" | "relative")
            || !matches!(style(P::BoxSizing), Some(V::Keyword { value }) if value == "border-box")
            || !fixed(P::Width, width)
            || !fixed(P::Height, height)
            || !matches!(style(P::Shrink), Some(V::Number { value: 0.0 }))
            || !matches!(style(P::Grow), None | Some(V::Number { value: 0.0 }))
            || !keyword_is_auto(style(P::FlexBasis))
            || [
                P::MinWidth,
                P::MinHeight,
                P::MaxWidth,
                P::MaxHeight,
                P::AspectRatio,
            ]
            .into_iter()
            .any(|p| style(p).is_some())
            || [
                P::PaddingStart,
                P::PaddingEnd,
                P::PaddingTop,
                P::PaddingBottom,
            ]
            .into_iter()
            .any(|p| {
                !matches!(
                    style(p),
                    Some(V::Length {
                        unit: sm::LengthUnit::Px,
                        ..
                    })
                )
            })
        {
            return None;
        }
        for (other, (_, taint)) in &self.unknowns {
            if *taint != Taint::InlineContainment && self.unknown_affects_read(other, id, *taint) {
                return None;
            }
        }
        // Integral dimensions snap identically at every origin. Do not supply
        // coordinates, scroll extents or a rectangle to the worker.
        Some(json!({
            "sizeOnly": true, "offsetWidth": width, "offsetHeight": height,
            "resize": resize_dimensions(node, zoom),
        }))
    }

    fn control_width_only_unknown(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        if !matches!(entry.element.tag.as_str(), "input" | "textarea") {
            return false;
        }
        let Some(node) = self.boxes.get(id).copied() else {
            return false;
        };
        let width_reason = format!(
            "replaced element size is unknown: width: {}",
            dui_layout::CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN
        );
        if !node.unresolved.iter().any(|reason| reason == &width_reason) {
            return false;
        }
        let mut filtered = node.clone();
        filtered.unresolved.retain(|reason| reason != &width_reason);
        own_geometry_unknowns(
            entry.element,
            Some(&filtered),
            self.may_scroll(id),
            &Default::default(),
            false,
        )
        .is_empty()
    }

    /// Height-only evidence of a native text control whose character width is
    /// unproven. Keep this deliberately narrower than a full box: the rows/line
    /// height of a block leaf or atomic inline control does not depend on the
    /// missing width, while flex/grid sizing and aspect-ratio transfer can.
    /// The existing `sizeOnly` worker contract fits this shape because it supplies
    /// no origin; an integral border-box height also snaps identically there.
    pub(super) fn control_height_size(&self, id: &str) -> Option<Value> {
        use sm::StyleProperty as P;
        let entry = self.elements.get(id)?;
        let element = entry.element;
        if !matches!(element.tag.as_str(), "input" | "textarea") {
            return None;
        }
        let node = *self.boxes.get(id)?;
        let width_reason = format!(
            "replaced element size is unknown: width: {}",
            dui_layout::CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN
        );
        if !node.unresolved.iter().any(|reason| reason == &width_reason) {
            return None;
        }
        if !self.control_width_only_unknown(id) {
            return None;
        }
        let parent = entry.parent.as_deref()?;
        let parent_element = self.elements.get(parent)?.element;
        let style = |property| style_value(element, property);
        let inline_atomic = self.fact(id)?.inline_item.is_some();
        let direct_child = self.box_parents.get(id).map(String::as_str) == Some(parent);
        let flex_direction = keyword_or_initial(parent_element, P::Direction, "row");
        let align_self = keyword_or_initial(element, P::AlignSelf, "auto");
        let align_items = keyword_or_initial(parent_element, P::AlignItems, "normal");
        let row_flex_cross_start = direct_child
            && horizontal_axis(&self.elements, id)
            && matches!(self.display(parent), Some("flex" | "inline-flex"))
            && matches!(flex_direction, Some("row" | "row-reverse"))
            && match align_self {
                Some("start") => true,
                Some("auto") => align_items == Some("start"),
                _ => false,
            };
        let placement_proven = if inline_atomic {
            // An atomic inline control does not fragment. Its border-box height
            // is fixed before line placement, even when the missing width makes
            // that placement and the line breakdown unknown.
            matches!(self.display(id), Some("inline" | "inline-block"))
        } else if row_flex_cross_start {
            // A row flex item at the cross-start edge is not stretched. With no
            // aspect ratio, its physical height remains the control's rows height;
            // the missing character width can affect only main-axis sizing.
            true
        } else {
            direct_child
                && self.display(id) == Some("block")
                && matches!(self.display(parent), Some("block" | "flow-root"))
        };
        let zoom = self.effective_zoom(id)?;
        let height = node.height / zoom;
        if !node.width.is_finite()
            || !height.is_finite()
            || height <= 0.0
            || height.fract() != 0.0
            || !placement_proven
            || !matches!(self.position(id), "static" | "relative")
            || !keyword_is_auto(style(P::Width))
            || !keyword_is_auto(style(P::Height))
            || style(P::AspectRatio).is_some_and(
                |value| !matches!(value, sm::StyleValue::Keyword { value } if value == "auto"),
            )
        {
            return None;
        }
        for (other, (_, taint)) in &self.unknowns {
            if !self.control_width_only_unknown(other)
                && self.unknown_affects_read(other, id, *taint)
            {
                return None;
            }
        }
        Some(json!({
            "sizeOnly": true,
            "offsetHeight": height,
        }))
    }

    /// Whether every reason this element is unproven is visual-transform evidence.
    /// Transformations do not change CSS box layout (CSS Transforms 1 §2), while
    /// CSSOM `offset*`/`client*` explicitly ignore transforms. Such a box can supply
    /// those untransformed metrics even though its transformed rectangle and affected
    /// scrollable overflow remain unknown.
    pub(super) fn visual_only_metrics(&mut self, id: &str) -> bool {
        let Some(node) = self.boxes.get(id).copied() else {
            return false;
        };
        if !finite(node) {
            return false;
        }
        let local = self.local_proof(id);
        let mut visual_seen = false;
        if !matches!(local.proof, Proof::Proven) {
            if local.taints != Taint::Subtree {
                return false;
            }
            visual_seen = true;
        }
        for (unknown, (_, taint)) in &self.unknowns {
            if !self.unknown_affects_read(unknown, id, *taint) {
                continue;
            }
            if *taint != Taint::Subtree {
                return false;
            }
            visual_seen = true;
        }
        visual_seen
    }
}

#[cfg(test)]
mod tests {
    use crate::layout_reads::{
        indexing::{collect_boxes, measurement_elements},
        measurement_context,
        tests::{
            cascade_decisions, dependency_context, display, element, fact, keyword_style, literal,
            location, measured_line_box, px_style, test_box, unresolved_style,
        },
    };
    use dui_core::source_model as sm;
    use dui_layout::{BoxTree, LayoutFacts};
    use serde_json::json;

    #[test]
    fn control_height_requires_proven_row_flex_direction() {
        use sm::StyleProperty as P;
        for (declarations, expected) in [
            (vec![], true),
            (vec![("row", false)], true),
            (vec![("row-reverse", false)], true),
            (vec![("column", false)], false),
            (vec![("var(--direction)", true)], false),
            (vec![("row", false), ("var(--direction)", true)], false),
        ] {
            let control = element("control", "textarea", vec![]);
            let mut parent = element("parent", "div", vec![sm::Node::Element(control.clone())]);
            display(&mut parent, "inline-flex");
            keyword_style(&mut parent, P::AlignItems, "align-items", "start");
            for (value, unresolved) in &declarations {
                if *unresolved {
                    unresolved_style(&mut parent, P::Direction, "flex-direction", value);
                } else {
                    keyword_style(&mut parent, P::Direction, "flex-direction", value);
                }
            }
            let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(parent)]));
            let mut control_box = test_box("control", "textarea", 0.0, 0.0, 0.0, 42.0, vec![]);
            control_box.unresolved.push(format!(
                "replaced element size is unknown: width: {}",
                dui_layout::CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN
            ));
            let parent_box = test_box("parent", "div", 0.0, 0.0, 0.0, 42.0, vec![control_box]);
            let root_box = test_box("root", "main", 0.0, 0.0, 200.0, 200.0, vec![parent_box]);
            let tree = BoxTree {
                component: "root".to_owned(),
                viewport: dui_layout::Size2 {
                    width: 200.0,
                    height: 200.0,
                },
                root: root_box,
            };
            let facts = LayoutFacts::from([
                ("root".into(), fact("block")),
                ("parent".into(), fact("inline-flex")),
                ("control".into(), fact("inline-block")),
            ]);
            let mut ctx = dependency_context(&root, &facts);
            collect_boxes(&tree.root, None, &mut ctx.boxes, &mut ctx.box_parents);
            assert_eq!(
                ctx.control_height_size("control").is_some(),
                expected,
                "{declarations:?}"
            );
        }
    }

    #[test]
    fn intrinsic_row_slack_excludes_tight_and_constrained_rows() {
        use sm::StyleProperty as P;
        for (width, constrained, expected) in [
            (41., false, true),
            (40., false, false),
            (39., false, false),
            (41., true, false),
        ] {
            let mut row = element("row", "div", vec![]);
            if constrained {
                px_style(&mut row, P::Width, width);
            }
            let root = sm::Node::Element(element("root", "div", vec![sm::Node::Element(row)]));
            let facts = LayoutFacts::from([("row".into(), fact("flex"))]);
            let ctx = dependency_context(&root, &facts);
            let mut run = measured_line_box();
            run.kind = "text".into();
            run.text_lines[0].width = 40.;
            let row = test_box("row", "div", 0., 0., width, 10., vec![run]);
            let panel = test_box("root", "div", 0., 0., width, 10., vec![row]);
            assert_eq!(ctx.row_has_intrinsic_slack(&panel), expected);
        }
    }

    #[test]
    fn absolute_rect_dimensions_require_verified_text_and_local_geometry() {
        use sm::StyleProperty as P;
        for (width, transform, geometry, verified, expected) in [
            (40., false, false, true, true),
            (40., false, false, false, false),
            (39., false, false, true, false),
            (40., true, false, true, false),
            (40., false, true, true, false),
        ] {
            let mut panel = element(
                "panel",
                "div",
                vec![sm::Node::Text(sm::Text {
                    id: "run".into(),
                    parts: vec![literal("fits")],
                    location: location(),
                })],
            );
            px_style(&mut panel, P::Width, width);
            keyword_style(&mut panel, P::Position, "position", "absolute");
            let mut parent = element(
                "parent",
                "main",
                vec![
                    sm::Node::Element(panel),
                    sm::Node::Element(element("other", "input", vec![])),
                ],
            );
            if transform {
                keyword_style(&mut parent, P::Transform, "transform", "scale(2)");
            }
            let root = sm::Node::Element(parent);
            let mut run = measured_line_box();
            run.id = "run".into();
            run.kind = "text".into();
            if geometry {
                run.unresolved.push("fontSize: unknown".into());
            }
            let panel = test_box("panel", "div", 0., 0., 40., 10., vec![run]);
            let mut other = test_box("other", "input", 0., 0., 0., 0., vec![]);
            other.unresolved.push("width: unknown".into());
            let tree = test_box("parent", "main", 0., 0., 100., 100., vec![panel, other]);
            let mut abs = fact("block");
            abs.position = Some("absolute".into());
            let facts = LayoutFacts::from([
                ("parent".into(), fact("block")),
                ("panel".into(), abs),
                ("other".into(), fact("block")),
            ]);
            let mut ctx = dependency_context(&root, &facts);
            collect_boxes(&tree, None, &mut ctx.boxes, &mut ctx.box_parents);
            ctx.collect_unknowns();
            let result =
                ctx.independent_rect_size("panel", &mut |text, _, _| verified && text == "fits");
            assert_eq!(
                result,
                expected.then(|| json!({"sizeOnly":true,"rectSize":{"width":40.,"height":10.}}))
            );
        }
    }

    #[test]
    fn full_row_observer_proves_only_size_with_an_unrelated_unknown() {
        use dui_layout::{
            DeterministicTextMeasurer, LayoutInput, layout_model_with_inline_containment,
        };
        let node = |id, tag, children| sm::Node::Element(element(id, tag, children));
        let item = node("item", "article", vec![node("child", "div", vec![])]);
        let row = node("row", "section", vec![node("peer", "footer", vec![]), item]);
        let column = node("column", "main", vec![node("wrapper", "header", vec![row])]);
        let sibling = node("sibling", "aside", vec![node("unknown", "input", vec![])]);
        let root = node(
            "html",
            "html",
            vec![node(
                "body",
                "body",
                vec![node("outer", "div", vec![column, sibling])],
            )],
        );
        let mut model: sm::SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,"extractor":{"name":"dui-lang-html","version":"1"},
            "files":[{"path":"test","language":"html","sha256":"0".repeat(64)},{"path":"compiled.css","language":"css","sha256":"0".repeat(64)}],
            "components":[{"id":"root","name":"root","location":location(),"root":root}]
        }))
        .expect("fixture");

        const GRID: &str = "body > div {display:grid;grid-template-columns:repeat(2,minmax(0px,1fr));} section {flex-direction:column} article {min-width:auto}";
        for (extra, expected, grid) in [
            ("", true),
            ("article {padding:1px}", false),
            ("article {border:1px solid}", false),
            ("body > div {grid-template-columns:auto auto}", false),
            ("article {overflow:scroll}", false),
            ("header {overflow:auto} article {transform:scale(2)}", false),
        ]
        .into_iter()
        .map(|(css, expected)| (format!("{GRID} {css}"), expected, true))
        .chain(
            [
                ("", true),
                ("footer {display:block}", false),
                ("section {height:auto}", false),
                ("article {min-width:1px}", false),
                ("article {max-width:900px}", false),
                ("article {flex-basis:100%}", false),
                ("article {overflow:auto}", false),
                ("header {align-self:start}", false),
                ("section {height:var(--missing)}", false),
                ("article {transform:translateX(1px)}", false),
                ("article {zoom:2}", false),
            ]
            .into_iter()
            .map(|(css, expected)| (css.to_owned(), expected, false)),
        ) {
            let containment = if grid {
                ""
            } else {
                "container-type:inline-size"
            };
            let css = dui_css::StylesheetFile::parse(
                "compiled.css",
                format!(
                    "
        * {{box-sizing:border-box;border-width:0px;margin:0px;padding:0px}}
        body {{overflow-x:hidden}}
        body > div, main {{display:flex; flex-direction:column;{containment}}}
        header {{display:block;padding-left:12px;padding-right:8px}}
        section {{display:flex;width:100%;height:120px}}
        footer {{display:none}}
        article {{display:block;width:100%;height:100%;min-width:0px}}
        aside {{display:flex}}
        {extra}"
                ),
            )
            .expect("sheet");
            model.built_css_cascade = Some(dui_css::parse_file(&css).model);
            let (width, height) = (400., 600.);
            let mut options = dui_expand::ExpandOptions {
                component: "root".into(),
                values: Default::default(),
                viewport: Some(dui_expand::Viewport {
                    width,
                    height: Some(height),
                    initial_font_size: 16.,
                    color_scheme: None,
                    media: Default::default(),
                }),
                root_font_size: None,
                settled_execution: true,
                proven_container_inline_sizes: Default::default(),
            };
            options.values.environment.scrollbar = Some(sm::ScrollbarEnvironment {
                kind: sm::ScrollbarType::Overlay,
                auto_thickness: None,
                thin_thickness: None,
            });
            let expanded = dui_expand::expand_model(&model, &options).expect("expand");
            let model = &expanded.model;
            let root = &model.components[0].root;
            let cascade = model.built_css_cascade.as_ref();
            let index = measurement_elements(
                root,
                cascade,
                Some(&cascade_decisions(&expanded.report.built_css_cascade)),
                None,
            );
            let input = LayoutInput {
                component: "root".into(),
                width,
                height,
                root_font_size: None,
                font_scale: None,
                zoom: None,
                color_scheme: None,
            };
            let (tree, facts) = layout_model_with_inline_containment(
                model,
                &input,
                &mut DeterministicTextMeasurer::default(),
                &index.inline_containment,
            )
            .expect("layout");

            let id = index
                .elements
                .iter()
                .find(|(_, e)| e.element.tag == "article")
                .expect("item")
                .0
                .clone();
            let mut ctx = measurement_context(index, &tree, &facts, false, cascade);
            assert!(
                grid || matches!(ctx.proof(&id), super::Proof::Unproven(_)),
                "{extra}"
            );
            if grid {
                let result = ctx.grid_client_width(&id);
                assert_eq!(result.is_some(), expected, "{extra}");
                if let Some(size) = result {
                    assert_eq!(size, json!({"sizeOnly":true,"clientWidth":180.0}));
                }
                continue;
            }
            let result = ctx.independent_row_resize(&id);
            assert_eq!(result.is_some(), expected, "{extra}");
            if let Some(size) = result {
                assert_eq!(size["resize"]["contentWidth"], 380.);
                assert_eq!(size["resize"]["contentHeight"], 120.);
                assert_eq!(size["sizeOnly"], true);
                assert_eq!(size.as_object().expect("object").len(), 2);
            }
        }
    }
}
