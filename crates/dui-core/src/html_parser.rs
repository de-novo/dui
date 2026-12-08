//! Clean-room HTML Standard (§13.2) tokenizer and tree builder with exact UTF-8 byte offsets.
//!
//! Keeps every element, start tag, raw-text body and text span tied to exact source byte offsets
//! and records genuine syntax/truncation errors without rejecting valid HTML constructs such as
//! bare `>` or unambiguous `&` in text/RCDATA, foreign-content self-closing tags, or optional end
//! tags.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlAttribute {
    pub name: String,
    pub value: Option<String>,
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
    Text,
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
            HtmlNodeKind::Document | HtmlNodeKind::Text => None,
        }
    }

    pub fn attrs(&self) -> &[HtmlAttribute] {
        match &self.kind {
            HtmlNodeKind::Element { attrs, .. } => attrs.as_slice(),
            HtmlNodeKind::Document | HtmlNodeKind::Text => &[],
        }
    }

    pub fn attr(&self, name: &str) -> Option<Option<&str>> {
        self.attrs()
            .iter()
            .find(|attr| attr.name.eq_ignore_ascii_case(name))
            .map(|attr| attr.value.as_deref())
    }

    pub fn raw_text_range(&self) -> Option<(usize, usize)> {
        match &self.kind {
            HtmlNodeKind::Element { raw_text_range, .. } => *raw_text_range,
            HtmlNodeKind::Document | HtmlNodeKind::Text => None,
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
}

fn is_html_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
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

fn is_svg_html_integration_point(tag: &str) -> bool {
    matches!(tag, "foreignobject" | "desc" | "title")
}

fn is_mathml_html_integration_point(tag: &str) -> bool {
    matches!(tag, "annotation-xml" | "mi" | "mo" | "mn" | "ms" | "mtext")
}

fn starts_with_ignore_ascii_case(bytes: &[u8], at: usize, needle: &[u8]) -> bool {
    bytes
        .get(at..at + needle.len())
        .is_some_and(|slice| slice.eq_ignore_ascii_case(needle))
}

fn matches_close_tag(bytes: &[u8], at: usize, tag: &[u8]) -> Option<usize> {
    if bytes.get(at) != Some(&b'<') || bytes.get(at + 1) != Some(&b'/') {
        return None;
    }
    let name_start = at + 2;
    let name_end = name_start + tag.len();
    if !starts_with_ignore_ascii_case(bytes, name_start, tag) {
        return None;
    }
    let next = *bytes.get(name_end)?;
    if is_html_whitespace(next) || next == b'/' || next == b'>' {
        Some(name_end)
    } else {
        None
    }
}

fn matches_open_tag_prefix(bytes: &[u8], at: usize, tag: &[u8]) -> bool {
    if bytes.get(at) != Some(&b'<') {
        return false;
    }
    let name_start = at + 1;
    let name_end = name_start + tag.len();
    if !starts_with_ignore_ascii_case(bytes, name_start, tag) {
        return false;
    }
    bytes
        .get(name_end)
        .is_some_and(|next| is_html_whitespace(*next) || *next == b'/' || *next == b'>')
}

struct Parser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    nodes: Vec<HtmlNode>,
    stack: Vec<StackEntry>,
    parse_errors: bool,
    first_error_byte: Option<usize>,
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

fn skip_ascii_whitespace(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && is_html_whitespace(bytes[pos]) {
        pos += 1;
    }
    pos
}

fn consume_ascii_case_insensitive(bytes: &[u8], pos: usize, text: &[u8]) -> Option<usize> {
    bytes
        .get(pos..pos + text.len())
        .filter(|part| part.eq_ignore_ascii_case(text))
        .map(|_| pos + text.len())
}

fn consume_quoted(bytes: &[u8], mut pos: usize) -> Option<(String, usize)> {
    pos = skip_ascii_whitespace(bytes, pos);
    let quote = *bytes.get(pos)?;
    if !matches!(quote, b'"' | b'\'') {
        return None;
    }
    pos += 1;
    let start = pos;
    while pos < bytes.len() && bytes[pos] != quote {
        pos += 1;
    }
    if pos >= bytes.len() {
        return None;
    }
    let value = String::from_utf8_lossy(&bytes[start..pos]).into_owned();
    Some((value, pos + 1))
}

/// Lex the parts of a DOCTYPE token needed by the initial insertion mode. Malformed or
/// truncated tokens force quirks; the exact parse-error recovery details that do not affect
/// the mode stay with the tree builder's ordinary recovery evidence.
fn lex_doctype(bytes: &[u8], start: usize) -> DoctypeToken {
    let mut token = DoctypeToken::default();
    let mut pos = start + "<!doctype".len();
    if pos >= bytes.len() {
        token.force_quirks = true;
        return token;
    }
    pos = skip_ascii_whitespace(bytes, pos);
    if bytes.get(pos) == Some(&b'>') {
        token.force_quirks = true;
        return token;
    }
    let name_start = pos;
    while pos < bytes.len() && !is_html_whitespace(bytes[pos]) && bytes[pos] != b'>' {
        pos += 1;
    }
    if pos == name_start {
        token.force_quirks = true;
        return token;
    }
    token.name = Some(String::from_utf8_lossy(&bytes[name_start..pos]).to_ascii_lowercase());
    pos = skip_ascii_whitespace(bytes, pos);
    if pos >= bytes.len() {
        token.force_quirks = true;
        return token;
    }
    if bytes[pos] == b'>' {
        return token;
    }
    if let Some(next) = consume_ascii_case_insensitive(bytes, pos, b"public") {
        pos = skip_ascii_whitespace(bytes, next);
        let Some((public, after_public)) = consume_quoted(bytes, pos) else {
            token.force_quirks = true;
            return token;
        };
        token.public_id = Some(public);
        pos = skip_ascii_whitespace(bytes, after_public);
        if pos < bytes.len() && bytes[pos] != b'>' {
            if let Some((system, after_system)) = consume_quoted(bytes, pos) {
                token.system_id = Some(system);
                pos = after_system;
            } else {
                token.force_quirks = true;
                return token;
            }
        }
    } else if let Some(next) = consume_ascii_case_insensitive(bytes, pos, b"system") {
        pos = skip_ascii_whitespace(bytes, next);
        let Some((system, after_system)) = consume_quoted(bytes, pos) else {
            token.force_quirks = true;
            return token;
        };
        token.system_id = Some(system);
        pos = after_system;
    } else {
        token.force_quirks = true;
        return token;
    }
    pos = skip_ascii_whitespace(bytes, pos);
    if pos >= bytes.len() {
        token.force_quirks = true;
    }
    token
}

fn skip_comment_prefix(bytes: &[u8], mut pos: usize) -> Option<usize> {
    if bytes.get(pos..pos + 4) != Some(b"<!--") {
        return None;
    }
    pos += 4;
    while pos + 2 < bytes.len() {
        if bytes.get(pos..pos + 3) == Some(b"-->") {
            return Some(pos + 3);
        }
        pos += 1;
    }
    None
}

/// The document mode chosen before the first element. Whitespace and comments may precede
/// the DOCTYPE; any other initial token selects quirks when no conforming DOCTYPE came first.
fn document_mode_for_source(src: &str) -> HtmlDocumentMode {
    let bytes = src.as_bytes();
    let mut pos = 0usize;
    loop {
        pos = skip_ascii_whitespace(bytes, pos);
        if pos >= bytes.len() {
            return HtmlDocumentMode::Quirks;
        }
        if let Some(next) = skip_comment_prefix(bytes, pos) {
            pos = next;
            continue;
        }
        if starts_with_ignore_ascii_case(bytes, pos, b"<!doctype") {
            return doctype_mode(&lex_doctype(bytes, pos));
        }
        return HtmlDocumentMode::Quirks;
    }
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            nodes: vec![HtmlNode {
                kind: HtmlNodeKind::Document,
                start: 0,
                end: src.len(),
                children: Vec::new(),
            }],
            stack: Vec::new(),
            parse_errors: false,
            first_error_byte: None,
        }
    }

    fn note_error(&mut self, at: usize) {
        self.parse_errors = true;
        if self.first_error_byte.is_none() {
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
        match top.namespace {
            Namespace::Html => Namespace::Html,
            Namespace::Svg => {
                if is_svg_html_integration_point(&top.tag) {
                    Namespace::Html
                } else {
                    Namespace::Svg
                }
            }
            Namespace::MathMl => {
                if is_mathml_html_integration_point(&top.tag) {
                    Namespace::Html
                } else {
                    Namespace::MathMl
                }
            }
        }
    }

    fn push_text(&mut self, start: usize, end: usize) {
        if start >= end {
            return;
        }
        let parent = self.current_parent();
        let index = self.nodes.len();
        self.nodes.push(HtmlNode {
            kind: HtmlNodeKind::Text,
            start,
            end,
            children: Vec::new(),
        });
        self.nodes[parent].children.push(index);
    }

    fn close_top(&mut self, end: usize) {
        if let Some(entry) = self.stack.pop() {
            self.nodes[entry.index].end = end;
        }
    }

    fn apply_implicit_closures(&mut self, incoming: &str, tag_start: usize) {
        if self.current_namespace() != Namespace::Html {
            return;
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
        if is_p_closing_tag(incoming) {
            if let Some(entry) = self.stack.last()
                && entry.tag == "p"
            {
                self.close_top(tag_start);
            }
        }
        match incoming {
            "li" => self.close_same_scope(&["li"], &["ul", "ol", "menu", "template"], tag_start),
            "dt" | "dd" => self.close_same_scope(&["dt", "dd"], &["dl", "template"], tag_start),
            "option" => self.close_same_scope(&["option"], &["select", "template"], tag_start),
            "optgroup" => {
                self.close_same_scope(&["option", "optgroup"], &["select", "template"], tag_start);
            }
            "rp" | "rt" => self.close_same_scope(&["rp", "rt"], &["ruby", "template"], tag_start),
            "thead" | "tbody" | "tfoot" => self.close_same_scope(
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

    fn skip_whitespace(&mut self) {
        while self.pos < self.bytes.len() && is_html_whitespace(self.bytes[self.pos]) {
            self.pos += 1;
        }
    }

    fn parse_comment(&mut self, start: usize) {
        // Starts right after `<!--`.
        self.pos = start + 4;
        if self.bytes.get(self.pos) == Some(&b'>') {
            self.pos += 1;
            return;
        }
        if self.bytes.get(self.pos..self.pos + 2) == Some(b"->") {
            self.pos += 2;
            return;
        }
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'-' {
                if self.bytes.get(self.pos..self.pos + 3) == Some(b"-->") {
                    self.pos += 3;
                    return;
                }
                if self.bytes.get(self.pos..self.pos + 4) == Some(b"--!>") {
                    self.pos += 4;
                    return;
                }
            }
            self.pos += 1;
        }
        self.note_error(start);
    }

    fn parse_doctype(&mut self, start: usize) {
        self.pos = start + 9;
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'>' {
                self.pos += 1;
                return;
            }
            self.pos += 1;
        }
        self.note_error(start);
    }

    fn parse_cdata(&mut self, start: usize) {
        self.pos = start + 9;
        while self.pos < self.bytes.len() {
            if self.bytes.get(self.pos..self.pos + 3) == Some(b"]]>") {
                self.push_text(start + 9, self.pos);
                self.pos += 3;
                return;
            }
            self.pos += 1;
        }
        self.note_error(start);
        self.push_text(start + 9, self.pos);
    }

    fn parse_bogus_comment(&mut self, start: usize) {
        self.note_error(start);
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'>' {
                self.pos += 1;
                return;
            }
            self.pos += 1;
        }
    }

    fn consume_close_tag_tail(&mut self, after_name: usize) -> usize {
        self.pos = after_name;
        let mut bad_tail = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'>' {
                self.pos += 1;
                if bad_tail {
                    self.note_error(after_name);
                }
                return self.pos;
            }
            if !is_html_whitespace(b) && b != b'/' {
                bad_tail = true;
            }
            self.pos += 1;
        }
        self.note_error(after_name);
        self.pos
    }

    fn parse_raw_or_rcdata(&mut self, elem_index: usize, tag: &str, rcdata: bool) {
        let body_start = self.pos;
        let tag_bytes = tag.as_bytes();
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'<'
                && let Some(after_name) = matches_close_tag(self.bytes, self.pos, tag_bytes)
            {
                let body_end = self.pos;
                let close_end = self.consume_close_tag_tail(after_name);
                if rcdata {
                    self.push_text(body_start, body_end);
                } else if body_end > body_start
                    && let HtmlNodeKind::Element { raw_text_range, .. } =
                        &mut self.nodes[elem_index].kind
                {
                    *raw_text_range = Some((body_start, body_end));
                }
                self.close_top(close_end);
                return;
            }
            self.pos += 1;
        }
        self.note_error(body_start);
        if rcdata {
            self.push_text(body_start, self.pos);
        } else if self.pos > body_start
            && let HtmlNodeKind::Element { raw_text_range, .. } = &mut self.nodes[elem_index].kind
        {
            *raw_text_range = Some((body_start, self.pos));
        }
        self.close_top(self.pos);
    }

    fn parse_script_data(&mut self, elem_index: usize) {
        #[derive(Clone, Copy, Eq, PartialEq)]
        enum ScriptState {
            Normal,
            Escaped,
            DoubleEscaped,
        }
        let body_start = self.pos;
        let mut state = ScriptState::Normal;
        while self.pos < self.bytes.len() {
            match state {
                ScriptState::Normal => {
                    if self.bytes[self.pos] == b'<' {
                        if let Some(after_name) = matches_close_tag(self.bytes, self.pos, b"script")
                        {
                            let body_end = self.pos;
                            let close_end = self.consume_close_tag_tail(after_name);
                            if body_end > body_start
                                && let HtmlNodeKind::Element { raw_text_range, .. } =
                                    &mut self.nodes[elem_index].kind
                            {
                                *raw_text_range = Some((body_start, body_end));
                            }
                            self.close_top(close_end);
                            return;
                        }
                        if self.bytes.get(self.pos..self.pos + 4) == Some(b"<!--") {
                            state = ScriptState::Escaped;
                            self.pos += 4;
                            continue;
                        }
                    }
                    self.pos += 1;
                }
                ScriptState::Escaped => {
                    if self.bytes[self.pos] == b'-'
                        && self.bytes.get(self.pos..self.pos + 3) == Some(b"-->")
                    {
                        state = ScriptState::Normal;
                        self.pos += 3;
                        continue;
                    }
                    if self.bytes[self.pos] == b'<' {
                        if let Some(after_name) = matches_close_tag(self.bytes, self.pos, b"script")
                        {
                            let body_end = self.pos;
                            let close_end = self.consume_close_tag_tail(after_name);
                            if body_end > body_start
                                && let HtmlNodeKind::Element { raw_text_range, .. } =
                                    &mut self.nodes[elem_index].kind
                            {
                                *raw_text_range = Some((body_start, body_end));
                            }
                            self.close_top(close_end);
                            return;
                        }
                        if matches_open_tag_prefix(self.bytes, self.pos, b"script") {
                            state = ScriptState::DoubleEscaped;
                            self.pos += 7;
                            continue;
                        }
                    }
                    self.pos += 1;
                }
                ScriptState::DoubleEscaped => {
                    if self.bytes[self.pos] == b'-'
                        && self.bytes.get(self.pos..self.pos + 3) == Some(b"-->")
                    {
                        state = ScriptState::Normal;
                        self.pos += 3;
                        continue;
                    }
                    if self.bytes[self.pos] == b'<'
                        && matches_close_tag(self.bytes, self.pos, b"script").is_some()
                    {
                        state = ScriptState::Escaped;
                        self.pos += 8;
                        continue;
                    }
                    self.pos += 1;
                }
            }
        }
        self.note_error(body_start);
        if self.pos > body_start
            && let HtmlNodeKind::Element { raw_text_range, .. } = &mut self.nodes[elem_index].kind
        {
            *raw_text_range = Some((body_start, self.pos));
        }
        self.close_top(self.pos);
    }

    fn parse_start_tag(&mut self, tag_start: usize) {
        self.pos = tag_start + 1;
        let name_start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if is_html_whitespace(b) || b == b'/' || b == b'>' || b == b'<' {
                break;
            }
            self.pos += 1;
        }
        let tag = self.src[name_start..self.pos].to_ascii_lowercase();
        let mut attrs: Vec<HtmlAttribute> = Vec::new();
        let mut self_closing = false;

        loop {
            self.skip_whitespace();
            if self.pos >= self.bytes.len() {
                self.note_error(tag_start);
                break;
            }
            let b = self.bytes[self.pos];
            if b == b'>' {
                self.pos += 1;
                break;
            }
            if b == b'/' {
                if self.bytes.get(self.pos + 1) == Some(&b'>') {
                    self_closing = true;
                    self.pos += 2;
                    break;
                }
                self.note_error(self.pos);
                self.pos += 1;
                continue;
            }
            let attr_start = self.pos;
            while self.pos < self.bytes.len() {
                let c = self.bytes[self.pos];
                if is_html_whitespace(c) || c == b'=' || c == b'/' || c == b'>' {
                    break;
                }
                if matches!(c, b'<' | b'"' | b'\'') {
                    self.note_error(self.pos);
                }
                self.pos += 1;
            }
            let attr_name = self.src[attr_start..self.pos].to_ascii_lowercase();
            self.skip_whitespace();
            let value = if self.bytes.get(self.pos) == Some(&b'=') {
                self.pos += 1;
                self.skip_whitespace();
                if self.pos >= self.bytes.len() {
                    self.note_error(tag_start);
                    Some(String::new())
                } else if self.bytes[self.pos] == b'>' {
                    self.note_error(self.pos);
                    self.pos += 1;
                    if !attr_name.is_empty() && !attrs.iter().any(|a| a.name == attr_name) {
                        attrs.push(HtmlAttribute {
                            name: attr_name,
                            value: Some(String::new()),
                        });
                    }
                    break;
                } else if matches!(self.bytes[self.pos], b'"' | b'\'') {
                    let quote = self.bytes[self.pos];
                    self.pos += 1;
                    let val_start = self.pos;
                    while self.pos < self.bytes.len() && self.bytes[self.pos] != quote {
                        self.pos += 1;
                    }
                    let val = self.src[val_start..self.pos].to_owned();
                    if self.pos >= self.bytes.len() {
                        self.note_error(tag_start);
                    } else {
                        self.pos += 1;
                    }
                    Some(val)
                } else {
                    let val_start = self.pos;
                    while self.pos < self.bytes.len() {
                        let c = self.bytes[self.pos];
                        if is_html_whitespace(c) || c == b'>' {
                            break;
                        }
                        if matches!(c, b'<' | b'"' | b'\'' | b'`') {
                            self.note_error(self.pos);
                        }
                        self.pos += 1;
                    }
                    Some(self.src[val_start..self.pos].to_owned())
                }
            } else {
                None
            };
            if !attr_name.is_empty() && !attrs.iter().any(|a| a.name == attr_name) {
                attrs.push(HtmlAttribute {
                    name: attr_name,
                    value,
                });
            }
        }

        let start_tag_end = self.pos;
        self.apply_implicit_closures(&tag, tag_start);

        let parent_ns = self.current_namespace();
        let elem_ns = match parent_ns {
            Namespace::Html => match tag.as_str() {
                "svg" => Namespace::Svg,
                "math" => Namespace::MathMl,
                _ => Namespace::Html,
            },
            Namespace::Svg => Namespace::Svg,
            Namespace::MathMl => Namespace::MathMl,
        };

        let parent = self.current_parent();
        let index = self.nodes.len();
        self.nodes.push(HtmlNode {
            kind: HtmlNodeKind::Element {
                tag: tag.clone(),
                attrs,
                start_tag_start: tag_start,
                start_tag_end,
                raw_text_range: None,
                self_closing,
            },
            start: tag_start,
            end: start_tag_end,
            children: Vec::new(),
        });
        self.nodes[parent].children.push(index);

        let closes_immediately = match elem_ns {
            Namespace::Html => is_void_element(&tag),
            Namespace::Svg | Namespace::MathMl => self_closing,
        };
        if closes_immediately {
            return;
        }

        self.stack.push(StackEntry {
            index,
            tag: tag.clone(),
            namespace: elem_ns,
        });

        if elem_ns == Namespace::Html {
            if tag == "script" {
                self.parse_script_data(index);
            } else if is_rawtext_element(&tag) {
                self.parse_raw_or_rcdata(index, &tag, false);
            } else if is_rcdata_element(&tag) {
                self.parse_raw_or_rcdata(index, &tag, true);
            }
        }
    }

    fn parse_end_tag(&mut self, tag_start: usize) {
        self.pos = tag_start + 2;
        if self.pos >= self.bytes.len() {
            self.note_error(tag_start);
            return;
        }
        if self.bytes[self.pos] == b'>' {
            self.note_error(tag_start);
            self.pos += 1;
            return;
        }
        if !self.bytes[self.pos].is_ascii_alphabetic() {
            self.parse_bogus_comment(tag_start);
            return;
        }
        let name_start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if is_html_whitespace(b) || b == b'/' || b == b'>' || b == b'<' {
                break;
            }
            self.pos += 1;
        }
        let tag = self.src[name_start..self.pos].to_ascii_lowercase();
        let end_tag_end = self.consume_close_tag_tail(self.pos);

        // Find the matching open element, stopping at `<template>` unless closing `<template>`.
        let mut match_pos = None;
        for idx in (0..self.stack.len()).rev() {
            if self.stack[idx].tag == tag {
                match_pos = Some(idx);
                break;
            }
            if self.stack[idx].tag == "template" {
                break;
            }
        }
        let Some(match_pos) = match_pos else {
            self.note_error(tag_start);
            return;
        };
        for idx in (match_pos + 1..self.stack.len()).rev() {
            if !is_optional_end_tag(&self.stack[idx].tag) {
                self.note_error(tag_start);
            }
            self.close_top(tag_start);
        }
        self.close_top(end_tag_end);
    }

    fn run(mut self) -> HtmlDocument {
        let mut text_start = 0usize;
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] != b'<' {
                self.pos += 1;
                continue;
            }
            let lt = self.pos;
            let Some(&next) = self.bytes.get(lt + 1) else {
                // Bare `<` at EOF.
                self.note_error(lt);
                self.pos += 1;
                continue;
            };
            if next == b'!' {
                self.push_text(text_start, lt);
                if self.bytes.get(lt..lt + 4) == Some(b"<!--") {
                    self.parse_comment(lt);
                } else if starts_with_ignore_ascii_case(self.bytes, lt, b"<!doctype") {
                    self.parse_doctype(lt);
                } else if self.current_namespace() != Namespace::Html
                    && self.bytes.get(lt..lt + 9) == Some(b"<![CDATA[")
                {
                    self.parse_cdata(lt);
                } else {
                    self.parse_bogus_comment(lt);
                }
                text_start = self.pos;
            } else if next == b'/' {
                self.push_text(text_start, lt);
                self.parse_end_tag(lt);
                text_start = self.pos;
            } else if next.is_ascii_alphabetic() {
                self.push_text(text_start, lt);
                self.parse_start_tag(lt);
                text_start = self.pos;
            } else if next == b'?' {
                self.push_text(text_start, lt);
                self.parse_bogus_comment(lt);
                text_start = self.pos;
            } else {
                // Bare `<` not starting markup (e.g. `a < b`).
                self.note_error(lt);
                self.pos += 1;
            }
        }
        self.push_text(text_start, self.pos);
        let eof = self.bytes.len();
        while let Some(entry) = self.stack.pop() {
            if !is_optional_end_tag(&entry.tag) {
                self.note_error(self.nodes[entry.index].start);
            }
            self.nodes[entry.index].end = eof;
        }
        HtmlDocument {
            nodes: self.nodes,
            parse_errors: self.parse_errors,
            first_error_byte: self.first_error_byte,
            document_mode: HtmlDocumentMode::NoQuirks,
        }
    }
}

/// Parse an HTML document according to the HTML Standard tokenization and tree rules.
pub fn parse(src: &str) -> HtmlDocument {
    let mut document = Parser::new(src).run();
    document.document_mode = document_mode_for_source(src);
    document
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let html = "<!doctype html><title>Hi</title><body><a href=/docs/intro>Intro</a><p>One<p>Two<ul><li>A<li>B</ul></body>";
        let doc = parse(html);
        assert!(!doc.parse_errors, "unexpected parse error: {doc:?}");
        assert!(
            doc.nodes
                .iter()
                .any(|n| n.tag() == Some("a") && n.attr("href") == Some(Some("/docs/intro")))
        );
    }
}
