//! Layout and paint containment protect the viewport from unknown descendants.
//! Remove that barrier only as a unit, before caching any dependency proofs.
//! The normal overflow walker still checks both axes and the worker separately
//! verifies scroll requests, movement and the lifetime of the offset.
use super::{
    context::Context,
    elements::horizontal_axis,
    proof::{LocalProof, Proof, Taint},
    style_values::{keyword_is_auto, style_value},
    unmodeled_values::simple_css_keyword,
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use sm::{LengthUnit, StyleProperty as P, StyleValue as V};
use std::collections::BTreeSet;

pub(super) enum Contribution {
    Ordinary,
    MaxContent,
}

fn px(value: Option<&V>) -> Option<f64> {
    match value {
        Some(V::Length {
            unit: LengthUnit::Px,
            value,
        }) if value.is_finite() && *value >= 0.0 => Some(*value),
        _ => None,
    }
}

fn full(value: Option<&V>) -> bool {
    matches!(
        value,
        Some(V::Length {
            unit: LengthUnit::Percent,
            value: 100.0
        })
    )
}

impl Context<'_> {
    pub(super) fn verify_scroll_flows(&mut self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        let roots = self
            .local_proofs
            .iter()
            .filter(|(_, p)| p.proof == Proof::Proven && p.taints == Taint::ScrollContents)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for root in roots {
            if let Some(verified) = self.scroll_flow(&root) {
                ids.insert(root.clone());
                ids.extend(verified.iter().map(|(k, _)| k.clone()));
                self.local_proofs.extend(verified);
                if let Some(p) = self.local_proofs.get_mut(&root) {
                    p.taints = Taint::None;
                }
            }
        }
        ids
    }

    // Stage the entire proof. One floating, skipped, intrinsically sized or
    // out-of-flow contribution must not release even the earlier rectangles.
    fn scroll_flow(&mut self, root: &str) -> Option<Vec<(String, LocalProof)>> {
        let mut pending = self.element_children(root);
        if self.elements[root].has_text
            || pending.is_empty()
            || self.style_keyword(root, P::WritingDirection) == Some("rtl")
        {
            return None;
        }
        let mut proven = Vec::new();
        while let Some(id) = pending.pop() {
            let entry = self.elements.get(&id)?;
            let parent = entry.parent.as_deref()?;
            let node = *self.boxes.get(&id)?;
            let fact = self.fact(&id)?;
            let style = |p| style_value(entry.element, p);
            if self.box_parents.get(&id).map(String::as_str) != Some(parent)
                || !matches!(
                    entry.element.tag.as_str(),
                    "div" | "section" | "main" | "article" | "header" | "footer" | "aside" | "nav"
                )
                || self.position(&id) != "static"
                || self.may_float(&id)
                || fact.moved
                || fact.inline_item.is_some()
                || !horizontal_axis(&self.elements, &id)
                || self.style_keyword(&id, P::WritingDirection) == Some("rtl")
                || entry
                    .element
                    .style
                    .iter()
                    .any(|s| s.when.is_some() && dui_layout::property_affects_geometry(s.property))
                || [
                    P::AspectRatio,
                    P::ColumnWidth,
                    P::ColumnCount,
                    P::MaxHeight,
                    P::Order,
                ]
                .into_iter()
                .any(|p| style(p).is_some())
                || [P::MarginStart, P::MarginEnd, P::MarginTop, P::MarginBottom]
                    .into_iter()
                    .any(|p| style(p).is_some() && px(style(p)) != Some(0.0))
                || !(keyword_is_auto(style(P::Width))
                    || full(style(P::Width))
                    || px(style(P::Width)).is_some())
                || (entry.has_text && self.clips(&id) != Some(true))
            {
                return None;
            }
            let contribution = match self.display(&id) {
                Some("block") if px(style(P::Height)).is_some() => Contribution::Ordinary,
                Some("flex") if parent == root && self.fixed_row_column_height(root, &id, node) => {
                    if keyword_is_auto(style(P::Height)) {
                        Contribution::Ordinary
                    } else {
                        Contribution::MaxContent
                    }
                }
                _ => return None,
            };
            let proof = self.check_local_box(&id, Some(contribution));
            if proof.proof != Proof::Proven || proof.taints != Taint::None {
                return None;
            }
            pending.extend(self.element_children(&id));
            proven.push((id, proof));
        }
        Some(proven)
    }

    // A non-wrapping column of inflexible pixel rows has the same automatic
    // and max-content block size. Check the gap, edges and percentage floor
    // against the used boxes. Never use this equality for text advances,
    // remembered sizes or a height coupled to an indefinite ancestor.
    fn fixed_row_column_height(&self, root: &str, id: &str, node: &BoxNode) -> bool {
        let e = self.elements[id].element;
        let style = |p| style_value(e, p);
        let Some(port) = self.boxes.get(root) else {
            return false;
        };
        let height = style(P::Height);
        // The union model represents `max-content` as a size keyword since #1561;
        // legacy expanded models keep the unresolved text form. Both state the
        // same intrinsic constraint the row-structure equality below discharges.
        let intrinsic = matches!(height, Some(V::Unresolved { text, refinement: None, .. }) if simple_css_keyword(text).as_deref() == Some("max-content"))
            || matches!(height, Some(V::Keyword { value }) if value == "max-content");
        if !(keyword_is_auto(height) || intrinsic)
            || !matches!(
                self.style_keyword(id, P::AlignItems),
                None | Some("stretch" | "normal")
            )
            || self.style_keyword(id, P::Direction) != Some("column")
            || !matches!(self.style_keyword(id, P::Wrap), None | Some("nowrap"))
            || !matches!(
                self.style_keyword(id, P::JustifyContent),
                None | Some("normal" | "start" | "flex-start")
            )
            || self.style_keyword(id, P::BoxSizing) != Some("border-box")
            || self.elements[id].has_text
            || self.may_scroll(id)
        {
            return false;
        }
        let floor = match style(P::MinHeight) {
            None => 0.0,
            value if full(value) => {
                port.height
                    - port.border.top
                    - port.border.bottom
                    - port.padding.top
                    - port.padding.bottom
            }
            value => match px(value) {
                Some(v) => v,
                None => return false,
            },
        };
        let gap = match style(P::RowGap).or_else(|| style(P::Gap)) {
            None => 0.0,
            value => match px(value) {
                Some(v) => v,
                None => return false,
            },
        };
        let mut size = node.padding.top + node.border.top;
        let Some(rows) = self.children.get(id) else {
            return false;
        };
        for (i, row) in rows.iter().enumerate() {
            let item = self.elements[row].element;
            let Some(b) = self.boxes.get(row) else {
                return false;
            };
            let prop = |p| style_value(item, p);
            if i > 0 {
                size += gap;
            }
            if self.display(row) != Some("block")
                || !keyword_is_auto(prop(P::AlignSelf))
                || !keyword_is_auto(prop(P::FlexBasis))
                || !matches!(prop(P::Grow), None | Some(V::Number { value: 0.0 }))
                || !matches!(prop(P::Shrink), Some(V::Number { value: 0.0 }))
                || self.style_keyword(row, P::BoxSizing) != Some("border-box")
                || px(prop(P::Height)) != Some(b.height)
                || node.y + size != b.y
            {
                return false;
            }
            size += b.height;
        }
        node.height == (size + node.padding.bottom + node.border.bottom).max(floor)
    }
}
