//! What an end tag closes, and the unmatched ends with a proven effect.

use super::HtmlRecovery;
use super::elements::{
    is_formatting_element, is_head_content_element, is_optional_end_tag, is_p_closing_tag,
    is_rawtext_element, is_rcdata_element, is_void_element,
};
use super::foreign::Namespace;
use super::tree::Parser;

impl Parser {
    // In body, a stray paragraph end creates an empty paragraph. A fragment
    // directly inside a paragraph has no open paragraph to close.
    // Never infer scope through a table, template or foreign integration point.
    fn recover_paragraph_end(&mut self, at: usize) -> bool {
        let parent = self.current_parent();
        let paragraph_context =
            self.stack.len() == self.fragment_depth && self.nodes[parent].tag() == Some("p");
        if (paragraph_context || self.holds_ended_paragraph(parent))
            && self.allows_implied_paragraph()
        {
            self.insert_synthetic_html_element("p", parent, at, false);
            self.note_recovery(at, HtmlRecovery::ImpliedParagraph);
            return true;
        }
        // A paragraph can contain several sibling blocks with intervening
        // text. Only a recorded implicit close can start this sequence.
        let mut siblings = self.nodes[parent]
            .children
            .iter()
            .rev()
            .map(|&i| &self.nodes[i]);
        let Some(last) = siblings.next() else {
            return false;
        };
        if last.end != at {
            return false;
        }
        // Closed phrasing elements and text after the block stay siblings.
        // No active formatting element may cross the unmatched end tag.
        let block = std::iter::once(last)
            .chain(siblings.by_ref())
            .find_map(|n| n.tag().filter(|name| !is_formatting_element(name)));
        if !block
            .is_some_and(|name| is_p_closing_tag(name) && !matches!(name, "p" | "table" | "form"))
        {
            return false;
        }
        let Some(paragraph) = siblings.find(|n| n.tag() == Some("p")) else {
            return false;
        };
        if paragraph.start == paragraph.end
            || self
                .implicit_paragraph_ends
                .binary_search(&paragraph.end)
                .is_err()
            || !self.allows_implied_paragraph()
        {
            return false;
        }
        self.insert_synthetic_html_element("p", parent, at, false);
        self.note_recovery(at, HtmlRecovery::ImpliedParagraph);
        true
    }

    fn allows_implied_paragraph(&self) -> bool {
        self.stack.iter().any(|e| Some(e.index) == self.body_index)
            && !self.stack.iter().any(|e| {
                e.namespace != Namespace::Html
                    || is_formatting_element(&e.tag)
                    || matches!(
                        e.tag.as_str(),
                        "table"
                            | "template"
                            | "select"
                            | "button"
                            | "object"
                            | "applet"
                            | "marquee"
                            | "frameset"
                    )
            })
    }

    // In body, an ordinary unmatched end tag is ignored. A subsequent
    // block end pops the intervening inline element. Prove those two
    // operations together, without inferring which tag the author meant.
    fn can_ignore_flow_end(&self, tag: &str) -> bool {
        let [html, body, blocks @ .., leaf] = self.stack.as_slice() else {
            return false;
        };
        Some(html.index) == self.html_index
            && Some(body.index) == self.body_index
            && !blocks.is_empty()
            && blocks.iter().all(|entry| {
                entry.namespace == Namespace::Html
                    && matches!(
                        entry.tag.as_str(),
                        "div"
                            | "section"
                            | "main"
                            | "article"
                            | "aside"
                            | "header"
                            | "footer"
                            | "nav"
                            | "figure"
                            | "figcaption"
                    )
            })
            && leaf.namespace == Namespace::Html
            && matches!(
                leaf.tag.as_str(),
                "canvas" | "span" | "time" | "label" | "output" | "meter" | "progress" | "mark"
            )
            && self.nodes[leaf.index].children.is_empty()
            && !tag.is_empty()
            && tag.bytes().all(|b| b.is_ascii_lowercase())
            && !is_formatting_element(tag)
            && !is_optional_end_tag(tag)
            && !is_void_element(tag)
            && !is_p_closing_tag(tag)
            && !is_head_content_element(tag)
            && !is_rawtext_element(tag)
            && !is_rcdata_element(tag)
            && !matches!(
                tag,
                "applet" | "button" | "marquee" | "object" | "select" | "svg" | "math" | "frameset"
            )
    }

    pub(super) fn process_end_tag(&mut self, tag: String, token_start: usize, token_end: usize) {
        if self.ignores_end_tag(&tag) {
            // The text around the tag stays one text.
            if !self.has_pending_text() && self.can_ignore_flow_end(&tag) {
                self.pending_ignored_end = Some(token_start);
            } else {
                self.note_recovery(token_start, HtmlRecovery::IgnoredTag);
            }
            return;
        }
        self.flush_text();
        let ends_raw_capture = self.raw_capture.as_ref().is_some_and(|capture| {
            self.nodes[capture.element]
                .tag()
                .is_some_and(|capture_tag| capture_tag.to_ascii_lowercase() == tag)
        });
        if ends_raw_capture {
            self.finish_raw_capture(token_start);
        }

        let mut match_pos = None;
        for index in (self.fragment_depth..self.stack.len()).rev() {
            if self.stack[index].tag.to_ascii_lowercase() == tag {
                match_pos = Some(index);
                break;
            }
            if self.stack[index].tag == "template" {
                break;
            }
        }
        let Some(match_pos) = match_pos else {
            if tag == "p" && self.recover_paragraph_end(token_start) {
                return;
            }
            self.note_error(token_start);
            return;
        };
        if let Some(at) = self.pending_ignored_end.take() {
            if match_pos + 2 == self.stack.len() {
                self.note_recovery(at, HtmlRecovery::IgnoredFlowEnd);
                self.close_top(token_start);
            } else {
                self.note_error(at);
            }
        }
        if is_formatting_element(&tag) && match_pos + 1 != self.stack.len() {
            // Crossing a formatting element requires the adoption agency algorithm.
            self.note_error(token_start);
        }
        if let Some(body) = self.body_index
            && matches!(tag.as_str(), "body" | "html")
            && self.nodes[body].tag() == Some("body")
            && self.stack_contains(body)
        {
            self.body_end = Some(self.current_parent());
        }
        for index in (match_pos + 1..self.stack.len()).rev() {
            if !is_optional_end_tag(&self.stack[index].tag) {
                self.note_error(token_start);
            }
            self.close_top(token_start);
        }
        self.close_top(token_end);
    }
}
