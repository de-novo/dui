//! Collapses the white space of the collected characters, across the boxes they are in.

use super::{items::InlineChar, white_space::wrapping_space};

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
}

pub(super) fn collapse_across_boxes(chars: Vec<InlineChar>) -> Vec<InlineChar> {
    let mut collapsed = Collapsed::default();
    for part in chars {
        collapsed.add(part);
    }
    let Collapsed {
        mut chars,
        ends_with_collapsible,
        ..
    } = collapsed;
    // A collapsible space at the end of the content hangs even when box edges follow it.
    if ends_with_collapsible && let Some(space) = chars.iter().rposition(|part| part.edge.is_none())
    {
        chars.remove(space);
    }
    chars
}
