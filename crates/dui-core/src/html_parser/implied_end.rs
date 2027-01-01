//! Start tags that end what is open: a paragraph, an item of a list and a cell of a table.

use super::HtmlRecovery;
use super::elements::is_formatting_element;
use super::foreign::Namespace;
use super::ignored::{is_special, limits_scope};
use super::tree::Parser;

/// HTML Standard §13.2.6.3, "generate implied end tags".
fn has_implied_end(tag: &str) -> bool {
    matches!(
        tag,
        "dd" | "dt" | "li" | "optgroup" | "option" | "p" | "rb" | "rp" | "rt" | "rtc"
    )
}

impl Parser {
    /// Ends the element at `position` in the stack with everything open in it. True when only
    /// implied end tags stood between.
    fn end_through(&mut self, position: usize, at: usize, clears_formatting: bool) -> bool {
        let inside = &self.stack[position + 1..];
        // A formatting element opens again behind the end. That is outside the subset.
        // The end of a cell forgets those in it, but only back to an element such as `object`.
        let keeps = |tag: &str| matches!(tag, "applet" | "marquee" | "object");
        let is_kept = !clears_formatting || inside.iter().any(|e| keeps(&e.tag));
        let reopens = is_kept && inside.iter().any(|e| is_formatting_element(&e.tag));
        let is_implied = inside.iter().all(|e| has_implied_end(&e.tag));
        if reopens {
            self.note_error(at);
        } else if !is_implied {
            self.note_recovery(at, HtmlRecovery::EndedElement);
        }
        while self.stack.len() > position {
            self.close_top(at);
        }
        is_implied
    }

    /// §13.2.6.4.7: many start tags close a `p` element in button scope.
    pub(super) fn end_paragraph(&mut self, at: usize) {
        for position in (self.fragment_depth..self.stack.len()).rev() {
            let open = &self.stack[position];
            if open.namespace != Namespace::Html || limits_scope(&open.tag) || open.tag == "button"
            {
                return;
            }
            if open.tag == "p" {
                self.implicit_paragraph_ends.push(at);
                if !self.end_through(position, at, false) {
                    self.ended_paragraphs.push(self.current_parent());
                }
                return;
            }
        }
    }

    pub(super) fn holds_ended_paragraph(&self, parent: usize) -> bool {
        self.ended_paragraphs.contains(&parent)
    }

    /// The same section: `li`, and `dd` or `dt`, end an open one. The search goes on through
    /// `address`, `div` and `p`, and stops at the other elements of the special category.
    pub(super) fn end_item(&mut self, items: &[&str], at: usize) {
        for position in (self.fragment_depth..self.stack.len()).rev() {
            let open = &self.stack[position];
            if open.namespace != Namespace::Html {
                return;
            }
            if items.contains(&open.tag.as_str()) {
                self.end_through(position, at, false);
                return;
            }
            if is_special(&open.tag) && !matches!(open.tag.as_str(), "address" | "div" | "p") {
                return;
            }
        }
    }

    /// §13.2.6.4.15: a part of a table that starts inside a cell ends the cell. That also
    /// forgets the formatting elements in it.
    pub(super) fn end_cell(&mut self, at: usize) {
        for position in (self.fragment_depth..self.stack.len()).rev() {
            match self.stack[position].tag.as_str() {
                _ if self.stack[position].namespace != Namespace::Html => {}
                "td" | "th" => {
                    self.end_through(position, at, true);
                    return;
                }
                "table" | "template" | "html" => return,
                _ => {}
            }
        }
    }
}
