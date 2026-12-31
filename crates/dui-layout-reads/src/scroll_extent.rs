//! Proves how far the contents of a box overflow it.

use super::{
    context::Context,
    own_geometry::may_transform_overflow,
    proof::{Proof, Taint},
    rects::{EPSILON, snap},
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;

impl<'a> Context<'a> {
    /// Collect the far edges of every descendant border box that contributes to the
    /// scrollable overflow of `id`. Returns `None` when a contribution is unproven.
    pub(super) fn overflow_extent(
        &mut self,
        id: &str,
        contained_absolute: bool,
        right: &mut Option<f64>,
        bottom: &mut Option<f64>,
        clipped: bool,
        fixed_outside: bool,
    ) -> Option<()> {
        // CSS Overflow 3 §3.3: only descendants whose containing-block chain
        // reaches this scrollport contribute. A fixed descendant can bypass
        // several positioned ancestors, but not a possible transform/filter.
        let fixed_outside = fixed_outside
            && !self.may_contain_positioned(id)
            && !self.containing_block_role_unknown(id);
        for child in self.element_children(id) {
            // Inline layout can fold a leaf into a line without giving it
            // its own box. A clipped, non-positioned leaf has no escaping
            // descendants. Never use this exception to measure the leaf itself.
            if clipped
                && !self.boxes.contains_key(&child)
                && self.position(&child) == "static"
                && self.children.get(&child).is_none_or(Vec::is_empty)
                && self.local_proof(&child).taints == Taint::None
                && !self.containing_block_role_unknown(&child)
                && self.elements.get(&child).is_some_and(|entry| {
                    !entry.inside_svg
                        && !entry
                            .element
                            .style
                            .iter()
                            .any(|d| d.property == sm::StyleProperty::Position)
                })
            {
                continue;
            }
            let proof = self.proof(&child);
            match proof {
                Proof::Hidden => continue,
                Proof::NoBox | Proof::Unproven(_) => return None,
                Proof::Proven => {}
            }
            let position = self.position(&child);
            if position == "fixed" {
                if fixed_outside {
                    continue;
                }
                return None;
            }
            if position == "absolute" && !contained_absolute {
                // An absolute descendant can escape a static clip.
                return None;
            }
            if clipped {
                // Inner ink is clipped, but positioned descendants can escape.
                let contains = contained_absolute || position != "static";
                self.overflow_extent(&child, contains, right, bottom, true, fixed_outside)?;
                continue;
            }
            let fact = self.fact(&child)?;
            if fact.moved || fact.inline_item.is_some() {
                return None;
            }
            let clips = self.clips(&child)?;
            let node = self.boxes.get(&child).copied()?;
            let entry = self.elements.get(&child)?;
            if ["input", "textarea", "select"]
                .iter()
                .any(|tag| entry.element.tag.eq_ignore_ascii_case(tag))
                || may_transform_overflow(entry.element)
            {
                return None;
            }
            let has_text = entry.has_text;
            if !clips {
                if self.bounded_text_line(&child, node, contained_absolute || position != "static")
                {
                    *right = None;
                    *bottom = bottom.map(|end| end.max(node.y + node.height));
                    continue;
                }
                if has_text && !self.contained_texts.contains(&child) {
                    return None;
                }
            }
            *right = right.map(|end| end.max(node.x + node.width));
            *bottom = bottom.map(|end| end.max(node.y + node.height));
            let contains = position != "static" || (!clips && contained_absolute);
            self.overflow_extent(&child, contains, right, bottom, clips, fixed_outside)?;
        }
        Some(())
    }

    /// `scrollWidth`/`scrollHeight` (CSSOM View §4) from proven contributions to the scrolling area.
    pub(super) fn scroll_size(
        &mut self,
        id: &str,
        node: &BoxNode,
    ) -> Option<(Option<f64>, Option<f64>)> {
        if self.local_proofs.get(id)?.taints == Taint::ScrollContents {
            return None;
        }
        let entry = self.elements.get(id)?;
        let tag = entry.element.tag.as_str();
        if entry.parent.is_none()
            || tag.eq_ignore_ascii_case("body")
            || entry.has_text
            || ["input", "textarea", "select"]
                .iter()
                .any(|candidate| tag.eq_ignore_ascii_case(candidate))
        {
            return None;
        }
        let fact = self.fact(id)?;
        // CSS Overflow 4 §continue: content after a clamp point does not extend the
        // scrollable overflow area, but Chrome 158 still counts it (a 2-line clamp of
        // four 20px lines reports scrollHeight 80). Leave the extent unknown.
        if fact.inline_item.is_some() || fact.moved || fact.max_lines.is_some() {
            return None;
        }
        let clips = self.clips(id)?;
        let padding_left = node.x + node.border.left + node.scrollbar.left;
        let padding_top = node.y + node.border.top + node.scrollbar.top;
        let client_width = (node.width
            - node.border.left
            - node.border.right
            - node.scrollbar.left
            - node.scrollbar.right)
            .max(0.0);
        let client_height = (node.height
            - node.border.top
            - node.border.bottom
            - node.scrollbar.top
            - node.scrollbar.bottom)
            .max(0.0);
        let mut right = Some(padding_left + client_width);
        let mut bottom = Some(padding_top + client_height);
        let contained = self.position(id) != "static";
        self.overflow_extent(id, contained, &mut right, &mut bottom, false, true)?;
        if clips {
            // A scroll container's scrollable overflow also covers its in-flow children's
            // margin boxes plus its end padding. Answer only when that cannot add to the
            // border-box extent.
            let content_right = padding_left + client_width - node.padding.right;
            let content_bottom = padding_top + client_height - node.padding.bottom;
            for child in self.element_children(id) {
                if self.proof(&child) == Proof::Hidden {
                    continue;
                }
                let child_fact = self.fact(&child)?;
                if matches!(self.position(&child), "absolute" | "fixed") {
                    continue;
                }
                let child_box = self.boxes.get(&child).copied()?;
                let margin_right = child_box.x + child_box.width + child_fact.margin.right;
                let margin_bottom = child_box.y + child_box.height + child_fact.margin.bottom;
                if margin_right > content_right + EPSILON
                    && (node.padding.right > EPSILON || child_fact.margin.right.abs() > EPSILON)
                {
                    right = None;
                }
                if margin_bottom > content_bottom + EPSILON
                    && (node.padding.bottom > EPSILON || child_fact.margin.bottom.abs() > EPSILON)
                {
                    bottom = None;
                }
            }
        }
        let zoom = self.effective_zoom(id)?;
        Some((
            right.map(|end| {
                snap(
                    (end - padding_left).max(client_width) / zoom,
                    padding_left / zoom,
                )
            }),
            bottom.map(|end| {
                snap(
                    (end - padding_top).max(client_height) / zoom,
                    padding_top / zoom,
                )
            }),
        ))
    }
}
