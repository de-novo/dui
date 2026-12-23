//! A drawing around the content of its element (`content` in the model): the commands before
//! it are painted over the box's own background, those after it over its descendants, where
//! paint order also puts foreground layers. A box split over lines gets the drawing in each
//! part, as it gets its background.

use super::{
    drawing::{self, Mode, Part, content_box},
    fragment_parts,
    painter::{SharedPainter, hidden},
    style_values::keyword,
};
use crate::paint_order::Painted;
use dui_layout::BoxNode;
use gpui::{App, Corners, Window};
use serde_json::Value;

impl<'a> SharedPainter<'a> {
    /// The model node of a box whose drawing leaves its content to the page.
    pub(super) fn drawing_around(&self, node: &BoxNode) -> Option<&'a Value> {
        let entry = self.context.nodes.get(&node.id)?;
        (drawing::mode(entry) == Some(Mode::Around)).then_some(entry)
    }

    pub(super) fn paint_drawing_side(
        &self,
        of: &Painted<'a>,
        part: Part,
        window: &mut Window,
        cx: &App,
    ) {
        let node = of.node;
        let Some(entry) = self.drawing_around(node) else {
            return;
        };
        let values = self.values(node);
        if hidden(&values) {
            return;
        }
        let clone = keyword(&values, "boxDecorationBreak") == Some("clone");
        let parts: Vec<_> = if node.inline_fragments.is_empty() {
            vec![content_box(node)]
        } else {
            (0..node.inline_fragments.len())
                .map(|index| content_box(&fragment_parts::inline_part(node, index, clone).0))
                .collect()
        };
        for area in parts {
            let place = (area, of.opacity);
            let picture = (node, entry, part);
            if let Some((image, draw)) = drawing::image(self, picture, &values, place, (window, cx))
            {
                crate::transform::image(window, area, draw, Corners::default(), image);
            }
        }
    }
}
