//! Finds the elements whose text cannot reach outside their own box.

use super::{
    context::Context,
    elements::{horizontal_axis, literal_text},
    rects::{EPSILON, finite},
};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, TextLineFragment};

impl Context<'_> {
    /// The elements that hold one text and nothing else, with every line inside the border
    /// box. CSS Overflow 3 §2.2 adds the content area of an inline box to the overflow of its
    /// block, not the height of its line, so a line that is lower than its font's letters can
    /// reach outside a box that holds the line itself.
    ///
    /// `content_area` gives the ascent and the descent of the first font of a line, and
    /// nothing when the width of that line is an estimate.
    pub(super) fn find_contained_texts(
        &mut self,
        mut content_area: impl FnMut(&TextLineFragment) -> Option<(f64, f64)>,
    ) {
        self.contained_texts = self
            .boxes
            .iter()
            .filter(|(id, node)| {
                self.holds_only_its_lines(id, node)
                    && node.text_lines.iter().all(|line| {
                        line_is_inside(line, node)
                            && content_area(line).is_some_and(|(ascent, descent)| {
                                line.baseline - ascent >= -EPSILON
                                    && line.baseline + descent <= node.height + EPSILON
                            })
                    })
            })
            .map(|(id, _)| id.clone())
            .collect();
    }

    /// Whether the lines of the box are the whole text of the element, which has no other
    /// contents.
    fn holds_only_its_lines(&self, id: &str, node: &BoxNode) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let element = entry.element;
        let [sm::Node::Text(text)] = element.children.as_slice() else {
            return false;
        };
        let without_spaces = |text: &str| text.split_whitespace().collect::<String>();
        !node.text_lines.is_empty()
            && node.children.is_empty()
            && finite(node)
            && element.generated_text.is_none()
            && element.generated_boxes.is_none()
            && element.shadow_root.is_none()
            && self.fact(id).is_some_and(|fact| fact.max_lines.is_none())
            && horizontal_axis(&self.elements, id)
            && literal_text(&text.parts).is_some_and(|text| {
                let lines = node.text_lines.iter().map(|line| line.text.as_str());
                without_spaces(&text) == without_spaces(&lines.collect::<String>())
            })
    }
}

fn line_is_inside(line: &TextLineFragment, node: &BoxNode) -> bool {
    [line.x, line.y, line.width, line.height, line.baseline]
        .into_iter()
        .all(f64::is_finite)
        && !line.list_marker
        && line.turn.is_none()
        && line.squeeze.is_none()
        && line.x >= -EPSILON
        && line.y >= -EPSILON
        && line.x + line.width <= node.width + EPSILON
        && line.y + line.height <= node.height + EPSILON
}
