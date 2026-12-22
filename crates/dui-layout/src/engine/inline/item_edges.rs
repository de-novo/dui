//! The characters that stand for the edges of an inline box among those of its contents.

use super::items::{INLINE_EDGE_CLOSE, INLINE_EDGE_OPEN, InlineChar, InlineItem};
use crate::{
    engine::{bidi, style_values::keyword},
    measure::TextStyle,
    style::ComputedStyle,
};
use dui_core::source_model as sm;

pub(super) struct InlineItemEdges {
    pub(super) item: usize,
    outer: Option<usize>,
    style: TextStyle,
    start_margin: f64,
    end_margin: f64,
    start: f64,
    end: f64,
    rtl: bool,
}

impl InlineItemEdges {
    pub(super) fn of(
        item: &InlineItem,
        index: usize,
        outer: Option<usize>,
        style: &ComputedStyle,
    ) -> Self {
        let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
        let (start_margin, end_margin, start, end) = if rtl {
            let (left, right) = (item.horizontal_start, item.horizontal_end);
            (item.margin_right, item.margin_left, right, left)
        } else {
            let (left, right) = (item.horizontal_start, item.horizontal_end);
            (item.margin_left, item.margin_right, left, right)
        };
        Self {
            item: index,
            outer,
            style: item.style.clone(),
            start_margin,
            end_margin,
            start,
            end,
            rtl,
        }
    }

    /// A box with any edge has both its own ones, to tell where its contents start and end.
    fn edge(&self, ch: char, item: Option<usize>, advance: f64) -> Option<InlineChar> {
        let edges = [self.start_margin, self.end_margin, self.start, self.end];
        let own = item == Some(self.item) && edges.iter().any(|edge| *edge != 0.0);
        (advance != 0.0 || own).then(|| InlineChar {
            side: Some(bidi::Side {
                item: self.item,
                left: (ch == INLINE_EDGE_OPEN) != self.rtl,
                opens: ch == INLINE_EDGE_OPEN,
            }),
            bidi: Default::default(),
            rules: Default::default(),
            glyph: Default::default(),
            hyphen_after: None,
            edge: Some(advance),
            tab: None,
            break_all: false,
            ch,
            item,
            node_id: None,
            list_marker: false,
            style: self.style.clone(),
        })
    }

    pub(super) fn open(&self, chars: &mut Vec<InlineChar>) {
        chars.extend(self.edge(INLINE_EDGE_OPEN, self.outer, self.start_margin));
        chars.extend(self.edge(INLINE_EDGE_OPEN, Some(self.item), self.start));
    }

    pub(super) fn close(&self, chars: &mut Vec<InlineChar>) {
        chars.extend(self.edge(INLINE_EDGE_CLOSE, Some(self.item), self.end));
        chars.extend(self.edge(INLINE_EDGE_CLOSE, self.outer, self.end_margin));
    }
}
