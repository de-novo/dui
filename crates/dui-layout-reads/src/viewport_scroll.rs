//! CSSOM View viewport scrolling area. A root's own client box, the
//! observer sweep estimate and a nested element's scrollport all differ.
use super::{
    context::Context,
    elements::{horizontal_axis, literal_prop},
    own_geometry::may_transform_overflow,
    proof::{Proof, Taint},
    rects::{EPSILON, round_half_up},
    style_values::style_value,
};
use dui_core::source_model as sm;
use dui_layout::BoxTree;
use serde_json::{Value, json};

impl Context<'_> {
    /// Exclude inner scroll contents from the page sweep estimate only.
    /// A positioned descendant can escape a static overflow boundary.
    /// The boundary's own box still contributes to the document.
    pub(super) fn inside_scrollport(&self, id: &str) -> bool {
        let mut current = id;
        let mut absolute = false;
        loop {
            match self.position(current) {
                "fixed" => return false,
                "absolute" => absolute = true,
                _ => {}
            }
            let Some(parent) = self.elements.get(current).and_then(|e| e.parent.as_deref()) else {
                return false;
            };
            if matches!(self.tag(parent), "body" | "html") {
                return false;
            }
            if self.position(parent) != "static" {
                absolute = false;
            }
            if !absolute
                && self.clips(parent) == Some(true)
                && self.boxes.contains_key(parent)
                && matches!(
                    self.display(parent),
                    Some(
                        "block"
                            | "flex"
                            | "grid"
                            | "inline-block"
                            | "inline-flex"
                            | "inline-grid"
                            | "flow-root"
                    )
                )
            {
                return true;
            }
            current = parent;
        }
    }

    pub(super) fn viewport_scroll(&mut self, tree: &BoxTree, out: &mut Value) -> Option<()> {
        let root = &tree.root.id;
        let html = self.elements.get(root)?;
        if html.parent.is_some() || html.element.tag != "html" || html.has_text {
            return None;
        }
        let children = self.element_children(root);
        let mut bodies = children.iter().filter(|id| self.tag(id) == "body");
        let body = bodies.next()?;
        if bodies.next().is_some()
            || self.elements.get(body)?.xpath.as_deref() != Some("/html[1]/body[1]")
            || self.proof(body) != Proof::Proven
        {
            return None;
        }

        let mut right = Some(tree.viewport.width);
        let mut bottom = Some(tree.viewport.height);
        let mut pending = vec![(root.clone(), true)];
        while let Some((id, fixed_outside)) = pending.pop() {
            match self.proof(&id) {
                Proof::Hidden => continue,
                Proof::Proven => {}
                // The field stands on a proven line and only its right edge is unknown.
                Proof::Unproven(_)
                    if self.local_proofs.get(&id)?.taints == Taint::OwnWidth
                        && self.dependency_unknown_outside(&id).is_none() =>
                {
                    let node = *self.boxes.get(&id)?;
                    right = None;
                    bottom = bottom.map(|v| v.max(node.y + node.height));
                    continue;
                }
                Proof::Unproven(_) | Proof::NoBox => return None,
            }
            let owner = &id == root || &id == body;
            let position = self.position(&id);
            if !owner && position == "fixed" && fixed_outside {
                continue;
            }
            let node = *self.boxes.get(&id)?;
            let entry = self.elements.get(&id)?;
            let el = entry.element;
            let fact = self.fact(&id)?;
            if self.local_proofs.get(&id)?.taints == Taint::ScrollContents
                || fact.moved
                || fact.inline_item.is_some()
                || !horizontal_axis(&self.elements, &id)
                || !matches!(position, "static" | "relative" | "absolute")
                || self.may_float(&id)
                || may_transform_overflow(el)
                || matches!(el.tag.as_str(), "input" | "textarea" | "select" | "svg")
                || (el.props.contains_key("dir")
                    && literal_prop(el, "dir").as_deref() != Some("ltr"))
                || style_value(el, sm::StyleProperty::WritingDirection).is_some_and(
                    |v| !matches!(v, sm::StyleValue::Keyword { value } if value == "ltr"),
                )
            {
                return None;
            }
            // Root and body overflow may propagate to the viewport. Do not
            // mistake either for an ordinary descendant clip.
            let clips = self.clips(&id)?;
            if owner && (clips || self.display(&id) != Some("block") || position != "static") {
                return None;
            }
            let far_x = node.x + node.width;
            let far_y = node.y + node.height;
            right = right.map(|v| v.max(far_x));
            bottom = bottom.map(|v| v.max(far_y));
            // Normal block flow already accounts for collapsed margins in
            // the parent's used size. A trailing margin extending beyond it
            // can depend on the formatting context. Withhold only that axis.
            if fact.margin.right < 0.0
                || (fact.margin.right > 0.0
                    && far_x + fact.margin.right > tree.root.x + tree.root.width + EPSILON
                    && self.display(&id) != Some("block"))
            {
                right = None;
            }
            if fact.margin.bottom < 0.0
                || (fact.margin.bottom > 0.0
                    && far_y + fact.margin.bottom > tree.root.y + tree.root.height + EPSILON)
            {
                bottom = None;
            }
            if clips {
                self.overflow_extent(
                    &id,
                    position != "static",
                    &mut right,
                    &mut bottom,
                    true,
                    fixed_outside,
                )?;
                continue;
            }
            if entry.has_text {
                if !self.bounded_text_line(&id, node, position != "static") {
                    return None;
                }
                right = None;
                continue;
            }
            let outside = fixed_outside
                && !self.may_contain_positioned(&id)
                && !self.containing_block_role_unknown(&id);
            pending.extend(
                self.element_children(&id)
                    .into_iter()
                    .map(|child| (child, outside)),
            );
        }
        if let Some(width) = right {
            out["viewportScrollWidth"] = json!(round_half_up(width));
        }
        if let Some(height) = bottom {
            out["viewportScrollHeight"] = json!(round_half_up(height));
        }
        Some(())
    }
}
