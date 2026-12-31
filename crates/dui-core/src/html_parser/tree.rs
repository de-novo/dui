//! The open elements, the text and the tokens of one document.

use super::doctype::{DoctypeToken, doctype_mode};
use super::elements::{is_html_whitespace_char, is_optional_end_tag};
use super::foreign::Namespace;
use super::{HtmlComment, HtmlDocument, HtmlDocumentMode, HtmlNode, HtmlNodeKind, HtmlRecovery};
use crate::html_tokenizer::{HtmlTokenizer, HtmlTokenizerToken, HtmlTokenizerTokenKind};

#[derive(Clone, Debug)]
pub(super) struct StackEntry {
    pub(super) index: usize,
    pub(super) tag: String,
    pub(super) namespace: Namespace,
    pub(super) html_integration_point: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RawCaptureKind {
    RawText,
    Rcdata,
}

#[derive(Clone, Debug)]
pub(super) struct RawCapture {
    pub(super) element: usize,
    pub(super) kind: RawCaptureKind,
    pub(super) start: usize,
}

#[derive(Clone, Debug)]
struct PendingText {
    parent: usize,
    start: usize,
    end: usize,
    text: String,
}

pub(super) struct Parser {
    pub(super) tokenizer: HtmlTokenizer,
    pub(super) scripting: bool,
    pub(super) input_len: usize,
    pub(super) nodes: Vec<HtmlNode>,
    comments: Vec<HtmlComment>,
    doctype: Option<[String; 3]>,
    pub(super) stack: Vec<StackEntry>,
    /// Depth of the synthetic fragment ancestors, excluded from end-tag searches.
    pub(super) fragment_depth: usize,
    recovery: HtmlRecovery,
    pub(super) pending_ignored_end: Option<usize>,
    pub(super) implicit_paragraph_ends: Vec<usize>,
    /// The parents of the paragraphs that ended with other elements open in them.
    pub(super) ended_paragraphs: Vec<usize>,
    first_error_byte: Option<usize>,
    pending_text: Option<PendingText>,
    pub(super) raw_capture: Option<RawCapture>,
    pub(super) document_mode: Option<HtmlDocumentMode>,
    pub(super) html_index: Option<usize>,
    pub(super) head_index: Option<usize>,
    pub(super) body_index: Option<usize>,
    /// Whether the closed head is open again for one element.
    pub(super) late_head: bool,
    /// Whether a start tag was joined with the `html` or `body` that was already there.
    pub(super) joined_structure: bool,
    /// The templates that held a tag of the document structure.
    pub(super) bodies_in_templates: Vec<usize>,
    /// The element that was open when the body ended.
    pub(super) body_end: Option<usize>,
}

impl Parser {
    pub(super) fn new(src: &str) -> Self {
        Self {
            tokenizer: HtmlTokenizer::new(src),
            scripting: true,
            input_len: src.len(),
            nodes: vec![HtmlNode {
                kind: HtmlNodeKind::Document,
                start: 0,
                end: src.len(),
                children: Vec::new(),
            }],
            comments: Vec::new(),
            doctype: None,
            stack: Vec::new(),
            fragment_depth: 0,
            recovery: HtmlRecovery::None,
            pending_ignored_end: None,
            implicit_paragraph_ends: Vec::new(),
            ended_paragraphs: Vec::new(),
            first_error_byte: None,
            pending_text: None,
            raw_capture: None,
            document_mode: None,
            html_index: None,
            head_index: None,
            body_index: None,
            late_head: false,
            joined_structure: false,
            bodies_in_templates: Vec::new(),
            body_end: None,
        }
    }

    pub(super) fn note_error(&mut self, at: usize) {
        self.note_recovery(at, HtmlRecovery::Incomplete);
    }

    // A document must have just one proven family of recoveries. Unsupported
    // and mixed errors are sticky, even when followed by a proven recovery.
    // An element that a start tag ended leaves its own end tag stray, so the
    // two kinds for such an end tag belong to its family.
    pub(super) fn note_recovery(&mut self, at: usize, kind: HtmlRecovery) {
        let is_stray_end = |kind| {
            matches!(
                kind,
                HtmlRecovery::IgnoredTag | HtmlRecovery::ImpliedParagraph
            )
        };
        let is_ended = |kind| kind == HtmlRecovery::EndedElement;
        self.recovery = if self.recovery == HtmlRecovery::None || self.recovery == kind {
            kind
        } else if is_ended(kind) && is_stray_end(self.recovery)
            || is_ended(self.recovery) && is_stray_end(kind)
        {
            HtmlRecovery::EndedElement
        } else {
            HtmlRecovery::Incomplete
        };
        if self
            .first_error_byte
            .is_none_or(|first_error| at < first_error)
        {
            self.first_error_byte = Some(at);
        }
    }

    pub(super) fn at_fragment_context(&self, tag: &str) -> bool {
        self.stack.len() == self.fragment_depth
            && self.stack.last().is_some_and(|top| top.tag == tag)
    }

    pub(super) fn current_parent(&self) -> usize {
        self.stack.last().map_or(0, |entry| entry.index)
    }

    pub(super) fn current_namespace(&self) -> Namespace {
        let Some(top) = self.stack.last() else {
            return Namespace::Html;
        };
        if top.namespace == Namespace::Html || top.html_integration_point {
            Namespace::Html
        } else {
            top.namespace
        }
    }

    pub(super) fn close_top(&mut self, end: usize) {
        if let Some(entry) = self.stack.pop() {
            self.nodes[entry.index].end = end;
        }
    }

    pub(super) fn has_pending_text(&self) -> bool {
        self.pending_text.is_some()
    }

    pub(super) fn flush_text(&mut self) {
        let Some(pending) = self.pending_text.take() else {
            return;
        };
        if pending.text.is_empty() {
            return;
        }
        let index = self.nodes.len();
        self.nodes.push(HtmlNode {
            kind: HtmlNodeKind::Text { text: pending.text },
            start: pending.start,
            end: pending.end,
            children: Vec::new(),
        });
        self.nodes[pending.parent].children.push(index);
    }

    fn push_text(&mut self, text: String, start: usize, end: usize, parent: usize) {
        if text.is_empty() {
            return;
        }
        if let Some(pending) = &mut self.pending_text
            && pending.parent == parent
        {
            pending.text.push_str(&text);
            pending.end = pending.end.max(end);
            return;
        }
        self.flush_text();
        let (text, start) = self.without_first_newline(text, start, parent);
        if text.is_empty() {
            return;
        }
        self.pending_text = Some(PendingText {
            parent,
            start,
            end,
            text,
        });
    }

    /// An element without a start tag in the source has no end tag to miss.
    fn is_synthetic(&self, index: usize) -> bool {
        matches!(&self.nodes[index].kind, HtmlNodeKind::Element { start_tag_start, start_tag_end, .. }
            if start_tag_start == start_tag_end)
    }

    pub(super) fn stack_contains(&self, index: usize) -> bool {
        self.stack.iter().any(|entry| entry.index == index)
    }

    fn in_table_text_position(&self) -> bool {
        self.stack.last().is_some_and(|entry| {
            matches!(
                entry.tag.as_str(),
                "table" | "colgroup" | "tbody" | "thead" | "tfoot" | "tr"
            )
        })
    }

    /// HTML Standard §13.2.6.4.7: a line break right after the start tag of `pre`, `listing`
    /// or `textarea` is not part of the document.
    fn without_first_newline(
        &self,
        mut text: String,
        start: usize,
        parent: usize,
    ) -> (String, usize) {
        let node = &self.nodes[parent];
        let skips = match &node.kind {
            HtmlNodeKind::Element {
                tag, start_tag_end, ..
            } => *start_tag_end == start && matches!(tag.as_str(), "pre" | "listing" | "textarea"),
            HtmlNodeKind::Document | HtmlNodeKind::Text { .. } => false,
        };
        if !skips {
            return (text, start);
        }
        let skipped = if text.starts_with("\r\n") {
            2
        } else {
            usize::from(text.starts_with(['\n', '\r']))
        };
        text.drain(..skipped);
        (text, start + skipped)
    }

    /// Adds text after the end of the body, or between the head and the body, to the text that
    /// stands last in `parent`, unless a comment follows that text. The node keeps its source
    /// span, because a tag or an element of the head stands between the two parts.
    fn continue_text(&mut self, more: &str, parent: usize) -> bool {
        if self.body_end.is_none() && self.html_index != Some(parent) || self.has_pending_text() {
            return false;
        }
        let siblings = &self.nodes[parent].children;
        let ends_in_comment = self
            .comments
            .iter()
            .any(|comment| comment.parent == parent && comment.position == siblings.len());
        let last = siblings.last().copied();
        match last.map(|last| &mut self.nodes[last].kind) {
            Some(HtmlNodeKind::Text { text }) if !ends_in_comment => {
                text.push_str(more);
                true
            }
            Some(HtmlNodeKind::Text { .. } | HtmlNodeKind::Element { .. })
            | Some(HtmlNodeKind::Document)
            | None => false,
        }
    }

    fn process_character(&mut self, text: String, start: usize, end: usize) {
        if let Some(capture) = &mut self.raw_capture
            && capture.kind == RawCaptureKind::RawText
        {
            return;
        }
        let mut text = text;
        if self.at_fragment_context("colgroup") && !text.chars().all(is_html_whitespace_char) {
            self.note_recovery(start, HtmlRecovery::IgnoredTag);
            text.retain(is_html_whitespace_char);
            if text.is_empty() {
                return;
            }
        }
        let Some(parent) = self.text_parent(&text, start) else {
            return;
        };
        if self.continue_text(&text, parent) {
            return;
        }
        if self.current_namespace() != Namespace::Html && text.contains('\0') {
            self.note_error(start);
            text = text.replace('\0', "\u{fffd}");
        }
        if self.in_table_text_position() && text.chars().any(|ch| !is_html_whitespace_char(ch)) {
            // Non-whitespace table text is foster-parented by the standard. That relocation is
            // outside the supported subset, so retain it in source order but mark recovery.
            self.note_error(start);
        }
        self.push_text(text, start, end, parent);
    }

    pub(super) fn finish_raw_capture(&mut self, body_end: usize) {
        let Some(capture) = self.raw_capture.take() else {
            return;
        };
        if capture.kind == RawCaptureKind::RawText
            && body_end > capture.start
            && let HtmlNodeKind::Element { raw_text_range, .. } =
                &mut self.nodes[capture.element].kind
        {
            *raw_text_range = Some((capture.start, body_end));
        }
    }

    fn note_document_mode_token(&mut self, token: &HtmlTokenizerToken) {
        if self.document_mode.is_some() {
            return;
        }
        match &token.kind {
            HtmlTokenizerTokenKind::Character(text)
                if text.chars().all(is_html_whitespace_char) => {}
            HtmlTokenizerTokenKind::Comment(_) => {}
            HtmlTokenizerTokenKind::Doctype {
                name,
                public_id,
                system_id,
                force_quirks,
            } => {
                self.document_mode = Some(doctype_mode(&DoctypeToken {
                    name: name.clone(),
                    public_id: public_id.clone(),
                    system_id: system_id.clone(),
                    force_quirks: *force_quirks,
                }));
            }
            HtmlTokenizerTokenKind::StartTag { .. }
            | HtmlTokenizerTokenKind::EndTag { .. }
            | HtmlTokenizerTokenKind::ProcessingInstruction { .. }
            | HtmlTokenizerTokenKind::Character(_) => {
                self.document_mode = Some(HtmlDocumentMode::Quirks);
            }
        }
    }

    fn process_token(&mut self, token: HtmlTokenizerToken) {
        if self.late_head && self.stack.last().map(|top| top.index) == self.head_index {
            self.stack.pop();
            self.late_head = false;
        }
        if let Some(at) = self.pending_ignored_end {
            let follows = match &token.kind {
                HtmlTokenizerTokenKind::Character(text) => {
                    text.chars().all(is_html_whitespace_char)
                }
                HtmlTokenizerTokenKind::EndTag { name } => self
                    .stack
                    .iter()
                    .rev()
                    .nth(1)
                    .is_some_and(|parent| parent.tag == *name),
                _ => false,
            };
            if !follows {
                self.pending_ignored_end = None;
                self.note_recovery(at, HtmlRecovery::IgnoredTag);
            }
        }
        self.note_document_mode_token(&token);
        match token.kind {
            HtmlTokenizerTokenKind::Character(text) => {
                self.process_character(text, token.start, token.end);
            }
            HtmlTokenizerTokenKind::StartTag {
                name,
                attrs,
                self_closing,
            } => {
                self.process_start_tag(name, attrs, self_closing, token.start, token.end);
            }
            HtmlTokenizerTokenKind::EndTag { name } => {
                self.process_end_tag(name, token.start, token.end);
            }
            HtmlTokenizerTokenKind::Comment(text) => {
                self.flush_text();
                let parent = self.current_parent();
                let position = self.nodes[parent].children.len();
                self.comments.push(HtmlComment {
                    text,
                    parent,
                    position,
                });
            }
            HtmlTokenizerTokenKind::Doctype {
                name,
                public_id,
                system_id,
                ..
            } => {
                self.flush_text();
                // HTML Standard §13.2.6.4.1: only the first token of a document can be one.
                if self.html_index.is_none() && self.doctype.is_none() {
                    let parts = [name, public_id, system_id];
                    self.doctype = Some(parts.map(Option::unwrap_or_default));
                }
            }
            HtmlTokenizerTokenKind::ProcessingInstruction { .. } => self.flush_text(),
        }
    }

    pub(super) fn run(mut self) -> (HtmlDocument, HtmlRecovery) {
        loop {
            let foreign = self.current_namespace() != Namespace::Html;
            self.tokenizer.set_foreign_content(foreign);
            let Some(token) = self.tokenizer.next_token() else {
                break;
            };
            self.process_token(token);
        }
        self.flush_text();
        if let Some(at) = self.pending_ignored_end.take() {
            self.note_recovery(at, HtmlRecovery::IgnoredTag);
        }
        self.finish_document_structure();
        self.finish_raw_capture(self.input_len);
        while let Some(entry) = self.stack.pop() {
            if !is_optional_end_tag(&entry.tag) && !self.is_synthetic(entry.index) {
                self.note_error(self.nodes[entry.index].start);
            }
            self.nodes[entry.index].end = self.input_len;
        }
        if let Some(at) = self.tokenizer.errors().iter().map(|error| error.byte).min() {
            let kind = if self.tokenizer.only_redundant_data_attributes() {
                HtmlRecovery::RedundantDataAttributes
            } else if self.tokenizer.only_duplicate_classes() {
                HtmlRecovery::DuplicateClass
            } else {
                HtmlRecovery::Incomplete
            };
            self.note_recovery(at, kind);
        }
        let document = HtmlDocument {
            nodes: self.nodes,
            comments: self.comments,
            doctype: self.doctype,
            parse_errors: self.first_error_byte.is_some(),
            first_error_byte: self.first_error_byte,
            document_mode: self.document_mode.unwrap_or(HtmlDocumentMode::Quirks),
            joined_structure: self.joined_structure,
        };
        (document, self.recovery)
    }
}
