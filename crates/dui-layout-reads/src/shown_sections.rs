//! Which sections with `contentVisibility: auto` have their contents laid out once the page
//! has been drawn for the first time, before anybody scrolls.
//!
//! CSS Containment 2 §4.1 leaves it to the browser how far from the viewport a skipped
//! section is laid out. The rule here is what Chrome 159 does, not one of the standard. It
//! decides during the first frame, while every section still has its placeholder height, and
//! lays out those that start less than [`NEAR_VIEWPORTS`] viewport heights below the top.
//! Sections that are laid out move the ones after them, but those stay laid out.

use super::{
    context::Context,
    elements::horizontal_axis,
    rects::{finite, transformed_boxes},
    style_values::style_value,
};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, BoxTree};
use std::collections::{BTreeMap, BTreeSet};

/// Measured with Chrome 159.0.8154.112 at 390x844 and 1440x920 (#2762). A section that starts
/// at exactly this distance is laid out on one page and not on another.
const NEAR_VIEWPORTS: f64 = 2.5;

/// What the layout says about the sections of a document.
#[derive(Default)]
pub(super) struct Sections {
    /// Those that start near enough. Whether that start is proven is not decided here.
    pub(super) near: BTreeSet<String>,
    /// Why each of the others stays unknown.
    pub(super) others: BTreeMap<String, String>,
}

impl Context<'_> {
    pub(super) fn sections(&self, tree: &BoxTree) -> Sections {
        let mut sections = Sections::default();
        if !self
            .facts
            .values()
            .any(|fact| fact.skipped_height.is_some())
        {
            return sections;
        }
        let transformed = transformed_boxes(&tree.root);
        let mut placeholders = 0.0;
        self.collect_sections(
            &tree.root,
            tree,
            &transformed,
            &mut placeholders,
            &mut sections,
        );
        sections
    }

    /// Goes through the boxes in document order. `placeholders` is how much taller than their
    /// contents the placeholders of the sections so far can be.
    fn collect_sections(
        &self,
        node: &BoxNode,
        tree: &BoxTree,
        transformed: &BTreeSet<&str>,
        placeholders: &mut f64,
        sections: &mut Sections,
    ) {
        if let Some(skipped) = self.fact(&node.id).and_then(|fact| fact.skipped_height) {
            let start = (node.y + *placeholders) / tree.viewport.height;
            if transformed.contains(node.id.as_str()) || !self.stands_in_page_flow(&node.id) {
                let reason = "content-visibility: auto in a box whose place in the first frame \
                              is not proven";
                sections.others.insert(node.id.clone(), reason.to_owned());
            } else if !finite(node)
                || node.x >= tree.viewport.width
                || node.x + node.width <= 0.0
                || node.y < 0.0
            {
                let reason = "content-visibility: auto beside or above the viewport";
                sections.others.insert(node.id.clone(), reason.to_owned());
            } else if start < NEAR_VIEWPORTS {
                sections.near.insert(node.id.clone());
            } else {
                sections.others.insert(
                    node.id.clone(),
                    format!(
                        "content-visibility: auto may start {start:.2} viewport heights down in \
                         the first frame, and only above {NEAR_VIEWPORTS} are the contents laid out"
                    ),
                );
            }
            let content = node.height
                - node.border.top
                - node.border.bottom
                - node.padding.top
                - node.padding.bottom;
            *placeholders += (skipped - content).max(0.0);
        }
        for child in &node.children {
            self.collect_sections(child, tree, transformed, placeholders, sections);
        }
    }

    /// Whether the box and all around it follow each other down the page as blocks, so that
    /// a taller box can only move what comes after it, and nothing cuts the box off.
    fn stands_in_page_flow(&self, id: &str) -> bool {
        use sm::StyleProperty as P;
        horizontal_axis(&self.elements, id)
            && self.chain(id).iter().all(|at| {
                let Some(entry) = self.elements.get(at) else {
                    return false;
                };
                let around = at != id;
                let has = |property| style_value(entry.element, property).is_some();
                self.fact(at).is_some_and(|fact| {
                    !fact.moved
                        && fact.inline_item.is_none()
                        && !(around && fact.skipped_height.is_some())
                }) && matches!(self.display(at), Some("block" | "flow-root"))
                    && matches!(self.position(at), "static" | "relative")
                    && !self.may_float(at)
                    && self.effective_zoom(at) == Some(1.0)
                    && !(around && [P::ColumnCount, P::ColumnWidth].into_iter().any(has))
                    && self.style_keyword(at, P::ContentVisibility) != Some("hidden")
                    && (!around || self.cuts_nothing_off(at))
            })
    }

    /// Whether the contents of the box are not clipped at its edge. The overflow of the root
    /// element, and of a `body` below a visible root, is that of the viewport
    /// (CSS Overflow 3 §3.3).
    fn cuts_nothing_off(&self, id: &str) -> bool {
        const VISIBLE: (&str, &str) = ("visible", "visible");
        let parent = |id: &str| self.elements.get(id).and_then(|e| e.parent.as_deref());
        match self.tag(id) {
            "html" => true,
            "body" => {
                self.overflow_values(id) == VISIBLE
                    || parent(id).is_some_and(|root| self.overflow_values(root) == VISIBLE)
            }
            _ => self.overflow_values(id) == VISIBLE,
        }
    }
}
