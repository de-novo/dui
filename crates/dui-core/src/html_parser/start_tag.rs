//! What a start tag closes, opens and inserts.

use super::doctype::ascii_eq;
use super::elements::{
    is_foreign_content_breakout, is_formatting_element, is_p_closing_tag, is_rawtext_element,
    is_rcdata_element, is_void_element,
};
use super::foreign::{Namespace, adjust_foreign_attributes, adjust_svg_tag_name};
use super::ignored::is_table_part;
use super::tree::{Parser, RawCapture, RawCaptureKind, StackEntry};
use super::{HtmlAttribute, HtmlDocumentMode, HtmlNode, HtmlNodeKind, HtmlRecovery};
use crate::html_tokenizer::{HtmlTokenizerAttribute, HtmlTokenizerState};

impl Parser {
    fn apply_implicit_closures(&mut self, incoming: &str, tag_start: usize) {
        if self.stack.len() <= self.fragment_depth || self.current_namespace() != Namespace::Html {
            return;
        }
        if is_p_closing_tag(incoming) && self.formatting_element_crosses_p_scope() {
            // Reconstructing active formatting elements after closing `p` requires the
            // adoption-agency/list-of-active-formatting-elements machinery. Mark the input
            // as recovered rather than treating the simple nesting as a browser-equivalent tree.
            self.note_error(tag_start);
        }
        if incoming == "body" || incoming == "frameset" {
            if let Some(entry) = self.stack.last()
                && entry.tag == "head"
            {
                self.close_top(tag_start);
            }
            return;
        }
        if let Some(entry) = self.stack.last()
            && entry.tag == "colgroup"
            && incoming != "col"
            && incoming != "template"
        {
            self.close_top(tag_start);
        }
        if is_table_part(incoming) {
            self.end_cell(tag_start);
        }
        match incoming {
            "li" => self.end_item(&["li"], tag_start),
            "dt" | "dd" => self.end_item(&["dt", "dd"], tag_start),
            _ => {}
        }
        // A table stays in the paragraph in quirks mode, also by §13.2.6.4.7.
        let stays = incoming == "table" && self.document_mode == Some(HtmlDocumentMode::Quirks);
        if is_p_closing_tag(incoming) && !stays {
            self.end_paragraph(tag_start);
        }
        match incoming {
            "option" => self.close_same_scope(&["option"], &["select", "template"], tag_start),
            "optgroup" => {
                self.close_same_scope(&["option", "optgroup"], &["select", "template"], tag_start);
            }
            // HTML §13.2.6.4.7: a rule in the list of a select stands between its options.
            "hr" if self.stack.iter().any(|entry| entry.tag == "select") => {
                self.close_same_scope(&["option", "optgroup"], &["select", "template"], tag_start);
            }
            "rp" | "rt" => self.close_same_scope(&["rp", "rt"], &["ruby", "template"], tag_start),
            "col"
                if self
                    .stack
                    .last()
                    .is_some_and(|entry| entry.tag == "colgroup") => {}
            "caption" | "colgroup" | "col" | "thead" | "tbody" | "tfoot" => self.close_same_scope(
                &["td", "th", "tr", "thead", "tbody", "tfoot", "colgroup"],
                &["table", "template"],
                tag_start,
            ),
            "tr" => self.close_same_scope(
                &["td", "th", "tr", "colgroup"],
                &["table", "thead", "tbody", "tfoot", "template"],
                tag_start,
            ),
            "td" | "th" => self.close_same_scope(
                &["td", "th"],
                &["tr", "table", "thead", "tbody", "tfoot", "template"],
                tag_start,
            ),
            _ => {}
        }
    }

    fn formatting_element_crosses_p_scope(&self) -> bool {
        let mut formatting_seen = false;
        for entry in self.stack.iter().rev() {
            if formatting_seen && entry.tag == "p" {
                return true;
            }
            if is_formatting_element(&entry.tag) {
                formatting_seen = true;
            }
            if matches!(
                entry.tag.as_str(),
                "applet"
                    | "button"
                    | "caption"
                    | "html"
                    | "marquee"
                    | "object"
                    | "table"
                    | "td"
                    | "template"
                    | "th"
            ) {
                break;
            }
        }
        false
    }

    fn close_same_scope(&mut self, closable: &[&str], barriers: &[&str], end: usize) {
        while self.stack.len() > self.fragment_depth
            && let Some(top) = self.stack.last()
        {
            if barriers.contains(&top.tag.as_str()) {
                break;
            }
            if closable.contains(&top.tag.as_str()) {
                self.close_top(end);
            } else {
                break;
            }
        }
    }

    fn detect_table_start_tag(&mut self, tag: &str, at: usize) {
        let Some(top) = self.stack.last() else {
            return;
        };
        // HTML permits omitting these start tags. A real row or column
        // opens its group before insertion, so every consumer sees the same
        // parent, including CSS child combinators and runtime element paths.
        if top.namespace == Namespace::Html && top.tag == "table" && matches!(tag, "tr" | "col") {
            let group = if tag == "tr" { "tbody" } else { "colgroup" };
            self.insert_synthetic_html_element(group, top.index, at, true);
            return;
        }
        let allowed = match top.tag.as_str() {
            "table" => matches!(
                tag,
                "caption"
                    | "colgroup"
                    | "col"
                    | "tbody"
                    | "tfoot"
                    | "thead"
                    | "tr"
                    | "script"
                    | "style"
                    | "template"
            ),
            "tbody" | "thead" | "tfoot" => matches!(tag, "tr" | "script" | "template"),
            "tr" => matches!(tag, "td" | "th" | "script" | "template"),
            _ => return,
        };
        if !allowed {
            // Foster parenting would relocate this node outside the table. The supported
            // subset keeps the source order but marks the document incomplete instead of
            // claiming browser-equivalent structure.
            self.note_error(at);
        }
    }

    pub(super) fn process_start_tag(
        &mut self,
        token_name: String,
        token_attrs: Vec<HtmlTokenizerAttribute>,
        self_closing: bool,
        token_start: usize,
        token_end: usize,
    ) {
        // A fragment has no actual column group or head to pop and reprocess
        // the token outside. Keep the context for the following tokens.
        if (self.at_fragment_context("colgroup")
            && !matches!(token_name.as_str(), "col" | "template"))
            || (self.at_fragment_context("head") && token_name == "frameset")
        {
            self.note_recovery(token_start, HtmlRecovery::IgnoredTag);
            return;
        }
        if self.ignores_structure_tag(&token_name, token_start)
            || self.ignores_table_part(&token_name, token_start)
        {
            return;
        }
        self.flush_text();
        if self.joins_open_structure(&token_name, &token_attrs, token_start) {
            return;
        }
        self.prepare_document_insertion_for_start(&token_name, token_start);
        self.apply_implicit_closures(&token_name, token_start);
        // In a fragment, a row or section selects the insertion mode but is
        // not in table scope. After closing real children, ignore a wrapper
        // that would have to close that context. A cell can start a new row.
        if self.stack.len() == self.fragment_depth
            && let Some(top) = self.stack.last()
            && matches!(top.tag.as_str(), "tr" | "tbody" | "thead" | "tfoot")
        {
            let row = top.tag == "tr";
            match token_name.as_str() {
                "td" | "th" if !row => {
                    self.insert_synthetic_html_element("tr", top.index, token_start, true);
                }
                "td" | "th" => {}
                "tr" if !row => {}
                tag if tag == "table" || is_table_part(tag) => {
                    self.note_recovery(token_start, HtmlRecovery::IgnoredTag);
                    return;
                }
                _ => {}
            }
        }
        if self.current_namespace() != Namespace::Html
            && is_foreign_content_breakout(&token_name, &token_attrs)
        {
            // The standard pops out of foreign content for these tags. That insertion-mode
            // transition is outside the implemented subset; mark the tree as recovered.
            self.note_error(token_start);
        }
        self.detect_table_start_tag(&token_name, token_start);

        let parent_namespace = self.current_namespace();
        let namespace = element_namespace(parent_namespace, &token_name);
        let mut tag = token_name;
        adjust_svg_tag_name(&mut tag, parent_namespace);
        let attrs = element_attributes(token_attrs, namespace);
        let html_integration_point = is_html_integration_point(namespace, &tag, &attrs);
        let html = namespace == Namespace::Html;

        let kind = HtmlNodeKind::Element {
            namespace,
            tag: tag.clone(),
            attrs,
            start_tag_start: token_start,
            start_tag_end: token_end,
            raw_text_range: None,
            self_closing,
        };
        let index = self.insert_element(kind, token_start, token_end);
        if html {
            self.note_structure_element(&tag, index);
        }

        let html_void = html && is_void_element(&tag);
        if html && self_closing && !html_void {
            // Self-closing syntax on a non-void HTML element is a tree-construction parse
            // error; the element remains open, matching the standard's recovery.
            self.note_error(token_start);
        }
        if html_void || (!html && self_closing) {
            return;
        }

        if html {
            self.start_raw_text(&tag, index, token_end);
        }
        self.stack.push(StackEntry {
            index,
            tag,
            namespace,
            html_integration_point,
        });
    }

    /// HTML Standard §13.2.6.4.4, §13.2.6.4.6 and §13.2.6.4.7: the start tag of an `html` or
    /// `body` that the document already has gives it the attributes that it lacks, and one of a
    /// second `head` is ignored. A tag before them, such as `meta`, already implied them.
    fn joins_open_structure(
        &mut self,
        tag: &str,
        attrs: &[HtmlTokenizerAttribute],
        at: usize,
    ) -> bool {
        if self.current_namespace() != Namespace::Html {
            return false;
        }
        let existing = match tag {
            "html" => self.html_index,
            "head" => self.head_index,
            "body" => self
                .body_index
                .filter(|&body| self.nodes[body].tag() == Some("body")),
            _ => None,
        };
        let Some(existing) = existing else {
            return false;
        };
        if tag == "body" {
            // A `body` tag after the end of the body opens it again.
            self.ensure_open_body_element(at);
        }
        if tag != "head"
            && let HtmlNodeKind::Element { attrs: own, .. } = &mut self.nodes[existing].kind
        {
            self.joined_structure = true;
            for attr in element_attributes(attrs.to_vec(), Namespace::Html) {
                if own.iter().all(|one| one.name != attr.name) {
                    own.push(attr);
                }
            }
        }
        self.note_recovery(at, HtmlRecovery::RepeatedStructure);
        true
    }

    fn insert_element(&mut self, kind: HtmlNodeKind, start: usize, end: usize) -> usize {
        let parent = self.current_parent();
        let index = self.nodes.len();
        self.nodes.push(HtmlNode {
            kind,
            start,
            end,
            children: Vec::new(),
        });
        self.nodes[parent].children.push(index);
        index
    }

    /// Keeps the first `html`, `head` and `body` of the source as those of the document.
    fn note_structure_element(&mut self, tag: &str, index: usize) {
        match tag {
            "html" if self.html_index.is_none() => self.html_index = Some(index),
            "head" if self.head_index.is_none() => self.head_index = Some(index),
            "body" | "frameset" if self.body_index.is_none() => self.body_index = Some(index),
            _ => {}
        }
    }

    /// Reads the contents of an HTML element that holds text only as the standard does.
    pub(super) fn start_raw_text(&mut self, tag: &str, element: usize, start: usize) {
        let (kind, state) = if tag == "script" {
            (RawCaptureKind::RawText, HtmlTokenizerState::ScriptData)
        } else if tag == "xmp" {
            // The text of `xmp` is on the page.
            (RawCaptureKind::Rcdata, HtmlTokenizerState::Rawtext)
        } else if is_rawtext_element(tag) && (tag != "noscript" || self.scripting) {
            (RawCaptureKind::RawText, HtmlTokenizerState::Rawtext)
        } else if is_rcdata_element(tag) {
            (RawCaptureKind::Rcdata, HtmlTokenizerState::Rcdata)
        } else {
            if tag == "plaintext" {
                self.tokenizer.set_state(HtmlTokenizerState::Plaintext);
            }
            return;
        };
        self.raw_capture = Some(RawCapture {
            element,
            kind,
            start,
        });
        self.tokenizer.set_state(state);
    }
}

fn element_namespace(parent: Namespace, tag: &str) -> Namespace {
    match parent {
        Namespace::Html => match tag {
            "svg" => Namespace::Svg,
            "math" => Namespace::MathMl,
            _ => Namespace::Html,
        },
        Namespace::Svg => Namespace::Svg,
        Namespace::MathMl => Namespace::MathMl,
    }
}

fn element_attributes(
    token_attrs: Vec<HtmlTokenizerAttribute>,
    namespace: Namespace,
) -> Vec<HtmlAttribute> {
    let mut attrs: Vec<HtmlAttribute> = token_attrs
        .into_iter()
        .map(|attr| HtmlAttribute {
            name: attr.name,
            value: attr.has_value.then_some(attr.value),
            namespace: None,
            prefix: None,
        })
        .collect();
    if namespace != Namespace::Html {
        adjust_foreign_attributes(&mut attrs, namespace);
    }
    attrs
}

fn is_html_integration_point(namespace: Namespace, tag: &str, attrs: &[HtmlAttribute]) -> bool {
    match namespace {
        Namespace::Html => false,
        Namespace::Svg => matches!(tag, "foreignObject" | "desc" | "title"),
        Namespace::MathMl => {
            matches!(tag, "mi" | "mo" | "mn" | "ms" | "mtext")
                || (tag == "annotation-xml"
                    && attrs.iter().any(|attr| {
                        attr.name == "encoding"
                            && attr.value.as_deref().is_some_and(|value| {
                                ascii_eq(value, "text/html")
                                    || ascii_eq(value, "application/xhtml+xml")
                            })
                    }))
        }
    }
}
