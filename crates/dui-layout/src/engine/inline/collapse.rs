//! Collapses the white space of the collected characters, across the boxes they are in.

use super::{
    items::{InlineChar, InlineItem},
    white_space::wrapping_space,
};
use crate::engine::shared_style::SharedStyle;

#[derive(Default)]
struct Collapsed {
    chars: Vec<InlineChar>,
    pending_space: Option<InlineChar>,
    // Box edges are invisible to white space collapsing (CSS Text 3 §4.1.1): only text
    // before a space decides whether it collapses.
    has_text: bool,
    ends_with_collapsible: bool,
}

impl Collapsed {
    /// Adds the space that waited for more text. Returns whether there was one.
    fn end_space(&mut self) -> bool {
        let space = self.pending_space.take();
        let ended = space.is_some();
        self.chars.extend(space);
        ended
    }

    fn text(&mut self, part: InlineChar) {
        self.end_space();
        self.chars.push(part);
        self.has_text = true;
        self.ends_with_collapsible = false;
    }

    fn space(&mut self, mut part: InlineChar) {
        if self.has_text && !self.ends_with_collapsible && self.pending_space.is_none() {
            part.ch = ' ';
            self.pending_space = Some(part);
        }
    }

    fn add(&mut self, part: InlineChar) {
        if part.edge.is_some() {
            if self.end_space() {
                self.ends_with_collapsible = true;
            }
            self.chars.push(part);
            return;
        }
        // The white space of an annotation is its own.
        if part.glyph.annotation {
            self.chars.push(part);
            return;
        }
        let preserve_spaces = matches!(
            part.style.white_space.as_str(),
            "pre" | "pre-wrap" | "break-spaces"
        );
        let preserve_newlines =
            part.node_id.is_none() || preserve_spaces || part.style.white_space == "pre-line";
        let preserved = if matches!(part.ch, '\n' | '\r') {
            preserve_newlines
        } else {
            preserve_spaces || !wrapping_space(part.ch)
        };
        if preserved {
            self.text(part);
        } else {
            self.space(part);
        }
    }

    /// Removes the space at the end of the content, which hangs even when box edges follow it.
    fn finish(self) -> Vec<InlineChar> {
        let mut chars = self.chars;
        if self.ends_with_collapsible
            && let Some(space) = chars.iter().rposition(|part| part.edge.is_none())
        {
            chars.remove(space);
        }
        chars
    }

    /// Adds an atomic box, which the text around it sees as one character that is no space.
    fn atomic(&mut self, contents: Vec<InlineChar>) {
        self.end_space();
        self.chars.extend(contents);
        self.has_text = true;
        self.ends_with_collapsible = false;
    }
}

/// An atomic box that is being read.
struct Open {
    item: usize,
    style: SharedStyle,
    contents: Collapsed,
}

/// The atomic boxes a character is in, the innermost first.
fn atomic_boxes(items: &[InlineItem], part: &InlineChar) -> Vec<usize> {
    let atomic = |item: &usize| items[*item].atomic;
    std::iter::successors(part.item, |item| items[*item].container)
        .filter(atomic)
        .collect()
}

/// Ends the innermost open box. A box that held nothing but white space keeps its place.
fn close(open: &mut Vec<Open>, block: &mut Collapsed) {
    let Some(ended) = open.pop() else {
        return;
    };
    let mut contents = ended.contents.finish();
    if contents.is_empty() {
        contents.push(InlineChar::mark('\u{fffc}', Some(ended.item), ended.style));
    }
    open.last_mut()
        .map_or(block, |outer| &mut outer.contents)
        .atomic(contents);
}

/// Collapses the text of the block across its inline boxes. An atomic box is a formatting
/// context of its own (CSS Display 3 §2.4), so its spaces and those around it do not meet.
pub(super) fn collapse_across_boxes(
    items: &[InlineItem],
    chars: Vec<InlineChar>,
) -> Vec<InlineChar> {
    let mut block = Collapsed::default();
    let mut open: Vec<Open> = Vec::new();
    for part in chars {
        let mut boxes = atomic_boxes(items, &part);
        boxes.reverse();
        let same = (open.iter().zip(&boxes))
            .take_while(|(open, item)| open.item == **item)
            .count();
        while open.len() > same {
            close(&mut open, &mut block);
        }
        open.extend(boxes[same..].iter().map(|item| Open {
            item: *item,
            style: items[*item].style.clone(),
            contents: Collapsed::default(),
        }));
        open.last_mut()
            .map_or(&mut block, |inner| &mut inner.contents)
            .add(part);
    }
    while !open.is_empty() {
        close(&mut open, &mut block);
    }
    block.finish()
}
