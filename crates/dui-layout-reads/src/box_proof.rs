//! Proves the box of one element from its own values and its ancestors.

use super::{
    context::Context,
    elements::{contains_content, horizontal_axis},
    own_geometry::{
        WithoutEffect, folded, may_transform_overflow, own_geometry_unknowns,
        undecided_value_affects_geometry,
    },
    proof::{BlockerGroup, LocalProof, Proof, Taint},
    rects::{EPSILON, finite},
    scroll_flow,
    style_values::{
        box_resolution_issue, display_unresolved, keyword_is_auto, style_value, value_unresolved,
    },
    unmodeled_values::simple_css_keyword,
    visibility::visibility_evidence,
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

impl<'a> Context<'a> {
    /// The final proof: the local proof, unless a box whose geometry can affect this
    /// element's layout-dependent reads is unknown.
    pub(super) fn proof(&mut self, id: &str) -> Proof {
        if let Some(proof) = self.proofs.get(id) {
            return proof.clone();
        }
        let proof = match self.local_proof(id).proof {
            Proof::Proven => match self.dependency_unknown(id) {
                Some(reason) => {
                    Proof::Unproven(format!("another box of its layout is unproven ({reason})"))
                }
                None => Proof::Proven,
            },
            other => other,
        };
        self.proofs.insert(id.to_owned(), proof.clone());
        proof
    }

    // Use the same dependency predicate as proof(), but group all contributing
    // boxes by their first local reason. Bound both work and serialized output.
    pub(super) fn trace_blockers(
        &self,
        id: &str,
        row: &mut Value,
        budget: &mut usize,
        id_bytes: &mut usize,
    ) {
        let mut groups = BTreeMap::<_, BlockerGroup>::new();
        for (other, (reason, taint)) in &self.unknowns {
            if *budget == 0 {
                row["blockersTruncated"] = json!(true);
                break;
            }
            *budget -= 1;
            if !self.unknown_affects_read(other, id, *taint) {
                continue;
            }
            if groups.len() >= 16 && !groups.contains_key(reason) {
                row["blockersTruncated"] = json!(true);
                continue;
            }
            groups
                .entry(reason)
                .and_modify(|group| group.add(other, id_bytes))
                .or_insert_with(|| BlockerGroup::new(other));
        }
        if !groups.is_empty() {
            let entries = groups.into_iter().map(|(reason, evidence)| {
                let node = evidence.example;
                let mut group =
                    json!({ "reason": reason, "count": evidence.count, "exampleNodeId": node });
                if !evidence.additional.is_empty() {
                    group["additionalNodeIds"] = json!(evidence.additional);
                }
                if evidence.count > evidence.additional.len() + 1 {
                    group["nodeIdsTruncated"] = json!(true);
                }
                // The group can mix declarations. Describe only this example,
                // never the whole group and never as an input to layout.
                if let Some(visibility) = self
                    .elements
                    .get(node)
                    .and_then(|entry| visibility_evidence(entry.element))
                {
                    group["exampleContentVisibility"] = visibility;
                }
                group
            });
            row["blockingBoxes"] = Value::Array(entries.collect());
        }
    }

    pub(super) fn local_proof(&mut self, id: &str) -> LocalProof {
        if let Some(proof) = self.local_proofs.get(id) {
            return proof.clone();
        }
        let proof = self.compute_local_proof(id);
        self.local_proofs.insert(id.to_owned(), proof.clone());
        proof
    }

    // CSS Containment 2: content establishes layout and paint containment,
    // but not size containment. Require independent border-box dimensions
    // and an outer formatting context that cannot negotiate them away.
    pub(super) fn fixed_scroll_viewport(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
    ) -> bool {
        use sm::{StyleProperty as P, StyleValue as V};
        if !contains_content(element)
            // Ordinary flow containers only. Root/body overflow propagation,
            // native controls and replaced elements have separate box rules.
            || !matches!(element.tag.as_str(), "div" | "section" | "main" | "aside" | "article" | "nav" | "header" | "footer")
            || self.display(id) != Some("block")
            || !matches!(self.position(id), "static" | "relative")
            || self.may_float(id)
            || !horizontal_axis(&self.elements, id)
            || self
                .fact(id)
                .is_none_or(|f| f.inline_item.is_some() || f.moved)
        {
            return false;
        }
        let (x, y) = self.overflow_values(id);
        if matches!(y, "auto" | "scroll")
            && matches!(x, "auto" | "scroll" | "hidden" | "visible")
            && self.percentage_viewport(id, element, node)
        {
            return true;
        }
        if !matches!(x, "auto" | "scroll" | "hidden") || !matches!(y, "auto" | "scroll" | "hidden")
        {
            return false;
        }
        let Some(zoom) = self.effective_zoom(id) else {
            return false;
        };
        let style = |p| style_value(element, p);
        let fixed = |p, size: f64| {
            matches!(style(p), Some(V::Length { value, unit: sm::LengthUnit::Px })
                if (*value * zoom - size).abs() <= EPSILON && size > 0.0)
        };
        if !matches!(style(P::BoxSizing), Some(V::Keyword { value }) if value == "border-box")
            || !fixed(P::Width, node.width)
            || !fixed(P::Height, node.height)
            || [
                P::MinWidth,
                P::MinHeight,
                P::MaxWidth,
                P::MaxHeight,
                P::AspectRatio,
                P::ColumnCount,
                P::ColumnWidth,
            ]
            .into_iter()
            .any(|p| style(p).is_some())
            || element
                .style
                .iter()
                .any(|s| s.when.is_some() && dui_layout::property_affects_geometry(s.property))
        {
            return false;
        }
        let Some(parent) = self.elements.get(id).and_then(|e| e.parent.as_deref()) else {
            return false;
        };
        if self.box_parents.get(id).map(String::as_str) != Some(parent) {
            return false;
        }
        match self.display(parent) {
            Some("block" | "flow-root") => true,
            Some("flex") => {
                matches!(style(P::Shrink), Some(V::Number { value: 0.0 }))
                    && matches!(style(P::Grow), None | Some(V::Number { value: 0.0 }))
                    && keyword_is_auto(style(P::FlexBasis))
                    && !matches!(self.style_keyword(parent, P::AlignItems), Some("baseline"))
                    && !matches!(self.style_keyword(id, P::AlignSelf), Some("baseline"))
            }
            _ => false,
        }
    }

    /// Whether an in-flow block breaks this inline box (CSS 2.1 §9.2.1.1). The parts before
    /// and after the block are lines of their own, even without text. The caller leaves out
    /// items of a flex or grid box and positioned boxes: those are blocks whatever their
    /// `display` says (CSS Display 3 §2.7).
    fn broken_around_a_block(&self, element: &sm::Element) -> bool {
        let mut pending: Vec<&sm::Node> = element.children.iter().collect();
        while let Some(node) = pending.pop() {
            let sm::Node::Element(child) = node else {
                pending.extend(node.children());
                continue;
            };
            match self.display_value(&child.id) {
                Some("inline" | "contents") => pending.extend(&child.children),
                Some("block" | "flex" | "grid" | "table" | "flow-root" | "list-item")
                    if self.in_flow(&child.id) && !self.may_float(&child.id) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// Whether this inline box is in the flow and adds no margin, border or padding to its lines.
    fn has_bare_edges(&self, id: &str, element: &sm::Element) -> bool {
        use sm::StyleProperty as P;
        let is_zero = |property| {
            matches!(
                style_value(element, property),
                None | Some(
                    sm::StyleValue::Length { value: 0.0, .. }
                        | sm::StyleValue::Number { value: 0.0 }
                )
            )
        };
        !may_transform_overflow(element)
            && horizontal_axis(&self.elements, id)
            && matches!(self.style_keyword(id, P::Position), None | Some("static"))
            && self
                .style_keyword(id, P::Display)
                .unwrap_or_else(|| dui_layout::default_display(&element.tag))
                == "inline"
            && own_geometry_unknowns(element, None, false, &Default::default(), false).is_empty()
            && !element.style.iter().any(|d| {
                (d.when.is_some() || value_unresolved(&d.value))
                    && undecided_value_affects_geometry(d.property, false)
            })
            && [
                P::BorderWidth,
                P::BorderLeftWidth,
                P::BorderRightWidth,
                P::BorderTopWidth,
                P::BorderBottomWidth,
                P::PaddingStart,
                P::PaddingEnd,
                P::PaddingTop,
                P::PaddingBottom,
                P::MarginStart,
                P::MarginEnd,
                P::MarginTop,
                P::MarginBottom,
            ]
            .into_iter()
            .all(is_zero)
    }

    /// Whether nothing but blocks is in this inline box and beside it. The parts of the box
    /// around the blocks are then lines without height (CSS 2.1 §9.4.2), and no font moves
    /// another box.
    fn has_empty_parts(&self, id: &str, element: &sm::Element) -> bool {
        let is_block = |node: &sm::Node| {
            matches!(node, sm::Node::Element(child)
                if matches!(
                    self.display_value(&child.id),
                    Some("block" | "flex" | "grid" | "table" | "flow-root" | "list-item")
                ) && self.in_flow(&child.id) && !self.may_float(&child.id))
        };
        let is_self = |node: &sm::Node| matches!(node, sm::Node::Element(one) if one.id == id);
        let parent = self
            .elements
            .get(id)
            .and_then(|entry| entry.parent.as_deref());
        element.generated_text.is_none()
            && element.generated_boxes.is_none()
            && element.shadow_root.is_none()
            && element.children.iter().all(is_block)
            && !self.may_float(id)
            && self.has_bare_edges(id, element)
            && parent.is_some_and(|parent| {
                let around = self.elements[parent].element;
                self.display(parent) == Some("block")
                    && around.generated_text.is_none()
                    && around.generated_boxes.is_none()
                    && around
                        .children
                        .iter()
                        .all(|node| is_self(node) || is_block(node))
            })
    }

    pub(super) fn compute_local_proof(&mut self, id: &str) -> LocalProof {
        self.check_local_box(id, None)
    }

    // CSS 2.1 §9.2.1.1 splits an inline around an in-flow block.
    // If it contains just that block, the empty leading and trailing
    // fragments have no area. The intervening anonymous box spans the
    // containing block, even if the child is narrower. Use its border
    // box only when the two coincide. Never invent a principal box.
    pub(super) fn split_inline_child(&self, id: &str) -> Option<&'a str> {
        let union = self.boxes.get(id);
        if union.is_none() && self.fact(id).is_some() {
            return None;
        }
        let entry = self.elements.get(id)?;
        let element = entry.element;
        let parent = entry.parent.as_deref()?;
        let [sm::Node::Element(child)] = element.children.as_slice() else {
            return None;
        };
        if entry.inside_svg
            || self.elements[parent].element.children.len() != 1
            || self.display(parent) != Some("block")
            || self.box_parents.get(&child.id).map(String::as_str) != Some(parent)
            || self.display(&child.id) != Some("block")
            || self.position(&child.id) != "static"
            || self.may_float(&child.id)
            || self.may_float(id)
            || may_transform_overflow(child)
            || !self.has_bare_edges(id, element)
        {
            return None;
        }
        let node = self.boxes.get(&child.id)?;
        // Layout may give the inline box the union of its parts. It is the same rectangle.
        if let Some(union) = union
            && [
                union.x - node.x,
                union.y - node.y,
                union.width - node.width,
                union.height - node.height,
            ]
            .into_iter()
            .any(|difference| difference.is_nan() || difference.abs() > EPSILON)
        {
            return None;
        }
        let container = self.boxes.get(parent)?;
        let left = container.x + container.border.left + container.padding.left;
        let right =
            container.x + container.width - container.border.right - container.padding.right;
        (node.width > 0.0
            && node.height > 0.0
            && finite(node)
            && (node.x - left).abs() <= EPSILON
            && (node.x + node.width - right).abs() <= EPSILON)
            .then_some(child.id.as_str())
    }

    pub(super) fn check_local_box(
        &mut self,
        id: &str,
        flow: Option<scroll_flow::Contribution>,
    ) -> LocalProof {
        let Some(entry) = self.elements.get(id) else {
            return LocalProof::untainted_unknown("element is not in the settled model");
        };
        let element = entry.element;
        let parent = entry.parent.clone();
        let inside_svg = entry.inside_svg;
        let node = self.boxes.get(id).copied();
        let parent_proof = parent.as_deref().map(|key| self.local_proof(key));
        if flow.is_none()
            && parent_proof
                .as_ref()
                .is_some_and(|p| p.taints == Taint::ScrollContents)
        {
            return self.scrolled_content_proof(id, node);
        }
        let without_effect = WithoutEffect {
            unmodeled: self.unmodeled_no_effect_properties(id),
            float: self.float_inapplicable(id),
            vertical_align_unproven: self.vertical_align_length_unproven(id),
        };
        if let (Some(parent), Some(parent_proof)) = (parent, parent_proof)
            && let Some(proof) = self
                .blocked_by_parent(&parent, &parent_proof.proof)
                .or_else(|| {
                    (!inside_svg && self.has_no_layout(&parent)).then(|| {
                        folded(
                            element,
                            "an ancestor was not laid out",
                            &without_effect,
                            self.scrollbar_geometry_applicable(id),
                        )
                    })
                })
        {
            return proof;
        }
        if inside_svg {
            return LocalProof::untainted_unknown("SVG content has no CSS box");
        }
        if let Some(issue) = box_resolution_issue(node)
            && !without_effect.unmodeled.contains("display")
        {
            let mut proof = LocalProof::unproven_box(issue);
            if self.only_own_width_unknown(id) {
                proof.taints = Taint::OwnWidth;
            }
            return proof;
        }
        let display = self.display_value(id);
        if let Some(proof) = self.boxless_proof(id, display, node) {
            return proof;
        }
        let (Some(display), Some(node)) = (display, node) else {
            return folded(
                element,
                "element was not laid out",
                &without_effect,
                self.scrollbar_geometry_applicable(id),
            );
        };
        if finite(node)
            && display == "inline"
            && !self.float_inapplicable(id)
            && self.broken_around_a_block(element)
            && self.split_inline_child(id).is_none()
        {
            return if self.has_empty_parts(id, element) {
                LocalProof::untainted_unknown(
                    "the rectangle of an inline box around blocks is not proven",
                )
            } else {
                LocalProof::unproven_box(
                    "the lines of an inline box broken around a block take their height from a font",
                )
            };
        }
        if let Some(reason) = self.unproven_feature(id, element, node, &without_effect) {
            return LocalProof::unproven_box(reason);
        }
        self.own_geometry_proof(id, element, node, flow, without_effect)
    }

    /// The proof of an element inside a contained scroll viewport.
    fn scrolled_content_proof(&self, id: &str, node: Option<&BoxNode>) -> LocalProof {
        if self.display(id) == Some("none") && !display_unresolved(node) {
            return LocalProof::untainted(Proof::Hidden);
        }
        LocalProof {
            proof: Proof::Unproven(
                "inside a contained scroll viewport with unverified contents".to_owned(),
            ),
            taints: Taint::ScrollContents,
        }
    }

    /// What the parent alone decides about the box of its child.
    fn blocked_by_parent(&self, parent: &str, proof: &Proof) -> Option<LocalProof> {
        match proof {
            Proof::Hidden => return Some(LocalProof::untainted(Proof::Hidden)),
            Proof::NoBox if self.fact(parent).is_some() || self.boxes.contains_key(parent) => {
                return Some(LocalProof::untainted_unknown(
                    "an ancestor's children are not laid out (display: contents)",
                ));
            }
            Proof::NoBox | Proof::Unproven(_) | Proof::Proven => {}
        }
        let issue = box_resolution_issue(self.boxes.get(parent).copied())?;
        let display_ignored = self
            .no_effect_cache
            .get(parent)
            .is_some_and(|ignored| ignored.contains("display"));
        (!display_ignored).then(|| LocalProof::untainted_unknown(format!("an ancestor's {issue}")))
    }

    /// A parent that was not laid out although its children need its box. SVG shapes have no
    /// CSS box of their own: requiring one would mistake the shape tree for missing HTML
    /// layout, and their measurements are proved separately through the outer SVG viewport.
    fn has_no_layout(&self, parent: &str) -> bool {
        self.fact(parent).is_none()
            && !self.boxes.contains_key(parent)
            && self.display_value(parent) != Some("contents")
            && self.split_inline_child(parent).is_none()
    }

    /// The proof of an element whose display gives it no box, or one that is not laid out.
    fn boxless_proof(
        &self,
        id: &str,
        display: Option<&str>,
        node: Option<&BoxNode>,
    ) -> Option<LocalProof> {
        match display? {
            "none" => Some(LocalProof::untainted(Proof::Hidden)),
            // A flattened display-contents element has no box of its own, but its children
            // were hoisted into the parent's formatting context. If the element still has a
            // suppressed layout node, that hoisting was not representable and remains a
            // layout-scope unknown instead of pretending the children are proven.
            "contents" => {
                let flattened = node.is_none() && self.fact(id).is_none();
                Some(LocalProof {
                    proof: Proof::NoBox,
                    taints: if flattened {
                        Taint::None
                    } else {
                        Taint::LayoutScope
                    },
                })
            }
            "table-column" | "table-column-group" => Some(LocalProof::unproven_box(
                "table column boxes are not laid out",
            )),
            _ => None,
        }
    }

    /// The first feature of the box whose layout is not proven.
    fn unproven_feature(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
        without_effect: &WithoutEffect,
    ) -> Option<String> {
        if !finite(node) {
            return Some("box is not finite".to_owned());
        }
        if without_effect.vertical_align_unproven {
            return Some(
                "vertical-align length outside inline replaced elements is not proven".to_owned(),
            );
        }
        if let Some(reason) = self
            .modeled_overflow_wrap_unknown(id)
            .or_else(|| self.modeled_list_marker_unknown(id, node))
        {
            return Some(reason);
        }
        (self.placeholder_may_size(element) && !self.content_sizing_clamped(id, element, node))
            .then(|| {
                "the field is as large as its placeholder, whose own style is not proven".to_owned()
            })
    }

    /// The proof of a laid-out box from its own declarations.
    fn own_geometry_proof(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
        flow: Option<scroll_flow::Contribution>,
        without_effect: WithoutEffect,
    ) -> LocalProof {
        let mut ignored = without_effect.unmodeled;
        if element.tag == "textarea" && self.content_sizing_clamped(id, element, node) {
            ignored.insert("field-sizing".to_owned());
            // CSS UI: none supplies no user-resize mechanism.
            if element
                .unmodeled_style
                .iter()
                .filter(|s| s.css_property == "resize")
                .all(|s| simple_css_keyword(&s.text).as_deref() == Some("none"))
            {
                ignored.insert("resize".to_owned());
            }
        }
        let mut geometry = Cow::Borrowed(node);
        if self.outside_image_marker_has_no_layout_effect(id, element, node) {
            geometry
                .to_mut()
                .unresolved
                .retain(|reason| !reason.starts_with("listStyleImage: list marker geometry:"));
        }
        let unknowns_without = |ignored: &BTreeSet<String>| {
            own_geometry_unknowns(
                element,
                Some(&geometry),
                self.may_scroll(id),
                ignored,
                without_effect.float,
            )
        };
        let unknowns = unknowns_without(&ignored);
        let Some((_, reason)) = unknowns.first() else {
            // The contents of a contained viewport change at any time without moving the
            // box, so its scroll extent needs its own proof.
            let taints = if self.fixed_scroll_viewport(id, element, node) {
                Taint::ScrollContents
            } else {
                Taint::None
            };
            return LocalProof {
                proof: Proof::Proven,
                taints,
            };
        };
        // During the independent content check only, verify the one unsupported height against
        // the actual contributions below.
        if matches!(unknowns.as_slice(), [(Some(sm::StyleProperty::Height), _)])
            && matches!(flow, Some(scroll_flow::Contribution::MaxContent))
        {
            return LocalProof::untainted(Proof::Proven);
        }
        let only_containment = self.query_containers.contains(id) && {
            ignored.insert("container-type".to_owned());
            unknowns_without(&ignored).is_empty()
        };
        let visual_only = unknowns.iter().all(|(property, _)| {
            matches!(
                property,
                Some(
                    sm::StyleProperty::Transform
                        | sm::StyleProperty::TransformOriginX
                        | sm::StyleProperty::TransformOriginY
                )
            )
        });
        LocalProof {
            proof: Proof::Unproven(reason.clone()),
            taints: if only_containment {
                Taint::InlineContainment
            } else if visual_only {
                Taint::Subtree
            } else {
                Taint::LayoutScope
            },
        }
    }

    pub(super) fn proven_box(&mut self, id: &str) -> Option<&'a BoxNode> {
        (self.proof(id) == Proof::Proven)
            .then(|| self.boxes.get(id).copied())
            .flatten()
    }
}
