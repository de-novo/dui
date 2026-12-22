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
//! elements are synthesized, head content and body content are separated, whitespace outside the
//! body is ignored where the standard ignores it, and content after `</body>`/`</html>` is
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

use crate::html_tokenizer::{
    HtmlTokenizer, HtmlTokenizerAttribute, HtmlTokenizerState, HtmlTokenizerToken,
    HtmlTokenizerTokenKind,
};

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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlDocument {
    pub nodes: Vec<HtmlNode>,
    pub parse_errors: bool,
    pub first_error_byte: Option<usize>,
    pub document_mode: HtmlDocumentMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Namespace {
    Html,
    Svg,
    MathMl,
}

#[derive(Clone, Debug)]
struct StackEntry {
    index: usize,
    tag: String,
    namespace: Namespace,
    html_integration_point: bool,
}

fn is_html_whitespace_char(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\r' | '\u{000c}')
}

fn is_void_element(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn is_optional_end_tag(tag: &str) -> bool {
    matches!(
        tag,
        "html"
            | "head"
            | "body"
            | "p"
            | "li"
            | "dd"
            | "dt"
            | "option"
            | "optgroup"
            | "rp"
            | "rt"
            | "tbody"
            | "thead"
            | "tfoot"
            | "tr"
            | "td"
            | "th"
            | "colgroup"
    )
}

fn is_rcdata_element(tag: &str) -> bool {
    matches!(tag, "title" | "textarea")
}

fn is_rawtext_element(tag: &str) -> bool {
    matches!(
        tag,
        "style" | "xmp" | "iframe" | "noembed" | "noframes" | "noscript"
    )
}

// HTML Standard "in head" insertion-mode element kinds relevant to static markup.
fn is_head_content_element(tag: &str) -> bool {
    matches!(
        tag,
        "base"
            | "basefont"
            | "bgsound"
            | "link"
            | "meta"
            | "noframes"
            | "noscript"
            | "script"
            | "style"
            | "template"
            | "title"
    )
}

fn is_p_closing_tag(tag: &str) -> bool {
    matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "details"
            | "dialog"
            | "div"
            | "dl"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "search"
            | "section"
            | "table"
            | "ul"
    )
}

// HTML Standard §13.2.6.1, "adjust SVG attributes".
const SVG_ATTRIBUTE_ADJUSTMENTS: &[(&str, &str)] = &[
    ("attributename", "attributeName"),
    ("attributetype", "attributeType"),
    ("basefrequency", "baseFrequency"),
    ("baseprofile", "baseProfile"),
    ("calcmode", "calcMode"),
    ("clippathunits", "clipPathUnits"),
    ("diffuseconstant", "diffuseConstant"),
    ("edgemode", "edgeMode"),
    ("filterunits", "filterUnits"),
    ("glyphref", "glyphRef"),
    ("gradienttransform", "gradientTransform"),
    ("gradientunits", "gradientUnits"),
    ("kernelmatrix", "kernelMatrix"),
    ("kernelunitlength", "kernelUnitLength"),
    ("keypoints", "keyPoints"),
    ("keysplines", "keySplines"),
    ("keytimes", "keyTimes"),
    ("lengthadjust", "lengthAdjust"),
    ("limitingconeangle", "limitingConeAngle"),
    ("markerheight", "markerHeight"),
    ("markerunits", "markerUnits"),
    ("markerwidth", "markerWidth"),
    ("maskcontentunits", "maskContentUnits"),
    ("maskunits", "maskUnits"),
    ("numoctaves", "numOctaves"),
    ("pathlength", "pathLength"),
    ("patterncontentunits", "patternContentUnits"),
    ("patterntransform", "patternTransform"),
    ("patternunits", "patternUnits"),
    ("pointsatx", "pointsAtX"),
    ("pointsaty", "pointsAtY"),
    ("pointsatz", "pointsAtZ"),
    ("preservealpha", "preserveAlpha"),
    ("preserveaspectratio", "preserveAspectRatio"),
    ("primitiveunits", "primitiveUnits"),
    ("refx", "refX"),
    ("refy", "refY"),
    ("repeatcount", "repeatCount"),
    ("repeatdur", "repeatDur"),
    ("requiredextensions", "requiredExtensions"),
    ("requiredfeatures", "requiredFeatures"),
    ("specularconstant", "specularConstant"),
    ("specularexponent", "specularExponent"),
    ("spreadmethod", "spreadMethod"),
    ("startoffset", "startOffset"),
    ("stddeviation", "stdDeviation"),
    ("stitchtiles", "stitchTiles"),
    ("surfacescale", "surfaceScale"),
    ("systemlanguage", "systemLanguage"),
    ("tablevalues", "tableValues"),
    ("targetx", "targetX"),
    ("targety", "targetY"),
    ("textlength", "textLength"),
    ("viewbox", "viewBox"),
    ("viewtarget", "viewTarget"),
    ("xchannelselector", "xChannelSelector"),
    ("ychannelselector", "yChannelSelector"),
    ("zoomandpan", "zoomAndPan"),
];

// HTML Standard §13.2.6.1, "adjust foreign attributes".
const FOREIGN_ATTRIBUTE_ADJUSTMENTS: &[(
    &str,
    Option<&'static str>,
    &str,
    HtmlAttributeNamespace,
)] = &[
    (
        "xlink:actuate",
        Some("xlink"),
        "actuate",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:arcrole",
        Some("xlink"),
        "arcrole",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:href",
        Some("xlink"),
        "href",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:role",
        Some("xlink"),
        "role",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:show",
        Some("xlink"),
        "show",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:title",
        Some("xlink"),
        "title",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:type",
        Some("xlink"),
        "type",
        HtmlAttributeNamespace::XLink,
    ),
    ("xml:lang", Some("xml"), "lang", HtmlAttributeNamespace::Xml),
    (
        "xml:space",
        Some("xml"),
        "space",
        HtmlAttributeNamespace::Xml,
    ),
    ("xmlns", None, "xmlns", HtmlAttributeNamespace::Xmlns),
    (
        "xmlns:xlink",
        Some("xmlns"),
        "xlink",
        HtmlAttributeNamespace::Xmlns,
    ),
];

fn adjust_foreign_attributes(attrs: &mut [HtmlAttribute], namespace: Namespace) {
    for attr in attrs {
        if namespace == Namespace::MathMl && attr.name == "definitionurl" {
            // HTML Standard §13.2.6.1, "adjust MathML attributes".
            attr.name = "definitionURL".into();
        }
        if namespace == Namespace::Svg
            && let Some((_, adjusted)) = SVG_ATTRIBUTE_ADJUSTMENTS
                .iter()
                .find(|(token_name, _)| *token_name == attr.name)
        {
            attr.name = (*adjusted).into();
        }
        if let Some((_, prefix, local_name, attribute_namespace)) = FOREIGN_ATTRIBUTE_ADJUSTMENTS
            .iter()
            .find(|(token_name, _, _, _)| *token_name == attr.name)
        {
            attr.name = (*local_name).into();
            attr.prefix = *prefix;
            attr.namespace = Some(*attribute_namespace);
        }
    }
}

// HTML Standard §13.2.6.1, SVG tag-name adjustment table used when a start tag appears in
// the SVG namespace.
const SVG_TAG_NAME_ADJUSTMENTS: &[(&str, &str)] = &[
    ("altglyph", "altGlyph"),
    ("altglyphdef", "altGlyphDef"),
    ("altglyphitem", "altGlyphItem"),
    ("animatecolor", "animateColor"),
    ("animatemotion", "animateMotion"),
    ("animatetransform", "animateTransform"),
    ("clippath", "clipPath"),
    ("feblend", "feBlend"),
    ("fecolormatrix", "feColorMatrix"),
    ("fecomponenttransfer", "feComponentTransfer"),
    ("fecomposite", "feComposite"),
    ("feconvolvematrix", "feConvolveMatrix"),
    ("fediffuselighting", "feDiffuseLighting"),
    ("fedisplacementmap", "feDisplacementMap"),
    ("fedistantlight", "feDistantLight"),
    ("fedropshadow", "feDropShadow"),
    ("feflood", "feFlood"),
    ("fefunca", "feFuncA"),
    ("fefuncb", "feFuncB"),
    ("fefuncg", "feFuncG"),
    ("fefuncr", "feFuncR"),
    ("fegaussianblur", "feGaussianBlur"),
    ("feimage", "feImage"),
    ("femerge", "feMerge"),
    ("femergenode", "feMergeNode"),
    ("femorphology", "feMorphology"),
    ("feoffset", "feOffset"),
    ("fepointlight", "fePointLight"),
    ("fespecularlighting", "feSpecularLighting"),
    ("fespotlight", "feSpotLight"),
    ("fetile", "feTile"),
    ("feturbulence", "feTurbulence"),
    ("foreignobject", "foreignObject"),
    ("glyphref", "glyphRef"),
    ("lineargradient", "linearGradient"),
    ("radialgradient", "radialGradient"),
    ("textpath", "textPath"),
];

fn adjust_svg_tag_name(tag: &mut String, namespace: Namespace) {
    if namespace == Namespace::Svg
        && let Some((_, adjusted)) = SVG_TAG_NAME_ADJUSTMENTS
            .iter()
            .find(|(token_name, _)| *token_name == tag)
    {
        *tag = (*adjusted).into();
    }
}

// HTML Standard §13.2.6.2, formatting elements reconstructed by the adoption agency
// algorithm. This parser does not implement that relocation algorithm; crossings involving
// these elements are therefore structural recovery evidence.
fn is_formatting_element(tag: &str) -> bool {
    matches!(
        tag,
        "a" | "b"
            | "big"
            | "code"
            | "em"
            | "font"
            | "i"
            | "nobr"
            | "s"
            | "small"
            | "strike"
            | "strong"
            | "tt"
            | "u"
    )
}

// HTML Standard §13.2.6.2, start tags that break out of foreign content. `font` is a
// breakout only with one of the three attributes listed in the standard.
fn is_foreign_content_breakout(tag: &str, attrs: &[HtmlTokenizerAttribute]) -> bool {
    if matches!(
        tag,
        "b" | "big"
            | "blockquote"
            | "body"
            | "br"
            | "center"
            | "code"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "em"
            | "embed"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "head"
            | "hr"
            | "i"
            | "img"
            | "li"
            | "listing"
            | "menu"
            | "meta"
            | "nobr"
            | "ol"
            | "p"
            | "pre"
            | "ruby"
            | "s"
            | "small"
            | "span"
            | "strong"
            | "strike"
            | "sub"
            | "sup"
            | "table"
            | "tt"
            | "u"
            | "ul"
            | "var"
    ) {
        return true;
    }
    tag == "font"
        && attrs
            .iter()
            .any(|attr| matches!(attr.name.as_str(), "color" | "face" | "size"))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RawCaptureKind {
    RawText,
    Rcdata,
}

#[derive(Clone, Debug)]
struct RawCapture {
    element: usize,
    kind: RawCaptureKind,
    start: usize,
}

#[derive(Clone, Debug)]
struct PendingText {
    parent: usize,
    start: usize,
    end: usize,
    text: String,
}

struct Parser {
    tokenizer: HtmlTokenizer,
    input_len: usize,
    nodes: Vec<HtmlNode>,
    stack: Vec<StackEntry>,
    recovery: HtmlRecovery,
    pending_ignored_end: Option<usize>,
    implicit_paragraph_ends: Vec<usize>,
    first_error_byte: Option<usize>,
    pending_text: Option<PendingText>,
    raw_capture: Option<RawCapture>,
    document_mode: Option<HtmlDocumentMode>,
    html_index: Option<usize>,
    head_index: Option<usize>,
    body_index: Option<usize>,
}

impl Parser {
    fn new(src: &str) -> Self {
        Self {
            tokenizer: HtmlTokenizer::new(src),
            input_len: src.len(),
            nodes: vec![HtmlNode {
                kind: HtmlNodeKind::Document,
                start: 0,
                end: src.len(),
                children: Vec::new(),
            }],
            stack: Vec::new(),
            recovery: HtmlRecovery::None,
            pending_ignored_end: None,
            implicit_paragraph_ends: Vec::new(),
            first_error_byte: None,
            pending_text: None,
            raw_capture: None,
            document_mode: None,
            html_index: None,
            head_index: None,
            body_index: None,
        }
    }

    fn note_error(&mut self, at: usize) {
        self.note_recovery(at, HtmlRecovery::Incomplete);
    }

    // A document must have just one proven family of recoveries. Unsupported
    // and mixed errors are sticky, even when followed by a proven recovery.
    fn note_recovery(&mut self, at: usize, kind: HtmlRecovery) {
        self.recovery = if self.recovery == HtmlRecovery::None || self.recovery == kind {
            kind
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

    fn current_parent(&self) -> usize {
        self.stack.last().map_or(0, |entry| entry.index)
    }

    fn current_namespace(&self) -> Namespace {
        let Some(top) = self.stack.last() else {
            return Namespace::Html;
        };
        if top.namespace == Namespace::Html || top.html_integration_point {
            Namespace::Html
        } else {
            top.namespace
        }
    }

    fn close_top(&mut self, end: usize) {
        if let Some(entry) = self.stack.pop() {
            self.nodes[entry.index].end = end;
        }
    }

    fn flush_text(&mut self) {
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

    fn stack_contains(&self, index: usize) -> bool {
        self.stack.iter().any(|entry| entry.index == index)
    }

    fn insert_synthetic_html_element(
        &mut self,
        tag: &str,
        parent: usize,
        at: usize,
        push: bool,
    ) -> usize {
        let index = self.nodes.len();
        self.nodes.push(HtmlNode {
            kind: HtmlNodeKind::Element {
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

    fn ensure_html_element(&mut self, at: usize) -> usize {
        if let Some(index) = self.html_index {
            return index;
        }
        let index = self.insert_synthetic_html_element("html", 0, at, true);
        self.html_index = Some(index);
        index
    }

    fn ensure_open_head_element(&mut self, at: usize) {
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

    fn close_head_for_body(&mut self, at: usize) {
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

    fn ensure_open_body_element(&mut self, at: usize) {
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

    fn prepare_document_insertion_for_start(&mut self, tag: &str, at: usize) {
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
            // Metadata after a closed explicit head is inserted through the head-element
            // pointer in the standard. That is relocation outside the implemented subset.
            self.note_error(at);
        }
        self.ensure_open_body_element(at);
    }

    fn finish_document_structure(&mut self) {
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

    fn prepare_document_insertion_for_text(&mut self, text: &str, at: usize) -> bool {
        let whitespace = text.chars().all(is_html_whitespace_char);
        let head_open = self
            .head_index
            .is_some_and(|head| self.stack_contains(head));
        let body_open = self
            .body_index
            .is_some_and(|body| self.stack_contains(body));
        if whitespace {
            // Whitespace before html/head/body and after body is ignored by the standard.
            return head_open || body_open;
        }
        if self.raw_capture.is_some() {
            return true;
        }
        // Character content outside raw-text/RCDATA head elements belongs in body. This
        // synthesizes the measured optional document structure instead of marking it unknown.
        self.ensure_open_body_element(at);
        true
    }

    fn apply_implicit_closures(&mut self, incoming: &str, tag_start: usize) {
        if self.current_namespace() != Namespace::Html {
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
        if is_p_closing_tag(incoming)
            && let Some(entry) = self.stack.last()
            && entry.tag == "p"
        {
            self.implicit_paragraph_ends.push(tag_start);
            self.close_top(tag_start);
        }
        match incoming {
            "li" => self.close_same_scope(&["li"], &["ul", "ol", "menu", "template"], tag_start),
            "dt" | "dd" => {
                self.close_same_scope(&["dt", "dd"], &["dl", "template"], tag_start);
            }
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
        while let Some(top) = self.stack.last() {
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

    fn in_table_text_position(&self) -> bool {
        self.stack.last().is_some_and(|entry| {
            matches!(
                entry.tag.as_str(),
                "table" | "colgroup" | "tbody" | "thead" | "tfoot" | "tr"
            )
        })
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

    fn process_character(&mut self, text: String, start: usize, end: usize) {
        if let Some(capture) = &mut self.raw_capture
            && capture.kind == RawCaptureKind::RawText
        {
            return;
        }
        let mut text = text;
        if !self.prepare_document_insertion_for_text(&text, start) {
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
        let parent = self.current_parent();
        self.push_text(text, start, end, parent);
    }

    fn finish_raw_capture(&mut self, body_end: usize) {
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

    fn process_start_tag(
        &mut self,
        token_name: String,
        token_attrs: Vec<HtmlTokenizerAttribute>,
        self_closing: bool,
        token_start: usize,
        token_end: usize,
    ) {
        self.flush_text();
        self.prepare_document_insertion_for_start(&token_name, token_start);
        self.apply_implicit_closures(&token_name, token_start);
        if self.current_namespace() != Namespace::Html
            && is_foreign_content_breakout(&token_name, &token_attrs)
        {
            // The standard pops out of foreign content for these tags. That insertion-mode
            // transition is outside the implemented subset; mark the tree as recovered.
            self.note_error(token_start);
        }
        self.detect_table_start_tag(&token_name, token_start);

        let parent_namespace = self.current_namespace();
        let element_namespace = match parent_namespace {
            Namespace::Html => match token_name.as_str() {
                "svg" => Namespace::Svg,
                "math" => Namespace::MathMl,
                _ => Namespace::Html,
            },
            Namespace::Svg => Namespace::Svg,
            Namespace::MathMl => Namespace::MathMl,
        };
        let mut tag = token_name;
        adjust_svg_tag_name(&mut tag, parent_namespace);
        let mut attrs: Vec<HtmlAttribute> = token_attrs
            .into_iter()
            .map(|attr| HtmlAttribute {
                name: attr.name,
                value: attr.has_value.then_some(attr.value),
                namespace: None,
                prefix: None,
            })
            .collect();
        if element_namespace != Namespace::Html {
            adjust_foreign_attributes(&mut attrs, element_namespace);
        }

        let html_integration_point = match element_namespace {
            Namespace::Html => false,
            Namespace::Svg => matches!(tag.as_str(), "foreignObject" | "desc" | "title"),
            Namespace::MathMl => {
                matches!(tag.as_str(), "mi" | "mo" | "mn" | "ms" | "mtext")
                    || (tag == "annotation-xml"
                        && attrs.iter().any(|attr| {
                            attr.name == "encoding"
                                && attr.value.as_deref().is_some_and(|value| {
                                    ascii_eq(value, "text/html")
                                        || ascii_eq(value, "application/xhtml+xml")
                                })
                        }))
            }
        };

        let parent = self.current_parent();
        let index = self.nodes.len();
        self.nodes.push(HtmlNode {
            kind: HtmlNodeKind::Element {
                tag: tag.clone(),
                attrs,
                start_tag_start: token_start,
                start_tag_end: token_end,
                raw_text_range: None,
                self_closing,
            },
            start: token_start,
            end: token_end,
            children: Vec::new(),
        });
        self.nodes[parent].children.push(index);
        if element_namespace == Namespace::Html {
            match tag.as_str() {
                "html" if self.html_index.is_none() => self.html_index = Some(index),
                "head" if self.head_index.is_none() => self.head_index = Some(index),
                "body" | "frameset" if self.body_index.is_none() => {
                    self.body_index = Some(index);
                }
                _ => {}
            }
        }

        let html_void = element_namespace == Namespace::Html && is_void_element(&tag);
        if element_namespace == Namespace::Html && self_closing && !html_void {
            // Self-closing syntax on a non-void HTML element is a tree-construction parse
            // error; the element remains open, matching the standard's recovery.
            self.note_error(token_start);
        }
        if html_void || (element_namespace != Namespace::Html && self_closing) {
            return;
        }

        self.stack.push(StackEntry {
            index,
            tag: tag.clone(),
            namespace: element_namespace,
            html_integration_point,
        });
        if element_namespace == Namespace::Html {
            if tag == "script" {
                self.raw_capture = Some(RawCapture {
                    element: index,
                    kind: RawCaptureKind::RawText,
                    start: token_end,
                });
                self.tokenizer.set_state(HtmlTokenizerState::ScriptData);
            } else if is_rawtext_element(&tag) {
                // The text of `xmp` is on the page.
                let kind = if tag == "xmp" {
                    RawCaptureKind::Rcdata
                } else {
                    RawCaptureKind::RawText
                };
                self.raw_capture = Some(RawCapture {
                    element: index,
                    kind,
                    start: token_end,
                });
                self.tokenizer.set_state(HtmlTokenizerState::Rawtext);
            } else if is_rcdata_element(&tag) {
                self.raw_capture = Some(RawCapture {
                    element: index,
                    kind: RawCaptureKind::Rcdata,
                    start: token_end,
                });
                self.tokenizer.set_state(HtmlTokenizerState::Rcdata);
            } else if tag == "plaintext" {
                self.tokenizer.set_state(HtmlTokenizerState::Plaintext);
            }
        }
    }

    // In body, a stray paragraph end creates an empty paragraph. Limit
    // recovery to a sibling block that just closed an explicit paragraph.
    // Never infer scope through a table, template or foreign integration point.
    fn recover_paragraph_end(&mut self, at: usize) -> bool {
        let parent = self.current_parent();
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
            || !self.stack.iter().any(|e| Some(e.index) == self.body_index)
            || self.stack.iter().any(|e| {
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
        {
            return false;
        }
        self.insert_synthetic_html_element("p", parent, at, false);
        self.note_recovery(at, HtmlRecovery::ImpliedParagraph);
        true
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

    fn process_end_tag(&mut self, tag: String, token_start: usize, token_end: usize) {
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
        for index in (0..self.stack.len()).rev() {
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
            if self.can_ignore_flow_end(&tag) {
                self.pending_ignored_end = Some(token_start);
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
        for index in (match_pos + 1..self.stack.len()).rev() {
            if !is_optional_end_tag(&self.stack[index].tag) {
                self.note_error(token_start);
            }
            self.close_top(token_start);
        }
        self.close_top(token_end);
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
                self.note_error(at);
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
            HtmlTokenizerTokenKind::Comment(_)
            | HtmlTokenizerTokenKind::Doctype { .. }
            | HtmlTokenizerTokenKind::ProcessingInstruction { .. } => {
                self.flush_text();
            }
        }
    }

    fn run(mut self) -> (HtmlDocument, HtmlRecovery) {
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
            self.note_error(at);
        }
        self.finish_document_structure();
        self.finish_raw_capture(self.input_len);
        while let Some(entry) = self.stack.pop() {
            if !is_optional_end_tag(&entry.tag) {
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
            parse_errors: self.first_error_byte.is_some(),
            first_error_byte: self.first_error_byte,
            document_mode: self.document_mode.unwrap_or(HtmlDocumentMode::Quirks),
        };
        (document, self.recovery)
    }
}

#[derive(Clone, Debug, Default)]
struct DoctypeToken {
    name: Option<String>,
    public_id: Option<String>,
    system_id: Option<String>,
    force_quirks: bool,
}

fn ascii_eq(left: &str, right: &str) -> bool {
    left.as_bytes().eq_ignore_ascii_case(right.as_bytes())
}

fn ascii_starts_with(value: &str, prefix: &str) -> bool {
    value.len() >= prefix.len()
        && value
            .as_bytes()
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

const QUIRKS_PUBLIC_EXACT: &[&str] = &[
    "-//W3O//DTD W3 HTML Strict 3.0//EN//",
    "-/W3C/DTD HTML 4.0 Transitional/EN",
    "HTML",
];
const QUIRKS_SYSTEM_EXACT: &str = "http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd";
const QUIRKS_PUBLIC_PREFIXES: &[&str] = &[
    "+//Silmaril//dtd html Pro v0r11 19970101//",
    "-//AS//DTD HTML 3.0 asWedit + extensions//",
    "-//AdvaSoft Ltd//DTD HTML 3.0 asWedit + extensions//",
    "-//IETF//DTD HTML 2.0 Level 1//",
    "-//IETF//DTD HTML 2.0 Level 2//",
    "-//IETF//DTD HTML 2.0 Strict Level 1//",
    "-//IETF//DTD HTML 2.0 Strict Level 2//",
    "-//IETF//DTD HTML 2.0 Strict//",
    "-//IETF//DTD HTML 2.0//",
    "-//IETF//DTD HTML 2.1E//",
    "-//IETF//DTD HTML 3.0//",
    "-//IETF//DTD HTML 3.2 Final//",
    "-//IETF//DTD HTML 3.2//",
    "-//IETF//DTD HTML 3//",
    "-//IETF//DTD HTML Level 0//",
    "-//IETF//DTD HTML Level 1//",
    "-//IETF//DTD HTML Level 2//",
    "-//IETF//DTD HTML Level 3//",
    "-//IETF//DTD HTML Strict Level 0//",
    "-//IETF//DTD HTML Strict Level 1//",
    "-//IETF//DTD HTML Strict Level 2//",
    "-//IETF//DTD HTML Strict Level 3//",
    "-//IETF//DTD HTML Strict//",
    "-//IETF//DTD HTML//",
    "-//Metrius//DTD Metrius Presentational//",
    "-//Microsoft//DTD Internet Explorer 2.0 HTML Strict//",
    "-//Microsoft//DTD Internet Explorer 2.0 HTML//",
    "-//Microsoft//DTD Internet Explorer 2.0 Tables//",
    "-//Microsoft//DTD Internet Explorer 3.0 HTML Strict//",
    "-//Microsoft//DTD Internet Explorer 3.0 HTML//",
    "-//Microsoft//DTD Internet Explorer 3.0 Tables//",
    "-//Netscape Comm. Corp.//DTD HTML//",
    "-//Netscape Comm. Corp.//DTD Strict HTML//",
    "-//O'Reilly and Associates//DTD HTML 2.0//",
    "-//O'Reilly and Associates//DTD HTML Extended 1.0//",
    "-//O'Reilly and Associates//DTD HTML Extended Relaxed 1.0//",
    "-//SQ//DTD HTML 2.0 HoTMetaL + extensions//",
    "-//SoftQuad Software//DTD HoTMetaL PRO 6.0::19990601::extensions to HTML 4.0//",
    "-//SoftQuad//DTD HoTMetaL PRO 4.0::19971010::extensions to HTML 4.0//",
    "-//Spyglass//DTD HTML 2.0 Extended//",
    "-//Sun Microsystems Corp.//DTD HotJava HTML//",
    "-//Sun Microsystems Corp.//DTD HotJava Strict HTML//",
    "-//W3C//DTD HTML 3 1995-03-24//",
    "-//W3C//DTD HTML 3.2 Draft//",
    "-//W3C//DTD HTML 3.2 Final//",
    "-//W3C//DTD HTML 3.2//",
    "-//W3C//DTD HTML 3.2S Draft//",
    "-//W3C//DTD HTML 4.0 Frameset//",
    "-//W3C//DTD HTML 4.0 Transitional//",
    "-//W3C//DTD HTML Experimental 19960712//",
    "-//W3C//DTD HTML Experimental 970421//",
    "-//W3C//DTD W3 HTML//",
    "-//W3O//DTD W3 HTML 3.0//",
    "-//WebTechs//DTD Mozilla HTML 2.0//",
    "-//WebTechs//DTD Mozilla HTML//",
];
const HTML401_PUBLIC_PREFIXES: &[&str] = &[
    "-//W3C//DTD HTML 4.01 Frameset//",
    "-//W3C//DTD HTML 4.01 Transitional//",
];
const LIMITED_QUIRKS_PUBLIC_PREFIXES: &[&str] = &[
    "-//W3C//DTD XHTML 1.0 Frameset//",
    "-//W3C//DTD XHTML 1.0 Transitional//",
];

fn doctype_mode(token: &DoctypeToken) -> HtmlDocumentMode {
    let public = token.public_id.as_deref().unwrap_or_default();
    let system = token.system_id.as_deref();
    let system_missing_or_empty = system.is_none_or(|value| value.is_empty());
    let quirks = token.force_quirks
        || token.name.as_deref() != Some("html")
        || QUIRKS_PUBLIC_EXACT
            .iter()
            .any(|exact| ascii_eq(public, exact))
        || system.is_some_and(|value| ascii_eq(value, QUIRKS_SYSTEM_EXACT))
        || QUIRKS_PUBLIC_PREFIXES
            .iter()
            .any(|prefix| ascii_starts_with(public, prefix))
        || (system_missing_or_empty
            && HTML401_PUBLIC_PREFIXES
                .iter()
                .any(|prefix| ascii_starts_with(public, prefix)));
    if quirks {
        return HtmlDocumentMode::Quirks;
    }
    let limited = LIMITED_QUIRKS_PUBLIC_PREFIXES
        .iter()
        .any(|prefix| ascii_starts_with(public, prefix))
        || (!system_missing_or_empty
            && HTML401_PUBLIC_PREFIXES
                .iter()
                .any(|prefix| ascii_starts_with(public, prefix)));
    if limited {
        HtmlDocumentMode::LimitedQuirks
    } else {
        HtmlDocumentMode::NoQuirks
    }
}

/// Parse an HTML document according to the HTML Standard tokenization and tree rules.
pub fn parse(src: &str) -> HtmlDocument {
    parse_with_recovery(src).0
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
    /// The document cannot supply complete structural evidence.
    Incomplete,
}

/// Return the same document as `parse` together with its recovery classification.
pub fn parse_with_recovery(src: &str) -> (HtmlDocument, HtmlRecovery) {
    Parser::new(src).run()
}

#[cfg(test)]
mod tests {
    use super::*;

    // HTML §13.2.6.4.7: a rule in a select ends the open option and its group.
    #[test]
    fn a_rule_in_a_select_stands_between_its_options() {
        let (doc, _) = parse_with_recovery(
            "<body><select><optgroup label=A><option>One<hr><option>Two</select><p>x<hr>",
        );
        let child_tags = |tag: &str| {
            let parent = doc.nodes.iter().find(|node| node.tag() == Some(tag));
            let children = &parent.expect("parent").children;
            let tags = children.iter().filter_map(|&at| doc.nodes[at].tag());
            tags.collect::<Vec<_>>()
        };
        assert_eq!(child_tags("select"), ["optgroup", "hr", "option"]);
        assert_eq!(child_tags("optgroup"), ["option"]);
        assert_eq!(child_tags("body"), ["select", "p", "hr"]);
    }

    // HTML §13.2.6.4.7: only the end tag of an `<xmp>` ends its text.
    #[test]
    fn an_xmp_element_holds_text_only() {
        let (doc, _) = parse_with_recovery("<body><xmp><b>x</b></xmp>");
        let xmp = doc.nodes.iter().find(|node| node.tag() == Some("xmp"));
        assert_eq!(xmp.expect("xmp").children.len(), 1);
        assert!(doc.nodes.iter().all(|node| node.tag() != Some("b")));
    }

    #[test]
    fn implicit_paragraph_end_preserves_script_order_without_inventing_a_start_tag() {
        let html = "<body><script>before()</script><p>A<div>B</div> or <div>C</div></p><p>D</p><script>after()</script></body>";
        let (doc, recovery) = parse_with_recovery(html);
        assert_eq!(recovery, HtmlRecovery::ImpliedParagraph);
        let at = html.find("</p>").expect("stray end");
        assert!(doc.parse_errors);
        assert_eq!(doc.first_error_byte, Some(at));
        let body = doc
            .nodes
            .iter()
            .find(|n| n.tag() == Some("body"))
            .expect("body");
        let tags: Vec<_> = body
            .children
            .iter()
            .filter_map(|&i| doc.nodes[i].tag())
            .collect();
        assert_eq!(tags, ["script", "p", "div", "div", "p", "p", "script"]);
        let implied = doc.nodes.iter().find(|n| n.start == at).expect("implied p");
        assert!(implied.children.is_empty() && implied.start == implied.end);
        assert!(
            matches!(implied.kind,HtmlNodeKind::Element{start_tag_start,start_tag_end,..} if start_tag_start==at && start_tag_end==at)
        );
        for bad in [
            "<p></p><div></div></p>",
            "<p><div></div></p></p>",
            "<p><div></div></p><script>",
            "<p><div></div></p><i data-a data-a></i>",
            "<p><em><div></div></p>",
            "<template><p><div></div></p></template>",
            "<svg><foreignObject><p><div></div></p></foreignObject></svg>",
            "<table><tr><td><p><div></div></p></td></tr></table>",
        ] {
            assert_eq!(
                parse_with_recovery(bad).1,
                HtmlRecovery::Incomplete,
                "{bad}"
            );
        }
    }

    #[test]
    fn a_line_break_after_the_start_tag_of_preformatted_text_is_dropped() {
        // HTML Standard §13.2.6.4.7, start tag "pre", "listing" and "textarea".
        for (html, text) in [
            ("<pre>\none\n</pre>", "one\n"),
            ("<pre>\n\none</pre>", "\none"),
            ("<textarea>\none</textarea>", "one"),
            ("<listing>\r\none</listing>", "one"),
            ("<div>\none</div>", "\none"),
        ] {
            let document = parse(html);
            let found = document
                .nodes
                .iter()
                .find_map(|node| match &node.kind {
                    HtmlNodeKind::Text { text } => Some((text.as_str(), node.start)),
                    _ => None,
                })
                .expect("text");
            assert_eq!(found.0, text, "{html}");
            assert!(html[found.1..].starts_with(text), "{html}");
        }
    }

    #[test]
    fn redundant_data_attributes_preserve_diagnostics_and_exact_tag_spans() {
        let html = r#"<!doctype html><main>한글<i DATA-id="a&amp;b" data-id="a&#38;b" data-x data-x data-x></i></main>"#;
        let (doc, recovery) = parse_with_recovery(html);
        assert_eq!(recovery, HtmlRecovery::RedundantDataAttributes);
        assert_eq!(doc, parse(html));
        assert!(doc.parse_errors);
        let start = html.find("<i ").expect("start");
        let end = html.find("</i>").expect("end");
        assert_eq!(doc.first_error_byte, Some(end));
        let node = doc.nodes.iter().find(|n| n.tag() == Some("i")).expect("i");
        assert_eq!(node.start, start);
        assert_eq!(node.attrs().len(), 2);
        assert_eq!(node.attr("data-id"), Some(Some("a&b")));
        assert_eq!(node.attr("data-x"), Some(None));
        assert_eq!(parse_with_recovery("<i data-x></i>").1, HtmlRecovery::None);
    }

    #[test]
    fn duplicate_classes_keep_the_first_attribute_and_exact_source_range() {
        let html = r#"<main>첫<svg CLASS="original" role="img" class="ignored"><path/></svg><section class class=b></section></main>"#;
        let (doc, recovery) = parse_with_recovery(html);
        assert_eq!(recovery, HtmlRecovery::DuplicateClass);
        assert!(doc.parse_errors);
        assert_eq!(doc.first_error_byte, html.find("<path"));
        let svg = doc
            .nodes
            .iter()
            .find(|n| n.tag() == Some("svg"))
            .expect("svg");
        assert_eq!(svg.attr("class"), Some(Some("original")));
        assert_eq!(svg.attr("role"), Some(Some("img")));
        assert_eq!(svg.attrs().len(), 2);
        assert_eq!(svg.start, html.find("<svg").expect("start"));
        assert_eq!(svg.end, html.find("<section").expect("end"));
        let section = doc
            .nodes
            .iter()
            .find(|n| n.tag() == Some("section"))
            .expect("section");
        assert_eq!(section.attr("class"), Some(None));
        for bad in [
            "<script class=a class=b></script>",
            "<svg><path class=a class=b /></svg>",
            "<math class=a class=b></math>",
            "<p id=a id=b>",
            "<i class=a class=b data-x data-x></i>",
            "<p class=a class=b><script src=a src=b></script>",
            "<div class=a class=b>",
            "<span class=a class=b></span><div",
        ] {
            assert_eq!(
                parse_with_recovery(bad).1,
                HtmlRecovery::Incomplete,
                "{bad}"
            );
        }
    }

    #[test]
    fn ignored_flow_end_retains_whitespace_in_the_leaf_until_the_parent_end() {
        let html = "<main><section><span></unused> \n</section><div><canvas></other></div></main>";
        let (doc, recovery) = parse_with_recovery(html);
        assert_eq!(recovery, HtmlRecovery::IgnoredFlowEnd);
        assert!(doc.parse_errors);
        assert_eq!(doc.first_error_byte, html.find("</unused>"));
        let span = doc
            .nodes
            .iter()
            .find(|n| n.tag() == Some("span"))
            .expect("span");
        assert_eq!(span.end, html.find("</section>").expect("parent end"));
        assert_eq!(span.children.len(), 1);
        assert_eq!(
            doc.nodes[span.children[0]].start,
            html.find(" \n").expect("space")
        );
        assert!(
            doc.nodes
                .iter()
                .all(|n| !matches!(n.tag(), Some("unused" | "other")))
        );
        for bad in [
            "<div><span></unused>",
            "<div><span></unused></span></div>",
            "<div><span></unused></other></div>",
            "<div><span></unused>text</div>",
            "<div><span></unused><script></script></div>",
            "<div><span>text</unused></div>",
            "<div><span></p></div>",
            "<div><span></br></div>",
            "<div><span></script></div>",
            "<div><b></unused></div>",
            "<section><div><span></unused></section>",
            "<template><div><span></unused></div></template>",
            "<table><tr><td><div><span></unused></div></td></tr></table>",
            "<div><span></unused></div><article>",
            "<div><span></unused></div><i class=a class=b></i>",
            "<div><span></unused></div><p><div></div></p>",
        ] {
            assert_eq!(
                parse_with_recovery(bad).1,
                HtmlRecovery::Incomplete,
                "{bad}"
            );
        }
    }

    #[test]
    fn a_redundant_marker_never_hides_other_recovery() {
        for fragment in [
            "<p data-x=a data-x=b>",
            "<p data-x=a data-x=a data-x=b>",
            "<p data-x data-x=''>",
            "<p data- data->",
            "<p data-x:y data-x:y>",
            "<p class=a class=a>",
            "<script src=a src=a></script>",
            "<svg data-x data-x></svg>",
            "<svg><path data-x data-x /></svg>",
            "<math data-x data-x></math>",
            "<math><mrow data-x data-x></mrow></math>",
            "<div></div data-x data-x>",
            "<article>",
            "<div",
            "<div></span></div>",
            "<b><i></b></i>",
            "<table>stray</table>",
            "<span>\u{0001}</span>",
        ] {
            let src = format!("<!doctype html><div data-marker data-marker></div>{fragment}");
            let (doc, recovery) = parse_with_recovery(&src);
            assert!(doc.parse_errors);
            assert_eq!(recovery, HtmlRecovery::Incomplete, "{fragment}");
        }
    }

    #[test]
    fn parses_bare_gt_and_unambiguous_ampersand_without_errors() {
        let html = concat!(
            "<!doctype html><html lang=\"en\"><head>",
            "<title>App - Docs & Style Guide</title>",
            "<link rel=\"stylesheet\" crossorigin href=\"/assets/app.css\">",
            "</head><body>",
            "<pre><code><span>&lt;div</span><span>></span><span>/></span></code></pre>",
            "<p>Free & open source</p>",
            "<script type=\"module\" crossorigin src=\"/assets/index.js\"></script>",
            "</body></html>"
        );
        let doc = parse(html);
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        let title = doc
            .nodes
            .iter()
            .find(|n| n.tag() == Some("title"))
            .expect("title");
        assert_eq!(title.children.len(), 1);
        let title_text =
            &html[doc.nodes[title.children[0]].start..doc.nodes[title.children[0]].end];
        assert_eq!(title_text, "App - Docs & Style Guide");
        assert!(doc.nodes.iter().any(|n| n.tag() == Some("link")
            && n.attr("href") == Some(Some("/assets/app.css"))));
        assert!(doc.nodes.iter().any(|n| n.tag() == Some("script")
            && n.attr("type") == Some(Some("module"))
            && n.attr("crossorigin") == Some(None)
            && n.attr("src") == Some(Some("/assets/index.js"))));
    }

    #[test]
    fn parses_inline_svg_sprites_with_self_closing_and_explicit_end_tags() {
        let html = concat!(
            "<!doctype html><html><body>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" style=\"display: none;\">",
            "<defs><symbol id=\"a\" viewBox=\"0 0 24 24\"><path d=\"M0 0\" fill=\"#fff\"/></symbol>",
            "<symbol id=\"b\"><path d=\"M1 1\"></path><line x1=\"0\" y1=\"0\"></line></symbol></defs>",
            "</svg><div id=\"app\"></div></body></html>"
        );
        let doc = parse(html);
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        let div = doc
            .nodes
            .iter()
            .find(|n| n.tag() == Some("div"))
            .expect("div");
        assert_eq!(div.attr("id"), Some(Some("app")));
    }

    #[test]
    fn adjusts_foreign_content_attribute_names_and_namespaces() {
        let html = concat!(
            "<!doctype html><html><body>",
            "<svg viewBox=\"0 0 24 24\" preserveAspectRatio=\"xMidYMid meet\" ",
            "xmlns:xlink=\"http://www.w3.org/1999/xlink\">",
            "<linearGradient gradientUnits=\"userSpaceOnUse\" xlink:href=\"#base\" xml:space=\"preserve\">",
            "</linearGradient></svg><math definitionURL=\"#definition\"></math></body></html>"
        );
        let doc = parse(html);
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        let svg = doc
            .nodes
            .iter()
            .find(|node| node.tag() == Some("svg"))
            .expect("svg");
        let svg_names: Vec<_> = svg
            .attrs()
            .iter()
            .map(HtmlAttribute::qualified_name)
            .collect();
        assert!(svg_names.contains(&"viewBox".to_owned()));
        assert!(svg_names.contains(&"preserveAspectRatio".to_owned()));
        assert!(!svg_names.contains(&"viewbox".to_owned()));
        let gradient = doc
            .nodes
            .iter()
            .find(|node| node.tag() == Some("linearGradient"))
            .expect("gradient");
        assert!(
            gradient
                .attrs()
                .iter()
                .any(|attr| attr.qualified_name() == "gradientUnits")
        );
        let xlink_href = gradient
            .attrs()
            .iter()
            .find(|attr| attr.qualified_name() == "xlink:href")
            .expect("xlink href");
        assert_eq!(xlink_href.name, "href");
        assert_eq!(xlink_href.prefix, Some("xlink"));
        assert_eq!(xlink_href.namespace, Some(HtmlAttributeNamespace::XLink));
        let xml_space = gradient
            .attrs()
            .iter()
            .find(|attr| attr.qualified_name() == "xml:space")
            .expect("xml space");
        assert_eq!(xml_space.namespace, Some(HtmlAttributeNamespace::Xml));
        let math = doc
            .nodes
            .iter()
            .find(|node| node.tag() == Some("math"))
            .expect("math");
        assert!(
            math.attrs()
                .iter()
                .any(|attr| attr.qualified_name() == "definitionURL")
        );
    }

    #[test]
    fn parses_script_data_escaped_and_json_and_template() {
        let html = concat!(
            "<!doctype html><html><body>",
            "<template><div class=\"tpl\">hi</div></template>",
            "<script>/* <!-- <script>x</script> --> */ const a = 1;</script>",
            "<script type=\"application/json\" id=\"data\">{\"a\":\"<b>\"}</script>",
            "<input value>",
            "</body></html>"
        );
        let doc = parse(html);
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        let scripts: Vec<_> = doc
            .nodes
            .iter()
            .filter(|n| n.tag() == Some("script"))
            .collect();
        assert_eq!(scripts.len(), 2);
        let range = scripts[0].raw_text_range().expect("script raw text");
        assert_eq!(
            &html[range.0..range.1],
            "/* <!-- <script>x</script> --> */ const a = 1;"
        );
    }

    #[test]
    fn detects_malformed_tags_and_truncated_tails() {
        let malformed =
            "<!doctype html><html><body><div <>Broken</div><a href=\"/p.html\">P</a></body></html>";
        let doc = parse(malformed);
        assert!(doc.parse_errors);
        assert!(
            doc.nodes
                .iter()
                .any(|n| n.tag() == Some("a") && n.attr("href") == Some(Some("/p.html")))
        );

        let truncated_tag = "<!doctype html><html><body><p>ok</p><div class=\"unclosed";
        let doc2 = parse(truncated_tag);
        assert!(doc2.parse_errors);

        let unclosed_div = "<!doctype html><html><body><div><span>tail</body></html>";
        let doc3 = parse(unclosed_div);
        assert!(doc3.parse_errors);

        let unclosed_style = "<!doctype html><html><head><style>body { color: red; ";
        let doc4 = parse(unclosed_style);
        assert!(doc4.parse_errors);
    }

    #[test]
    fn decodes_character_references_once_in_text_and_attributes() {
        let html = concat!(
            "<!doctype html><html><body>",
            "<p title=\"&amp;lt; &NotEqualTilde;\">A &amp;lt; &NotEqualTilde;</p>",
            "</body></html>"
        );
        let doc = parse(html);
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        let p = doc
            .nodes
            .iter()
            .find(|node| node.tag() == Some("p"))
            .expect("p");
        assert_eq!(
            p.attr("title"),
            Some(Some("&lt; ≂\u{338}")),
            "attribute references are decoded exactly once"
        );
        let text_index = p.children[0];
        let HtmlNodeKind::Text { text } = &doc.nodes[text_index].kind else {
            panic!("expected text child");
        };
        assert_eq!(text, "A &lt; ≂\u{338}");
    }

    #[test]
    fn marks_misnested_formatting_as_recovery_without_reordering() {
        let doc = parse("<!doctype html><html><body><b><i>text</b></i></body></html>");
        assert!(doc.parse_errors);
        assert_eq!(
            doc.first_error_byte,
            html_byte(
                "<!doctype html><html><body><b><i>text</b></i></body></html>",
                "</b>"
            )
        );
    }

    #[test]
    fn marks_non_whitespace_table_text_and_stray_table_elements_as_recovery() {
        let doc = parse(
            "<!doctype html><html><body><table>text<tr><td>x</td></tr></table></body></html>",
        );
        assert!(doc.parse_errors);
        let doc = parse("<!doctype html><html><body><table><div>x</div></table></body></html>");
        assert!(doc.parse_errors);
    }

    #[test]
    fn omitted_table_groups_follow_the_first_child_and_stop_at_section_boundaries() {
        let html = "<table><col><col><tr><td>A<tr><td>B<tfoot><tr><td>C</tfoot><tr><td>D</table>";
        let (doc, recovery) = parse_with_recovery(html);
        assert_eq!(recovery, HtmlRecovery::None);
        let table = doc
            .nodes
            .iter()
            .find(|n| n.tag() == Some("table"))
            .expect("table");
        let groups = table
            .children
            .iter()
            .map(|&i| &doc.nodes[i])
            .collect::<Vec<_>>();
        let tags = groups.iter().filter_map(|n| n.tag()).collect::<Vec<_>>();
        assert_eq!(tags, ["colgroup", "tbody", "tfoot", "tbody"]);
        for (g, tag, count) in [
            (groups[0], "col", 2),
            (groups[1], "tr", 2),
            (groups[3], "tr", 1),
        ] {
            assert_eq!(g.children.len(), count);
            assert!(g.children.iter().all(|&i| doc.nodes[i].tag() == Some(tag)));
            let first = &doc.nodes[g.children[0]];
            assert_eq!(g.start, first.start);
            assert!(
                matches!(g.kind, HtmlNodeKind::Element {start_tag_start,start_tag_end,..} if start_tag_start==first.start && start_tag_start==start_tag_end)
            );
        }
        assert_eq!(groups[0].end, groups[1].start);
        assert_eq!(groups[1].end, groups[2].start);
        assert_eq!(groups[3].end, html.find("</table>").expect("end"));
    }

    #[test]
    fn nested_tables_have_independent_groups_and_invalid_content_stays_incomplete() {
        let html = "<table><tbody><tr><td><table><tr><td>nested</table></td></tr></tbody></table>";
        let (doc, recovery) = parse_with_recovery(html);
        assert_eq!(recovery, HtmlRecovery::None);
        let groups = doc
            .nodes
            .iter()
            .filter(|n| n.tag() == Some("tbody"))
            .collect::<Vec<_>>();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].start, html.find("<tbody>").expect("explicit"));
        assert_eq!(groups[1].start, html.rfind("<tr>").expect("nested"));
        for html in [
            "<table><col>stray<tr></tr></table>",
            "<table><tr>text</tr></table>",
            "<table><td>cell</td></table>",
        ] {
            assert_eq!(
                parse_with_recovery(html).1,
                HtmlRecovery::Incomplete,
                "{html}"
            );
        }
    }

    #[test]
    fn trailing_closed_phrasing_keeps_the_proven_paragraph_break() {
        let html = "<article><p><pre>x</pre> note <strong>y</strong></p></article>";
        let (doc, recovery) = parse_with_recovery(html);
        assert_eq!(recovery, HtmlRecovery::ImpliedParagraph);
        let at = html.find("</p>").expect("close");
        assert!(
            doc.nodes
                .iter()
                .any(|n| n.tag() == Some("p") && n.start == at && n.end == at)
        );
        for bad in [
            "<strong>y</strong></p>",
            "<p><pre>x</pre><strong>y</p></strong>",
            "<p><div></div><script></script></p>",
        ] {
            assert_eq!(
                parse_with_recovery(bad).1,
                HtmlRecovery::Incomplete,
                "{bad}"
            );
        }
    }

    #[test]
    fn well_formed_tables_do_not_get_false_recovery_markers() {
        let doc = parse(
            "<!doctype html><html><body><table>\n  <thead><tr><th>H</th></tr></thead>\n  <tbody><tr><td>x</td></tr></tbody>\n</table></body></html>",
        );
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
    }

    fn html_byte(haystack: &str, needle: &str) -> Option<usize> {
        haystack.find(needle)
    }

    #[test]
    fn synthesizes_measured_optional_document_structure() {
        let doc = parse("<!doctype html><title>Hi</title><p>text</p>");
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        let html_index = doc
            .nodes
            .iter()
            .position(|node| node.tag() == Some("html"))
            .expect("html");
        let head = doc
            .nodes
            .iter()
            .find(|node| node.tag() == Some("head"))
            .expect("head");
        let body = doc
            .nodes
            .iter()
            .find(|node| node.tag() == Some("body"))
            .expect("body");
        assert!(doc.nodes[0].children.contains(&html_index));
        assert!(
            head.children
                .iter()
                .any(|&child| { doc.nodes[child].tag() == Some("title") })
        );
        assert!(
            body.children
                .iter()
                .any(|&child| { doc.nodes[child].tag() == Some("p") })
        );

        let doc = parse("<!doctype html><html><div>text</div></html>");
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        let body = doc
            .nodes
            .iter()
            .find(|node| node.tag() == Some("body"))
            .expect("body");
        assert!(
            body.children
                .iter()
                .any(|&child| doc.nodes[child].tag() == Some("div"))
        );

        // A division inside an explicit head still closes that head. The later stray
        // `</head>` is parse-error evidence even though the division itself is placed in body.
        let doc = parse("<!doctype html><html><head><div>text</div></head></html>");
        assert!(doc.parse_errors);
    }

    #[test]
    fn reprocesses_after_body_content_in_the_same_body() {
        let doc = parse(
            "<!doctype html><html><body><main>x</main></body></html><script type=\"module\">late()</script>",
        );
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        let body = doc
            .nodes
            .iter()
            .find(|node| node.tag() == Some("body"))
            .expect("body");
        assert!(
            body.children
                .iter()
                .any(|&child| doc.nodes[child].tag() == Some("script"))
        );
    }

    #[test]
    fn empty_doctype_document_still_has_document_structure() {
        let doc = parse("<!doctype html>");
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        for tag in ["html", "head", "body"] {
            assert!(
                doc.nodes.iter().any(|node| node.tag() == Some(tag)),
                "missing {tag}: {doc:?}"
            );
        }
    }

    #[test]
    fn doctype_selects_the_document_mode() {
        assert_eq!(
            parse("<!doctype html><p>x</p>").document_mode,
            HtmlDocumentMode::NoQuirks
        );
        assert_eq!(parse("<p>x</p>").document_mode, HtmlDocumentMode::Quirks);
        assert_eq!(
            parse("<!--x--><!DOCTYPE HTML><p>x</p>").document_mode,
            HtmlDocumentMode::NoQuirks
        );
        assert_eq!(
            parse(r#"<!doctype html PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN"><p>x</p>"#)
                .document_mode,
            HtmlDocumentMode::Quirks
        );
        assert_eq!(
            parse(
                r#"<!doctype html PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd"><p>x</p>"#
            )
            .document_mode,
            HtmlDocumentMode::LimitedQuirks
        );
    }

    #[test]
    fn allows_optional_end_tags_and_unquoted_slash_values() {
        let html = "<!doctype html><html><head><title>Hi</title></head><body><a href=/docs/intro>Intro</a><p>One<p>Two<ul><li>A<li>B</ul></body></html>";
        let doc = parse(html);
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        assert!(
            doc.nodes
                .iter()
                .any(|n| n.tag() == Some("a") && n.attr("href") == Some(Some("/docs/intro")))
        );
    }
}
