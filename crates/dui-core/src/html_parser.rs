//! Clean-room HTML Standard (§13.2) tokenizer-driven tree builder with exact UTF-8 byte
//! offsets.
//!
//! ## Supported subset
//!
//! The tokenizer implements the HTML Standard §13.2.5 states, including character references,
//! comments, doctypes, processing instructions, raw text/RCDATA/script escape states, CDATA in
//! foreign content, and CR/CRLF input normalization. It is validated in CI against the vendored
//! html5lib-tests tokenizer data.
//!
//! Tree construction is deliberately narrower than a browser. This module implements the
//! document-structure insertion needed by measured documents: optional `html`/`head`/`body`
//! elements are synthesized, head content and body content are separated, blank text outside the
//! body is ignored or kept as the standard says, and content after `</body>`/`</html>` is
//! reprocessed in the same body rather than duplicated. It does not implement the full
//! insertion-mode machine, the adoption agency algorithm, or foster parenting. It does support
//! explicit document structure, void elements, common optional end-tag closure, raw-text and
//! RCDATA element contents, doctype document modes, simple HTML/SVG/MathML namespace tracking,
//! HTML integration points, and the standard's MathML/SVG tag and attribute adjustment tables.
//!
//! Inputs that need unsupported relocation or reconstruction are not presented as
//! browser-equivalent trees. Structural evidence such as misnested formatting elements, stray or
//! non-whitespace content in table contexts, and foreign-content breakout is recorded in
//! `parse_errors`; tokenizer-level parse errors and malformed/truncated markup are recorded there
//! too. Downstream extraction records `incomplete-document` for unsupported recovery. A document
//! with a proven recovery retains its original parse diagnostics.
//! Valid bare `>` and unambiguous `&`
//! remain accepted, and well-formed tables do not produce recovery evidence.

mod doctype;
mod document;
mod elements;
mod end_tag;
mod foreign;
mod ignored;
mod implied_end;
mod start_tag;
#[cfg(test)]
mod tests;
mod tree;

pub use foreign::{Namespace as HtmlNamespace, svg_attribute_name, svg_tag_name};
use tree::Parser;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HtmlAttributeNamespace {
    XLink,
    Xml,
    Xmlns,
}

impl HtmlAttributeNamespace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::XLink => "http://www.w3.org/1999/xlink",
            Self::Xml => "http://www.w3.org/XML/1998/namespace",
            Self::Xmlns => "http://www.w3.org/2000/xmlns/",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlAttribute {
    /// The attribute local name after the HTML Standard's foreign-content adjustment.
    /// Use `qualified_name` when serializing or transferring source facts.
    pub name: String,
    pub value: Option<String>,
    pub namespace: Option<HtmlAttributeNamespace>,
    pub prefix: Option<&'static str>,
}

impl HtmlAttribute {
    pub fn qualified_name(&self) -> String {
        self.prefix.map_or_else(
            || self.name.clone(),
            |prefix| format!("{prefix}:{}", self.name),
        )
    }

    fn qualified_name_eq(&self, other: &str) -> bool {
        if let Some(prefix) = self.prefix {
            let Some((prefix_other, local_other)) = other.split_once(':') else {
                return false;
            };
            prefix.eq_ignore_ascii_case(prefix_other) && self.name.eq_ignore_ascii_case(local_other)
        } else {
            !other.contains(':') && self.name.eq_ignore_ascii_case(other)
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HtmlNodeKind {
    Document,
    Element {
        namespace: HtmlNamespace,
        tag: String,
        attrs: Vec<HtmlAttribute>,
        start_tag_start: usize,
        start_tag_end: usize,
        raw_text_range: Option<(usize, usize)>,
        self_closing: bool,
    },
    Text {
        text: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlNode {
    pub kind: HtmlNodeKind,
    pub start: usize,
    pub end: usize,
    pub children: Vec<usize>,
}

impl HtmlNode {
    /// Names in foreign content can also match HTML element names. Only
    /// elements in the HTML namespace have HTML template semantics.
    pub fn is_html_element(&self, name: &str) -> bool {
        matches!(&self.kind, HtmlNodeKind::Element {
            namespace: HtmlNamespace::Html, tag, ..
        } if tag == name)
    }
    pub fn tag(&self) -> Option<&str> {
        match &self.kind {
            HtmlNodeKind::Element { tag, .. } => Some(tag.as_str()),
            HtmlNodeKind::Document | HtmlNodeKind::Text { .. } => None,
        }
    }

    pub fn attrs(&self) -> &[HtmlAttribute] {
        match &self.kind {
            HtmlNodeKind::Element { attrs, .. } => attrs.as_slice(),
            HtmlNodeKind::Document | HtmlNodeKind::Text { .. } => &[],
        }
    }

    pub fn attr(&self, name: &str) -> Option<Option<&str>> {
        self.attrs()
            .iter()
            .find(|attr| attr.qualified_name_eq(name))
            .map(|attr| attr.value.as_deref())
    }

    pub fn raw_text_range(&self) -> Option<(usize, usize)> {
        match &self.kind {
            HtmlNodeKind::Element { raw_text_range, .. } => *raw_text_range,
            HtmlNodeKind::Document | HtmlNodeKind::Text { .. } => None,
        }
    }
}

/// The document mode selected by the HTML parser's initial insertion mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HtmlDocumentMode {
    NoQuirks,
    LimitedQuirks,
    Quirks,
}

impl HtmlDocumentMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoQuirks => "no-quirks",
            Self::LimitedQuirks => "limited-quirks",
            Self::Quirks => "quirks",
        }
    }
}

/// A comment, which source evidence leaves out and a live document has.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlComment {
    pub text: String,
    pub parent: usize,
    /// How many children of the parent stand before it.
    pub position: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlDocument {
    pub nodes: Vec<HtmlNode>,
    /// In document order below each parent.
    pub comments: Vec<HtmlComment>,
    /// The name, the public identifier and the system identifier of the document type.
    pub doctype: Option<[String; 3]>,
    pub parse_errors: bool,
    pub first_error_byte: Option<usize>,
    pub document_mode: HtmlDocumentMode,
    /// Whether a start tag was joined with the `html` or `body` that was already there.
    pub joined_structure: bool,
}

/// The name of an element with the names and values of its attributes.
pub type ElementAttributes = (String, Vec<(String, String)>);

/// The attributes of the `html` and `body` of `src`, when it repeats one of their start tags. The
/// first value of an attribute stays, and a repeated tag adds only what is missing.
pub fn joined_structure_attributes(src: &str) -> Vec<ElementAttributes> {
    let document = parse(src);
    if !document.joined_structure {
        return Vec::new();
    }
    let below = |parent: usize, name: &str| {
        let mut children = document.nodes[parent].children.iter().copied();
        children.find(|&child| document.nodes[child].is_html_element(name))
    };
    let html = below(0, "html");
    let body = html.and_then(|html| below(html, "body"));
    let named = |(name, index): (&str, Option<usize>)| {
        let attributes = document.nodes[index?].attrs().iter();
        let value = |one: &HtmlAttribute| one.value.clone().unwrap_or_default();
        let attributes = attributes.map(|one| (one.qualified_name(), value(one)));
        Some((name.to_owned(), attributes.collect()))
    };
    let elements = [("html", html), ("body", body)].into_iter();
    elements.filter_map(named).collect()
}

/// Parse an HTML document according to the HTML Standard tokenization and tree rules.
pub fn parse(src: &str) -> HtmlDocument {
    parse_with_recovery(src).0
}

/// Parse a document with the HTML scripting flag disabled. In this mode
/// `noscript` contains markup. Neither mode runs any scripts.
pub fn parse_without_scripting(src: &str) -> HtmlDocument {
    let mut parser = Parser::new(src);
    parser.scripting = false;
    parser.run().0
}

/// Parse markup as the children of an HTML element with the name `context`. The answer has the
/// index of that element, which the source does not contain.
pub fn parse_fragment(src: &str, context: &str) -> (HtmlDocument, usize) {
    let mut parser = Parser::new(src);
    let context = parser.open_fragment(context);
    parser.fragment_depth = parser.stack.len();
    (parser.run().0, context)
}

/// Classify the effect of recovery without clearing any parse diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HtmlRecovery {
    None,
    /// Only repeated HTML data attributes with identical decoded values and presence.
    RedundantDataAttributes,
    /// Only stray paragraph ends after proven implicit paragraph closures.
    ImpliedParagraph,
    /// Only discarded class attributes following the first class.
    DuplicateClass,
    /// An unmatched end ignored before the surrounding flow block closed.
    IgnoredFlowEnd,
    /// Only tags that the standard ignores.
    IgnoredTag,
    /// Only start tags that ended other open elements too, and the end tags that these left.
    EndedElement,
    /// Only start tags of an `html`, `head` or `body` that the document already had.
    RepeatedStructure,
    /// The document cannot supply complete structural evidence.
    Incomplete,
}

/// Return the same document as `parse` together with its recovery classification.
pub fn parse_with_recovery(src: &str) -> (HtmlDocument, HtmlRecovery) {
    Parser::new(src).run()
}
