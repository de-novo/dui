//! The `html`, `head` and `body` elements a document may leave out.

use super::elements::{is_head_content_element, is_html_whitespace_char, is_optional_end_tag};
use super::foreign::Namespace;
use super::tree::{Parser, StackEntry};
use super::{HtmlNode, HtmlNodeKind};

impl Parser {
    /// Opens the element that the markup of a fragment stands in, and answers its index.
    pub(super) fn open_fragment(&mut self, context: &str) -> usize {
        self.close_head_for_body(0);
        let html = self.ensure_html_element(0);
        let body = self.insert_synthetic_html_element("body", html, 0, true);
        self.body_index = Some(body);
        if context == "body" {
            return body;
        }
        let element = self.insert_synthetic_html_element(context, body, 0, true);
        self.start_raw_text(context, element, 0);
        element
    }

    pub(super) fn insert_synthetic_html_element(
        &mut self,
        tag: &str,
        parent: usize,
        at: usize,
        push: bool,
    ) -> usize {
        let index = self.nodes.len();
        self.nodes.push(HtmlNode {
            kind: HtmlNodeKind::Element {
                namespace: Namespace::Html,
                tag: tag.into(),
                attrs: Vec::new(),
                start_tag_start: at,
                start_tag_end: at,
                raw_text_range: None,
                self_closing: false,
            },
            start: at,
            end: at,
            children: Vec::new(),
        });
        self.nodes[parent].children.push(index);
        if push {
            self.stack.push(StackEntry {
                index,
                tag: tag.into(),
                namespace: Namespace::Html,
                html_integration_point: false,
            });
        }
        index
    }

    pub(super) fn ensure_html_element(&mut self, at: usize) -> usize {
        if let Some(index) = self.html_index {
            return index;
        }
        let index = self.insert_synthetic_html_element("html", 0, at, true);
        self.html_index = Some(index);
        index
    }

    pub(super) fn ensure_open_head_element(&mut self, at: usize) {
        let html = self.ensure_html_element(at);
        if let Some(head) = self.head_index {
            if !self.stack_contains(head) {
                // Late metadata is reinserted through the standard's head-element pointer.
                // That relocation outside source order is outside the supported subset.
                self.note_error(at);
            }
            return;
        }
        let head = self.insert_synthetic_html_element("head", html, at, true);
        self.head_index = Some(head);
    }

    /// HTML Standard §13.2.6.4.6: metadata, a style or a script after the end of the head still
    /// goes into it. The head is on the stack for this one element only, see `leave_late_head`.
    fn reopen_head(&mut self) -> bool {
        let is_after_head = self
            .html_index
            .is_some_and(|html| self.stack_contains(html));
        let Some(index) = self.head_index.filter(|_| is_after_head) else {
            return false;
        };
        self.stack.push(StackEntry {
            index,
            tag: "head".into(),
            namespace: Namespace::Html,
            html_integration_point: false,
        });
        self.is_late_head = true;
        true
    }

    pub(super) fn leave_late_head(&mut self) {
        if std::mem::take(&mut self.is_late_head) {
            self.stack
                .retain(|entry| Some(entry.index) != self.head_index);
        }
    }

    pub(super) fn close_head_for_body(&mut self, at: usize) {
        let html = self.ensure_html_element(at);
        let Some(head) = self.head_index else {
            let head = self.insert_synthetic_html_element("head", html, at, false);
            self.head_index = Some(head);
            return;
        };
        while self.stack_contains(head) {
            let Some((top_index, top_optional)) = self
                .stack
                .last()
                .map(|entry| (entry.index, is_optional_end_tag(&entry.tag)))
            else {
                break;
            };
            if top_index != head && !top_optional {
                self.note_error(at);
            }
            self.close_top(at);
            if top_index == head {
                break;
            }
        }
    }

    pub(super) fn ensure_open_body_element(&mut self, at: usize) {
        let html = self.ensure_html_element(at);
        self.close_head_for_body(at);
        if let Some(body) = self.body_index {
            if !self.stack_contains(body) {
                // The standard's after-body modes reprocess content in the body rather
                // than creating a second body. Re-entering the same source node preserves
                // that browser-visible tree without treating the common trailing-script
                // shape as unsupported reconstruction.
                if let Some(html) = self.html_index
                    && !self.stack_contains(html)
                {
                    self.stack.push(StackEntry {
                        index: html,
                        tag: "html".into(),
                        namespace: Namespace::Html,
                        html_integration_point: false,
                    });
                }
                let tag = self.nodes[body].tag().unwrap_or("body").to_owned();
                self.stack.push(StackEntry {
                    index: body,
                    tag,
                    namespace: Namespace::Html,
                    html_integration_point: false,
                });
            }
            return;
        }
        let body = self.insert_synthetic_html_element("body", html, at, true);
        self.body_index = Some(body);
    }

    // Flow content in a head template belongs to its fragment. Inserting an
    // implicit document body here would move that content outside the template.
    fn in_head_template(&self) -> bool {
        self.body_index.is_none()
            && self
                .stack
                .iter()
                .rev()
                .any(|entry| entry.namespace == Namespace::Html && entry.tag == "template")
    }

    pub(super) fn prepare_document_insertion_for_start(&mut self, tag: &str, at: usize) {
        if self.in_head_template() {
            return;
        }
        if tag == "html" {
            if self.html_index.is_some() {
                self.note_error(at);
            }
            return;
        }
        if tag == "head" {
            self.ensure_html_element(at);
            if self.head_index.is_some() || self.body_index.is_some() {
                self.note_error(at);
            }
            return;
        }

        self.ensure_html_element(at);
        if matches!(tag, "body" | "frameset") {
            if self.body_index.is_some() {
                self.note_error(at);
            }
            self.close_head_for_body(at);
            return;
        }

        if self.body_index.is_none() && is_head_content_element(tag) {
            let head_open = self
                .head_index
                .is_some_and(|head| self.stack_contains(head));
            if self.head_index.is_none() || head_open {
                self.ensure_open_head_element(at);
                return;
            }
            self.note_error(at);
            if tag != "noscript" && self.reopen_head() {
                return;
            }
        }
        self.ensure_open_body_element(at);
    }

    pub(super) fn finish_document_structure(&mut self) {
        let at = self.input_len;
        let html = self.ensure_html_element(at);
        if self.head_index.is_none() {
            let head = self.insert_synthetic_html_element("head", html, at, false);
            self.head_index = Some(head);
        }
        if self.body_index.is_none() {
            self.close_head_for_body(at);
            let body = self.insert_synthetic_html_element("body", html, at, false);
            self.body_index = Some(body);
        }
    }

    /// Where a text belongs. None for blank text that the standard ignores.
    pub(super) fn text_parent(&mut self, text: &str, at: usize) -> Option<usize> {
        let open = |index: Option<usize>| index.is_some_and(|index| self.stack_contains(index));
        if text.chars().all(is_html_whitespace_char) {
            if open(self.head_index) || open(self.body_index) {
                return Some(self.current_parent());
            }
            // HTML Standard §13.2.6.4.19 and §13.2.6.4.22: blank text after the body goes on
            // in the element that was open at its end.
            if self.body_index.is_some() {
                return self.body_end;
            }
            // §13.2.6.4.6: after the head it is a child of the root element. Before the head,
            // §13.2.6.4.2 and §13.2.6.4.3 ignore it.
            return self.head_index.and(self.html_index);
        }
        if self.raw_capture.is_none() && !self.in_head_template() {
            // Character content outside raw-text/RCDATA head elements belongs in body. This
            // synthesizes the measured optional document structure instead of marking it unknown.
            self.ensure_open_body_element(at);
        }
        Some(self.current_parent())
    }
}
