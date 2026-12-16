//! Clean-room HTML Standard (§13.2.5) tokenizer.
//!
//! The tokenizer operates on the HTML input stream (CR/CRLF normalized to LF) while keeping
//! original UTF-8 byte offsets on emitted tokens. It is pure data-in/data-out code: no I/O, no
//! clock, and no randomness.

use crate::html_entities::NAMED_ENTITIES;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HtmlTokenizerState {
    Data,
    Rcdata,
    Rawtext,
    ScriptData,
    Plaintext,
    TagOpen,
    EndTagOpen,
    TagName,
    RcdataLessThan,
    RcdataEndTagOpen,
    RcdataEndTagName,
    RawtextLessThan,
    RawtextEndTagOpen,
    RawtextEndTagName,
    ScriptDataLessThan,
    ScriptDataEndTagOpen,
    ScriptDataEndTagName,
    ScriptDataEscapeStart,
    ScriptDataEscapeStartDash,
    ScriptDataEscaped,
    ScriptDataEscapedDash,
    ScriptDataEscapedDashDash,
    ScriptDataEscapedLessThan,
    ScriptDataEscapedEndTagOpen,
    ScriptDataEscapedEndTagName,
    ScriptDataDoubleEscapeStart,
    ScriptDataDoubleEscaped,
    ScriptDataDoubleEscapedDash,
    ScriptDataDoubleEscapedDashDash,
    ScriptDataDoubleEscapedLessThan,
    ScriptDataDoubleEscapeEnd,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDoubleQuoted,
    AttributeValueSingleQuoted,
    AttributeValueUnquoted,
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
    BogusComment,
    MarkupDeclarationOpen,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentLessThan,
    CommentLessThanBang,
    CommentLessThanBangDash,
    CommentLessThanBangDashDash,
    CommentEndDash,
    CommentEnd,
    CommentEndBang,
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    AfterDoctypeName,
    AfterDoctypePublicKeyword,
    BeforeDoctypePublicIdentifier,
    DoctypePublicIdentifierDoubleQuoted,
    DoctypePublicIdentifierSingleQuoted,
    AfterDoctypePublicIdentifier,
    BetweenDoctypePublicAndSystemIdentifiers,
    AfterDoctypeSystemKeyword,
    BeforeDoctypeSystemIdentifier,
    DoctypeSystemIdentifierDoubleQuoted,
    DoctypeSystemIdentifierSingleQuoted,
    AfterDoctypeSystemIdentifier,
    BogusDoctype,
    CdataSection,
    CdataSectionBracket,
    CdataSectionEnd,
    ProcessingInstructionOpen,
    ProcessingInstructionTarget,
    AfterProcessingInstructionTarget,
    ProcessingInstructionData,
    ProcessingInstructionQuestionable,
    CharacterReference,
    NamedCharacterReference,
    AmbiguousAmpersand,
    NumericCharacterReference,
    HexadecimalCharacterReferenceStart,
    HexadecimalCharacterReference,
    DecimalCharacterReference,
    NumericCharacterReferenceEnd,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlTokenizerAttribute {
    pub name: String,
    pub value: String,
    pub has_value: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HtmlTokenizerTokenKind {
    Character(String),
    StartTag {
        name: String,
        attrs: Vec<HtmlTokenizerAttribute>,
        self_closing: bool,
    },
    EndTag {
        name: String,
    },
    Comment(String),
    Doctype {
        name: Option<String>,
        public_id: Option<String>,
        system_id: Option<String>,
        force_quirks: bool,
    },
    ProcessingInstruction {
        target: String,
        data: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlTokenizerToken {
    pub kind: HtmlTokenizerTokenKind,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlTokenizerError {
    pub code: &'static str,
    pub byte: usize,
}

#[derive(Clone, Copy, Debug)]
struct InputChar {
    ch: char,
    start: usize,
    end: usize,
}

fn preprocess_input(src: &str) -> Vec<InputChar> {
    let mut out = Vec::with_capacity(src.len());
    let mut iter = src.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        if ch == '\r' {
            let mut end = start + 1;
            if let Some((next_start, '\n')) = iter.peek().copied() {
                end = next_start + 1;
                iter.next();
            }
            out.push(InputChar {
                ch: '\n',
                start,
                end,
            });
        } else {
            out.push(InputChar {
                ch,
                start,
                end: start + ch.len_utf8(),
            });
        }
    }
    out
}

#[derive(Clone, Debug)]
struct TagBuild {
    name: String,
    attrs: Vec<HtmlTokenizerAttribute>,
    self_closing: bool,
    is_end: bool,
    start: usize,
}

#[derive(Clone, Debug, Default)]
struct DoctypeBuild {
    name: Option<String>,
    public_id: Option<String>,
    system_id: Option<String>,
    force_quirks: bool,
}

#[derive(Clone, Debug)]
struct ProcessingInstructionBuild {
    target: String,
    data: String,
}

// HTML Standard §13.5 named character references: the identifiers accepted without a
// semicolon are exactly these legacy names (the entries in the standard's table without a
// trailing semicolon). Semicolon-terminated values are in the sibling spec-data table.
const LEGACY_SEMICOLONLESS_ENTITIES: &[&str] = &[
    "AElig", "AMP", "Aacute", "Acirc", "Agrave", "Aring", "Atilde", "Auml", "COPY", "Ccedil",
    "ETH", "Eacute", "Ecirc", "Egrave", "Euml", "GT", "Iacute", "Icirc", "Igrave", "Iuml", "LT",
    "Ntilde", "Oacute", "Ocirc", "Ograve", "Oslash", "Otilde", "Ouml", "QUOT", "REG", "THORN",
    "Uacute", "Ucirc", "Ugrave", "Uuml", "Yacute", "aacute", "acirc", "acute", "aelig", "agrave",
    "amp", "aring", "atilde", "auml", "brvbar", "ccedil", "cedil", "cent", "copy", "curren", "deg",
    "divide", "eacute", "ecirc", "egrave", "eth", "euml", "frac12", "frac14", "frac34", "gt",
    "iacute", "icirc", "iexcl", "igrave", "iquest", "iuml", "laquo", "lt", "macr", "micro",
    "middot", "nbsp", "not", "ntilde", "oacute", "ocirc", "ograve", "ordf", "ordm", "oslash",
    "otilde", "ouml", "para", "plusmn", "pound", "quot", "raquo", "reg", "sect", "shy", "sup1",
    "sup2", "sup3", "szlig", "thorn", "times", "uacute", "ucirc", "ugrave", "uml", "uuml",
    "yacute", "yen", "yuml",
];

fn named_entity(name: &str) -> Option<&'static str> {
    NAMED_ENTITIES
        .binary_search_by(|(entity_name, _)| entity_name.cmp(&name.as_bytes()))
        .ok()
        .map(|index| NAMED_ENTITIES[index].1)
}

fn is_html_whitespace(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\u{000c}' | ' ')
}

fn is_noncharacter(code: u32) -> bool {
    (0xfdd0..=0xfdef).contains(&code) || matches!(code & 0xffff, 0xfffe | 0xffff)
}

fn c1_control_replacement(code: u32) -> Option<u32> {
    Some(match code {
        0x80 => 0x20ac,
        0x82 => 0x201a,
        0x83 => 0x0192,
        0x84 => 0x201e,
        0x85 => 0x2026,
        0x86 => 0x2020,
        0x87 => 0x2021,
        0x88 => 0x02c6,
        0x89 => 0x2030,
        0x8a => 0x0160,
        0x8b => 0x2039,
        0x8c => 0x0152,
        0x8e => 0x017d,
        0x91 => 0x2018,
        0x92 => 0x2019,
        0x93 => 0x201c,
        0x94 => 0x201d,
        0x95 => 0x2022,
        0x96 => 0x2013,
        0x97 => 0x2014,
        0x98 => 0x02dc,
        0x99 => 0x2122,
        0x9a => 0x0161,
        0x9b => 0x203a,
        0x9c => 0x0153,
        0x9e => 0x017e,
        0x9f => 0x0178,
        _ => return None,
    })
}

pub struct HtmlTokenizer {
    input: Vec<InputChar>,
    input_len: usize,
    pos: usize,
    state: HtmlTokenizerState,
    return_state: HtmlTokenizerState,
    queue: VecDeque<HtmlTokenizerToken>,
    errors: Vec<HtmlTokenizerError>,
    redundant_data_attributes: usize,
    duplicate_classes: usize,
    finished: bool,
    last_start_tag: Option<String>,
    foreign_content: bool,
    current_tag: Option<TagBuild>,
    current_comment: Option<String>,
    current_doctype: Option<DoctypeBuild>,
    current_pi: Option<ProcessingInstructionBuild>,
    temporary_buffer: String,
    temporary_start: usize,
    temporary_end: usize,
    character_reference_code: u32,
    markup_start: usize,
}

impl HtmlTokenizer {
    pub fn new(src: &str) -> Self {
        Self::with_state(src, HtmlTokenizerState::Data, None)
    }

    pub fn with_state(src: &str, state: HtmlTokenizerState, last_start_tag: Option<&str>) -> Self {
        let input = preprocess_input(src);
        let mut errors = Vec::new();
        for input_char in &input {
            let code = input_char.ch as u32;
            let ascii_whitespace = matches!(input_char.ch, '\t' | '\n' | '\u{000c}' | '\r' | ' ');
            if is_noncharacter(code) {
                errors.push(HtmlTokenizerError {
                    code: "noncharacter-in-input-stream",
                    byte: input_char.start,
                });
            } else if ((..=0x1f).contains(&code) || (0x7f..=0x9f).contains(&code))
                && !ascii_whitespace
                && input_char.ch != '\0'
            {
                errors.push(HtmlTokenizerError {
                    code: "control-character-in-input-stream",
                    byte: input_char.start,
                });
            }
        }
        Self {
            input,
            input_len: src.len(),
            pos: 0,
            state,
            return_state: state,
            queue: VecDeque::new(),
            errors,
            redundant_data_attributes: 0,
            duplicate_classes: 0,
            finished: false,
            last_start_tag: last_start_tag.map(str::to_owned),
            foreign_content: false,
            current_tag: None,
            current_comment: None,
            current_doctype: None,
            current_pi: None,
            temporary_buffer: String::new(),
            temporary_start: 0,
            temporary_end: 0,
            character_reference_code: 0,
            markup_start: 0,
        }
    }

    pub fn set_state(&mut self, state: HtmlTokenizerState) {
        self.state = state;
    }

    pub fn set_foreign_content(&mut self, foreign_content: bool) {
        self.foreign_content = foreign_content;
    }

    pub fn errors(&self) -> &[HtmlTokenizerError] {
        &self.errors
    }

    // Each count corresponds to one retained duplicate-attribute error.
    pub(crate) fn only_redundant_data_attributes(&self) -> bool {
        self.redundant_data_attributes != 0 && self.redundant_data_attributes == self.errors.len()
    }

    pub(crate) fn only_duplicate_classes(&self) -> bool {
        self.duplicate_classes != 0 && self.duplicate_classes == self.errors.len()
    }

    pub fn next_token(&mut self) -> Option<HtmlTokenizerToken> {
        loop {
            if let Some(token) = self.queue.pop_front() {
                return Some(token);
            }
            if self.finished {
                return None;
            }
            self.step();
        }
    }

    fn error(&mut self, code: &'static str, byte: usize) {
        self.errors.push(HtmlTokenizerError { code, byte });
    }

    fn consume(&mut self) -> InputChar {
        let input = self.input[self.pos];
        self.pos += 1;
        input
    }

    fn reconsume(&mut self) {
        self.pos = self.pos.saturating_sub(1);
    }

    fn eof_byte(&self) -> usize {
        self.input_len
    }

    fn emit_text(&mut self, text: String, start: usize, end: usize) {
        if text.is_empty() {
            return;
        }
        self.queue.push_back(HtmlTokenizerToken {
            kind: HtmlTokenizerTokenKind::Character(text),
            start,
            end,
        });
    }

    fn emit_char(&mut self, ch: char, input: InputChar) {
        self.emit_text(ch.to_string(), input.start, input.end);
    }

    fn emit_replacement(&mut self, input: InputChar) {
        self.emit_text('\u{fffd}'.to_string(), input.start, input.end);
    }

    fn emit_literal(&mut self, text: &str, start: usize, end: usize) {
        self.emit_text(text.to_owned(), start, end);
    }

    fn start_tag_token(&mut self, is_end: bool, start: usize) {
        self.current_tag = Some(TagBuild {
            name: String::new(),
            attrs: Vec::new(),
            self_closing: false,
            is_end,
            start,
        });
    }

    fn append_tag_name(&mut self, ch: char) {
        if let Some(tag) = &mut self.current_tag {
            if ch.is_ascii_uppercase() {
                tag.name.push(ch.to_ascii_lowercase());
            } else if ch == '\0' {
                tag.name.push('\u{fffd}');
            } else {
                tag.name.push(ch);
            }
        }
    }

    fn start_attribute(&mut self, initial_name: String) {
        if let Some(tag) = &mut self.current_tag {
            tag.attrs.push(HtmlTokenizerAttribute {
                name: initial_name,
                value: String::new(),
                has_value: false,
            });
        }
    }

    fn append_attribute_name(&mut self, ch: char) {
        if let Some(tag) = &mut self.current_tag
            && let Some(attr) = tag.attrs.last_mut()
        {
            if ch.is_ascii_uppercase() {
                attr.name.push(ch.to_ascii_lowercase());
            } else if ch == '\0' {
                attr.name.push('\u{fffd}');
            } else {
                attr.name.push(ch);
            }
        }
    }

    fn mark_attribute_value_present(&mut self) {
        if let Some(tag) = &mut self.current_tag
            && let Some(attr) = tag.attrs.last_mut()
        {
            attr.has_value = true;
        }
    }

    fn append_attribute_value(&mut self, text: &str) {
        if let Some(tag) = &mut self.current_tag
            && let Some(attr) = tag.attrs.last_mut()
        {
            attr.value.push_str(text);
        }
    }

    fn emit_tag(&mut self, end: usize) {
        let Some(tag) = self.current_tag.take() else {
            return;
        };
        let mut attrs: Vec<HtmlTokenizerAttribute> = Vec::new();
        for attr in tag.attrs {
            if let Some(first) = attrs.iter().find(|existing| existing.name == attr.name) {
                // Compare against the delivered first attribute, including value
                // presence. A foreign root still has an HTML parent at this point.
                if !tag.is_end
                    && !self.foreign_content
                    && !matches!(tag.name.as_str(), "svg" | "math")
                    && first == &attr
                    && attr.name.strip_prefix("data-").is_some_and(|suffix| {
                        !suffix.is_empty()
                            && suffix.bytes().all(|b| {
                                b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')
                            })
                    })
                {
                    self.redundant_data_attributes += 1;
                }
                // The tokenizer has already retained the first class. Do not
                // deduplicate attribute lists in a second, downstream parser.
                // An SVG root starts in HTML, its descendants do not.
                if !tag.is_end
                    && !self.foreign_content
                    && attr.name == "class"
                    && !matches!(
                        tag.name.as_str(),
                        "html"
                            | "head"
                            | "body"
                            | "math"
                            | "script"
                            | "style"
                            | "template"
                            | "noscript"
                            | "base"
                            | "link"
                            | "meta"
                    )
                {
                    self.duplicate_classes += 1;
                }
                self.error("duplicate-attribute", end);
            } else {
                attrs.push(attr);
            }
        }
        if tag.is_end && !attrs.is_empty() {
            self.error("end-tag-with-attributes", end);
        }
        if tag.is_end && tag.self_closing {
            self.error("end-tag-with-trailing-solidus", end);
        }
        let kind = if tag.is_end {
            HtmlTokenizerTokenKind::EndTag { name: tag.name }
        } else {
            self.last_start_tag = Some(tag.name.clone());
            HtmlTokenizerTokenKind::StartTag {
                name: tag.name,
                attrs,
                self_closing: tag.self_closing,
            }
        };
        self.queue.push_back(HtmlTokenizerToken {
            kind,
            start: tag.start,
            end,
        });
    }

    fn emit_comment(&mut self, end: usize) {
        let data = self.current_comment.take().unwrap_or_default();
        self.queue.push_back(HtmlTokenizerToken {
            kind: HtmlTokenizerTokenKind::Comment(data),
            start: self.markup_start,
            end,
        });
    }

    fn ensure_doctype(&mut self) -> &mut DoctypeBuild {
        self.current_doctype
            .get_or_insert_with(DoctypeBuild::default)
    }

    fn emit_doctype(&mut self, end: usize) {
        let doctype = self.current_doctype.take().unwrap_or_default();
        self.queue.push_back(HtmlTokenizerToken {
            kind: HtmlTokenizerTokenKind::Doctype {
                name: doctype.name,
                public_id: doctype.public_id,
                system_id: doctype.system_id,
                force_quirks: doctype.force_quirks,
            },
            start: self.markup_start,
            end,
        });
    }

    fn force_doctype_quirks(&mut self) {
        self.ensure_doctype().force_quirks = true;
    }

    fn emit_processing_instruction(&mut self, end: usize) {
        if let Some(pi) = self.current_pi.take() {
            self.queue.push_back(HtmlTokenizerToken {
                kind: HtmlTokenizerTokenKind::ProcessingInstruction {
                    target: pi.target,
                    data: pi.data,
                },
                start: self.markup_start,
                end,
            });
        }
    }

    fn finish_at_eof(&mut self) {
        // Input-stream validation errors are recorded during preprocessing, while state-machine
        // errors are recorded as states consume input. html5lib orders its diagnostics by input
        // position, so restore that order once tokenization is complete.
        self.errors.sort_by_key(|error| error.byte);
        self.finished = true;
    }

    fn begin_character_reference(&mut self, return_state: HtmlTokenizerState, input: InputChar) {
        self.return_state = return_state;
        self.state = HtmlTokenizerState::CharacterReference;
        self.temporary_buffer.clear();
        self.temporary_buffer.push('&');
        self.temporary_start = input.start;
        self.temporary_end = input.end;
    }

    fn character_reference_in_attribute(&self) -> bool {
        matches!(
            self.return_state,
            HtmlTokenizerState::AttributeValueDoubleQuoted
                | HtmlTokenizerState::AttributeValueSingleQuoted
                | HtmlTokenizerState::AttributeValueUnquoted
        )
    }

    fn flush_character_reference(&mut self) {
        let text = std::mem::take(&mut self.temporary_buffer);
        if text.is_empty() {
            return;
        }
        if self.character_reference_in_attribute() {
            self.append_attribute_value(&text);
        } else {
            self.emit_text(text, self.temporary_start, self.temporary_end);
        }
    }

    fn finish_numeric_character_reference(&mut self) {
        let mut code = self.character_reference_code;
        if code == 0 {
            self.error("null-character-reference", self.temporary_end);
            code = 0xfffd;
        }
        if code > 0x10ffff {
            self.error(
                "character-reference-outside-unicode-range",
                self.temporary_end,
            );
            code = 0xfffd;
        }
        if (0xd800..=0xdfff).contains(&code) {
            self.error("surrogate-character-reference", self.temporary_end);
            code = 0xfffd;
        }
        if is_noncharacter(code) {
            self.error("noncharacter-character-reference", self.temporary_end);
        }
        let ascii_whitespace = matches!(code, 0x09 | 0x0a | 0x0c | 0x0d | 0x20);
        if code == 0x0d
            || (((..=0x1f).contains(&code) || (0x7f..=0x9f).contains(&code)) && !ascii_whitespace)
        {
            self.error("control-character-reference", self.temporary_end);
            if let Some(replacement) = c1_control_replacement(code) {
                code = replacement;
            }
        }
        let ch = char::from_u32(code).unwrap_or('\u{fffd}');
        self.temporary_buffer = ch.to_string();
        self.flush_character_reference();
    }

    fn add_numeric_digit(&mut self, digit: u32) {
        self.character_reference_code = self
            .character_reference_code
            .saturating_mul(10)
            .saturating_add(digit)
            .min(0x11_0000);
    }

    fn add_hex_digit(&mut self, digit: u32) {
        self.character_reference_code = self
            .character_reference_code
            .saturating_mul(16)
            .saturating_add(digit)
            .min(0x11_0000);
    }

    fn input_matches_at(&self, index: usize, needle: &str, ascii_case_insensitive: bool) -> bool {
        for (offset, expected) in needle.chars().enumerate() {
            let Some(actual) = self.input.get(index + offset).map(|input| input.ch) else {
                return false;
            };
            let matches = if ascii_case_insensitive {
                actual.eq_ignore_ascii_case(&expected)
            } else {
                actual == expected
            };
            if !matches {
                return false;
            }
        }
        true
    }

    fn appropriate_end_tag(&self) -> bool {
        self.current_tag.as_ref().is_some_and(|tag| {
            tag.is_end
                && self
                    .last_start_tag
                    .as_deref()
                    .is_some_and(|last| last == tag.name)
        })
    }

    fn emit_text_like_end_tag_buffer(&mut self, state: HtmlTokenizerState) {
        let buffered = std::mem::take(&mut self.temporary_buffer);
        let text = format!("</{buffered}");
        self.emit_text(text, self.markup_start, self.temporary_end);
        self.state = state;
    }

    fn end_tag_name_step(&mut self, input: InputChar, content_state: HtmlTokenizerState) {
        let ch = input.ch;
        if is_html_whitespace(ch) {
            if self.appropriate_end_tag() {
                self.state = HtmlTokenizerState::BeforeAttributeName;
            } else {
                self.reconsume();
                self.emit_text_like_end_tag_buffer(content_state);
            }
        } else if ch == '/' {
            if self.appropriate_end_tag() {
                self.state = HtmlTokenizerState::SelfClosingStartTag;
            } else {
                self.reconsume();
                self.emit_text_like_end_tag_buffer(content_state);
            }
        } else if ch == '>' {
            if self.appropriate_end_tag() {
                self.state = HtmlTokenizerState::Data;
                self.emit_tag(input.end);
            } else {
                self.reconsume();
                self.emit_text_like_end_tag_buffer(content_state);
            }
        } else if ch.is_ascii_alphabetic() {
            self.append_tag_name(ch);
            self.temporary_buffer.push(ch);
            self.temporary_end = input.end;
        } else {
            self.reconsume();
            self.emit_text_like_end_tag_buffer(content_state);
        }
    }

    fn step(&mut self) {
        if self.pos >= self.input.len() {
            self.step_eof();
            return;
        }
        if self.state == HtmlTokenizerState::NamedCharacterReference {
            self.named_character_reference_step();
            return;
        }
        let input = self.consume();
        let ch = input.ch;
        match self.state {
            HtmlTokenizerState::Data => {
                if ch == '&' {
                    self.begin_character_reference(HtmlTokenizerState::Data, input);
                } else if ch == '<' {
                    self.markup_start = input.start;
                    self.state = HtmlTokenizerState::TagOpen;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.emit_char(ch, input);
                } else {
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::Rcdata => {
                if ch == '&' {
                    self.begin_character_reference(HtmlTokenizerState::Rcdata, input);
                } else if ch == '<' {
                    self.markup_start = input.start;
                    self.state = HtmlTokenizerState::RcdataLessThan;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.emit_replacement(input);
                } else {
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::Rawtext => {
                if ch == '<' {
                    self.markup_start = input.start;
                    self.state = HtmlTokenizerState::RawtextLessThan;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.emit_replacement(input);
                } else {
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::ScriptData => {
                if ch == '<' {
                    self.markup_start = input.start;
                    self.state = HtmlTokenizerState::ScriptDataLessThan;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.emit_replacement(input);
                } else {
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::Plaintext => {
                if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.emit_replacement(input);
                } else {
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::TagOpen => {
                if ch == '!' {
                    self.state = HtmlTokenizerState::MarkupDeclarationOpen;
                } else if ch == '/' {
                    self.state = HtmlTokenizerState::EndTagOpen;
                } else if ch.is_ascii_alphabetic() {
                    self.start_tag_token(false, self.markup_start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::TagName;
                } else if ch == '?' {
                    self.temporary_buffer.clear();
                    self.state = HtmlTokenizerState::ProcessingInstructionOpen;
                } else {
                    self.error("invalid-first-character-of-tag-name", input.start);
                    self.emit_literal("<", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::Data;
                }
            }
            HtmlTokenizerState::EndTagOpen => {
                if ch.is_ascii_alphabetic() {
                    self.start_tag_token(true, self.markup_start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::TagName;
                } else if ch == '>' {
                    self.error("missing-end-tag-name", input.start);
                    self.state = HtmlTokenizerState::Data;
                } else {
                    self.error("invalid-first-character-of-tag-name", input.start);
                    self.current_comment = Some(String::new());
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusComment;
                }
            }
            HtmlTokenizerState::TagName => {
                if is_html_whitespace(ch) {
                    self.state = HtmlTokenizerState::BeforeAttributeName;
                } else if ch == '/' {
                    self.state = HtmlTokenizerState::SelfClosingStartTag;
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_tag(input.end);
                } else {
                    if ch == '\0' {
                        self.error("unexpected-null-character", input.start);
                    }
                    self.append_tag_name(ch);
                }
            }
            HtmlTokenizerState::RcdataLessThan => {
                if ch == '/' {
                    self.temporary_buffer.clear();
                    self.temporary_end = input.end;
                    self.state = HtmlTokenizerState::RcdataEndTagOpen;
                } else {
                    self.emit_literal("<", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::Rcdata;
                }
            }
            HtmlTokenizerState::RcdataEndTagOpen => {
                if ch.is_ascii_alphabetic() {
                    self.start_tag_token(true, self.markup_start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::RcdataEndTagName;
                } else {
                    self.emit_literal("</", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::Rcdata;
                }
            }
            HtmlTokenizerState::RcdataEndTagName => {
                self.end_tag_name_step(input, HtmlTokenizerState::Rcdata);
            }
            HtmlTokenizerState::RawtextLessThan => {
                if ch == '/' {
                    self.temporary_buffer.clear();
                    self.temporary_end = input.end;
                    self.state = HtmlTokenizerState::RawtextEndTagOpen;
                } else {
                    self.emit_literal("<", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::Rawtext;
                }
            }
            HtmlTokenizerState::RawtextEndTagOpen => {
                if ch.is_ascii_alphabetic() {
                    self.start_tag_token(true, self.markup_start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::RawtextEndTagName;
                } else {
                    self.emit_literal("</", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::Rawtext;
                }
            }
            HtmlTokenizerState::RawtextEndTagName => {
                self.end_tag_name_step(input, HtmlTokenizerState::Rawtext);
            }
            HtmlTokenizerState::ScriptDataLessThan => {
                if ch == '/' {
                    self.temporary_buffer.clear();
                    self.temporary_end = input.end;
                    self.state = HtmlTokenizerState::ScriptDataEndTagOpen;
                } else if ch == '!' {
                    self.state = HtmlTokenizerState::ScriptDataEscapeStart;
                    self.emit_literal("<!", self.markup_start, input.end);
                } else {
                    self.emit_literal("<", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptData;
                }
            }
            HtmlTokenizerState::ScriptDataEndTagOpen => {
                if ch.is_ascii_alphabetic() {
                    self.start_tag_token(true, self.markup_start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptDataEndTagName;
                } else {
                    self.emit_literal("</", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptData;
                }
            }
            HtmlTokenizerState::ScriptDataEndTagName => {
                self.end_tag_name_step(input, HtmlTokenizerState::ScriptData);
            }
            HtmlTokenizerState::ScriptDataEscapeStart => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::ScriptDataEscapeStartDash;
                    self.emit_char(ch, input);
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptData;
                }
            }
            HtmlTokenizerState::ScriptDataEscapeStartDash => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::ScriptDataEscapedDashDash;
                    self.emit_char(ch, input);
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptData;
                }
            }
            HtmlTokenizerState::ScriptDataEscaped => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::ScriptDataEscapedDash;
                    self.emit_char(ch, input);
                } else if ch == '<' {
                    self.markup_start = input.start;
                    self.state = HtmlTokenizerState::ScriptDataEscapedLessThan;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.emit_replacement(input);
                } else {
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::ScriptDataEscapedDash => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::ScriptDataEscapedDashDash;
                    self.emit_char(ch, input);
                } else if ch == '<' {
                    self.markup_start = input.start;
                    self.state = HtmlTokenizerState::ScriptDataEscapedLessThan;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.state = HtmlTokenizerState::ScriptDataEscaped;
                    self.emit_replacement(input);
                } else {
                    self.state = HtmlTokenizerState::ScriptDataEscaped;
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::ScriptDataEscapedDashDash => {
                if ch == '-' {
                    self.emit_char(ch, input);
                } else if ch == '<' {
                    self.markup_start = input.start;
                    self.state = HtmlTokenizerState::ScriptDataEscapedLessThan;
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::ScriptData;
                    self.emit_char(ch, input);
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.state = HtmlTokenizerState::ScriptDataEscaped;
                    self.emit_replacement(input);
                } else {
                    self.state = HtmlTokenizerState::ScriptDataEscaped;
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::ScriptDataEscapedLessThan => {
                if ch == '/' {
                    self.temporary_buffer.clear();
                    self.temporary_end = input.end;
                    self.state = HtmlTokenizerState::ScriptDataEscapedEndTagOpen;
                } else if ch.is_ascii_alphabetic() {
                    self.temporary_buffer.clear();
                    self.emit_literal("<", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscapeStart;
                } else {
                    self.emit_literal("<", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptDataEscaped;
                }
            }
            HtmlTokenizerState::ScriptDataEscapedEndTagOpen => {
                if ch.is_ascii_alphabetic() {
                    self.start_tag_token(true, self.markup_start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptDataEscapedEndTagName;
                } else {
                    self.emit_literal("</", self.markup_start, input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptDataEscaped;
                }
            }
            HtmlTokenizerState::ScriptDataEscapedEndTagName => {
                self.end_tag_name_step(input, HtmlTokenizerState::ScriptDataEscaped);
            }
            HtmlTokenizerState::ScriptDataDoubleEscapeStart => {
                if is_html_whitespace(ch) || ch == '/' || ch == '>' {
                    if self.temporary_buffer == "script" {
                        self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
                    } else {
                        self.state = HtmlTokenizerState::ScriptDataEscaped;
                    }
                    self.emit_char(ch, input);
                } else if ch.is_ascii_alphabetic() {
                    self.temporary_buffer.push(ch.to_ascii_lowercase());
                    self.emit_char(ch, input);
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptDataEscaped;
                }
            }
            HtmlTokenizerState::ScriptDataDoubleEscaped => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscapedDash;
                    self.emit_char(ch, input);
                } else if ch == '<' {
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscapedLessThan;
                    self.emit_char(ch, input);
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.emit_replacement(input);
                } else {
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::ScriptDataDoubleEscapedDash => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscapedDashDash;
                    self.emit_char(ch, input);
                } else if ch == '<' {
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscapedLessThan;
                    self.emit_char(ch, input);
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
                    self.emit_replacement(input);
                } else {
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::ScriptDataDoubleEscapedDashDash => {
                if ch == '-' {
                    self.emit_char(ch, input);
                } else if ch == '<' {
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscapedLessThan;
                    self.emit_char(ch, input);
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::ScriptData;
                    self.emit_char(ch, input);
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
                    self.emit_replacement(input);
                } else {
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::ScriptDataDoubleEscapedLessThan => {
                if ch == '/' {
                    self.temporary_buffer.clear();
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscapeEnd;
                    self.emit_char(ch, input);
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
                }
            }
            HtmlTokenizerState::ScriptDataDoubleEscapeEnd => {
                if is_html_whitespace(ch) || ch == '/' || ch == '>' {
                    if self.temporary_buffer == "script" {
                        self.state = HtmlTokenizerState::ScriptDataEscaped;
                    } else {
                        self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
                    }
                    self.emit_char(ch, input);
                } else if ch.is_ascii_alphabetic() {
                    self.temporary_buffer.push(ch.to_ascii_lowercase());
                    self.emit_char(ch, input);
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
                }
            }
            HtmlTokenizerState::BeforeAttributeName => {
                if is_html_whitespace(ch) {
                } else if ch == '/' || ch == '>' {
                    self.reconsume();
                    self.state = HtmlTokenizerState::AfterAttributeName;
                } else if ch == '=' {
                    self.error("unexpected-equals-sign-before-attribute-name", input.start);
                    self.start_attribute("=".into());
                    self.state = HtmlTokenizerState::AttributeName;
                } else {
                    self.start_attribute(String::new());
                    self.reconsume();
                    self.state = HtmlTokenizerState::AttributeName;
                }
            }
            HtmlTokenizerState::AttributeName => {
                if is_html_whitespace(ch) || ch == '/' || ch == '>' {
                    self.reconsume();
                    self.state = HtmlTokenizerState::AfterAttributeName;
                } else if ch == '=' {
                    self.mark_attribute_value_present();
                    self.state = HtmlTokenizerState::BeforeAttributeValue;
                } else {
                    if matches!(ch, '"' | '\'' | '<') {
                        self.error("unexpected-character-in-attribute-name", input.start);
                    }
                    if ch == '\0' {
                        self.error("unexpected-null-character", input.start);
                    }
                    self.append_attribute_name(ch);
                }
            }
            HtmlTokenizerState::AfterAttributeName => {
                if is_html_whitespace(ch) {
                } else if ch == '/' {
                    self.state = HtmlTokenizerState::SelfClosingStartTag;
                } else if ch == '=' {
                    self.mark_attribute_value_present();
                    self.state = HtmlTokenizerState::BeforeAttributeValue;
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_tag(input.end);
                } else {
                    self.start_attribute(String::new());
                    self.reconsume();
                    self.state = HtmlTokenizerState::AttributeName;
                }
            }
            HtmlTokenizerState::BeforeAttributeValue => {
                if is_html_whitespace(ch) {
                } else if ch == '"' {
                    self.state = HtmlTokenizerState::AttributeValueDoubleQuoted;
                } else if ch == '\'' {
                    self.state = HtmlTokenizerState::AttributeValueSingleQuoted;
                } else if ch == '>' {
                    self.error("missing-attribute-value", input.start);
                    self.state = HtmlTokenizerState::Data;
                    self.emit_tag(input.end);
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::AttributeValueUnquoted;
                }
            }
            HtmlTokenizerState::AttributeValueDoubleQuoted => {
                if ch == '"' {
                    self.state = HtmlTokenizerState::AfterAttributeValueQuoted;
                } else if ch == '&' {
                    self.begin_character_reference(
                        HtmlTokenizerState::AttributeValueDoubleQuoted,
                        input,
                    );
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.append_attribute_value("\u{fffd}");
                } else {
                    self.append_attribute_value(&ch.to_string());
                }
            }
            HtmlTokenizerState::AttributeValueSingleQuoted => {
                if ch == '\'' {
                    self.state = HtmlTokenizerState::AfterAttributeValueQuoted;
                } else if ch == '&' {
                    self.begin_character_reference(
                        HtmlTokenizerState::AttributeValueSingleQuoted,
                        input,
                    );
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    self.append_attribute_value("\u{fffd}");
                } else {
                    self.append_attribute_value(&ch.to_string());
                }
            }
            HtmlTokenizerState::AttributeValueUnquoted => {
                if is_html_whitespace(ch) {
                    self.state = HtmlTokenizerState::BeforeAttributeName;
                } else if ch == '&' {
                    self.begin_character_reference(
                        HtmlTokenizerState::AttributeValueUnquoted,
                        input,
                    );
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_tag(input.end);
                } else {
                    if matches!(ch, '"' | '\'' | '<' | '=' | '`') {
                        self.error(
                            "unexpected-character-in-unquoted-attribute-value",
                            input.start,
                        );
                    }
                    if ch == '\0' {
                        self.error("unexpected-null-character", input.start);
                        self.append_attribute_value("\u{fffd}");
                    } else {
                        self.append_attribute_value(&ch.to_string());
                    }
                }
            }
            HtmlTokenizerState::AfterAttributeValueQuoted => {
                if is_html_whitespace(ch) {
                    self.state = HtmlTokenizerState::BeforeAttributeName;
                } else if ch == '/' {
                    self.state = HtmlTokenizerState::SelfClosingStartTag;
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_tag(input.end);
                } else {
                    self.error("missing-whitespace-between-attributes", input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::BeforeAttributeName;
                }
            }
            HtmlTokenizerState::SelfClosingStartTag => {
                if ch == '>' {
                    if let Some(tag) = &mut self.current_tag {
                        tag.self_closing = true;
                    }
                    self.state = HtmlTokenizerState::Data;
                    self.emit_tag(input.end);
                } else {
                    self.error("unexpected-solidus-in-tag", input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::BeforeAttributeName;
                }
            }
            HtmlTokenizerState::BogusComment => {
                if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_comment(input.end);
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    if let Some(comment) = &mut self.current_comment {
                        comment.push('\u{fffd}');
                    }
                } else if let Some(comment) = &mut self.current_comment {
                    comment.push(ch);
                }
            }
            HtmlTokenizerState::MarkupDeclarationOpen => {
                let index = self.pos - 1;
                if self.input_matches_at(index, "--", false) {
                    self.pos = index + 2;
                    self.current_comment = Some(String::new());
                    self.state = HtmlTokenizerState::CommentStart;
                } else if self.input_matches_at(index, "doctype", true) {
                    self.pos = index + "doctype".len();
                    self.state = HtmlTokenizerState::Doctype;
                } else if self.input_matches_at(index, "[CDATA[", false) {
                    self.pos = index + "[CDATA[".len();
                    if self.foreign_content {
                        self.state = HtmlTokenizerState::CdataSection;
                    } else {
                        self.error("cdata-in-html-content", input.start);
                        self.current_comment = Some("[CDATA[".into());
                        self.state = HtmlTokenizerState::BogusComment;
                    }
                } else {
                    self.error("incorrectly-opened-comment", input.start);
                    self.current_comment = Some(String::new());
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusComment;
                }
            }
            HtmlTokenizerState::CommentStart => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::CommentStartDash;
                } else if ch == '>' {
                    self.error("abrupt-closing-of-empty-comment", input.start);
                    self.state = HtmlTokenizerState::Data;
                    self.emit_comment(input.end);
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::Comment;
                }
            }
            HtmlTokenizerState::CommentStartDash => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::CommentEnd;
                } else if ch == '>' {
                    self.error("abrupt-closing-of-empty-comment", input.start);
                    self.state = HtmlTokenizerState::Data;
                    self.emit_comment(input.end);
                } else {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push('-');
                    }
                    self.reconsume();
                    self.state = HtmlTokenizerState::Comment;
                }
            }
            HtmlTokenizerState::Comment => {
                if ch == '<' {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push(ch);
                    }
                    self.state = HtmlTokenizerState::CommentLessThan;
                } else if ch == '-' {
                    self.state = HtmlTokenizerState::CommentEndDash;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    if let Some(comment) = &mut self.current_comment {
                        comment.push('\u{fffd}');
                    }
                } else if let Some(comment) = &mut self.current_comment {
                    comment.push(ch);
                }
            }
            HtmlTokenizerState::CommentLessThan => {
                if ch == '!' {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push(ch);
                    }
                    self.state = HtmlTokenizerState::CommentLessThanBang;
                } else if ch == '<' {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push(ch);
                    }
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::Comment;
                }
            }
            HtmlTokenizerState::CommentLessThanBang => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::CommentLessThanBangDash;
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::Comment;
                }
            }
            HtmlTokenizerState::CommentLessThanBangDash => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::CommentLessThanBangDashDash;
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::CommentEndDash;
                }
            }
            HtmlTokenizerState::CommentLessThanBangDashDash => {
                if ch == '>' {
                    self.reconsume();
                    self.state = HtmlTokenizerState::CommentEnd;
                } else {
                    self.error("nested-comment", input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::CommentEnd;
                }
            }
            HtmlTokenizerState::CommentEndDash => {
                if ch == '-' {
                    self.state = HtmlTokenizerState::CommentEnd;
                } else {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push('-');
                    }
                    self.reconsume();
                    self.state = HtmlTokenizerState::Comment;
                }
            }
            HtmlTokenizerState::CommentEnd => {
                if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_comment(input.end);
                } else if ch == '!' {
                    self.state = HtmlTokenizerState::CommentEndBang;
                } else if ch == '-' {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push('-');
                    }
                } else {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push_str("--");
                    }
                    self.reconsume();
                    self.state = HtmlTokenizerState::Comment;
                }
            }
            HtmlTokenizerState::CommentEndBang => {
                if ch == '-' {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push_str("--!");
                    }
                    self.state = HtmlTokenizerState::CommentEndDash;
                } else if ch == '>' {
                    self.error("incorrectly-closed-comment", input.start);
                    self.state = HtmlTokenizerState::Data;
                    self.emit_comment(input.end);
                } else {
                    if let Some(comment) = &mut self.current_comment {
                        comment.push_str("--!");
                    }
                    self.reconsume();
                    self.state = HtmlTokenizerState::Comment;
                }
            }
            HtmlTokenizerState::Doctype => {
                if is_html_whitespace(ch) {
                    self.state = HtmlTokenizerState::BeforeDoctypeName;
                } else if ch == '>' {
                    self.reconsume();
                    self.state = HtmlTokenizerState::BeforeDoctypeName;
                } else {
                    self.error("missing-whitespace-before-doctype-name", input.start);
                    self.reconsume();
                    self.state = HtmlTokenizerState::BeforeDoctypeName;
                }
            }
            HtmlTokenizerState::BeforeDoctypeName => {
                if is_html_whitespace(ch) {
                } else if ch == '>' {
                    self.error("missing-doctype-name", input.start);
                    self.force_doctype_quirks();
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else {
                    if ch == '\0' {
                        self.error("unexpected-null-character", input.start);
                    }
                    let first = if ch.is_ascii_uppercase() {
                        ch.to_ascii_lowercase()
                    } else if ch == '\0' {
                        '\u{fffd}'
                    } else {
                        ch
                    };
                    self.current_doctype = Some(DoctypeBuild {
                        name: Some(first.to_string()),
                        public_id: None,
                        system_id: None,
                        force_quirks: false,
                    });
                    self.state = HtmlTokenizerState::DoctypeName;
                }
            }
            HtmlTokenizerState::DoctypeName => {
                if is_html_whitespace(ch) {
                    self.state = HtmlTokenizerState::AfterDoctypeName;
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else {
                    if ch == '\0' {
                        self.error("unexpected-null-character", input.start);
                    }
                    let value = if ch.is_ascii_uppercase() {
                        ch.to_ascii_lowercase()
                    } else if ch == '\0' {
                        '\u{fffd}'
                    } else {
                        ch
                    };
                    if let Some(name) = &mut self.ensure_doctype().name {
                        name.push(value);
                    }
                }
            }
            HtmlTokenizerState::AfterDoctypeName => {
                if is_html_whitespace(ch) {
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else {
                    let index = self.pos - 1;
                    if self.input_matches_at(index, "public", true) {
                        self.pos = index + "public".len();
                        self.state = HtmlTokenizerState::AfterDoctypePublicKeyword;
                    } else if self.input_matches_at(index, "system", true) {
                        self.pos = index + "system".len();
                        self.state = HtmlTokenizerState::AfterDoctypeSystemKeyword;
                    } else {
                        self.error("invalid-character-sequence-after-doctype-name", input.start);
                        self.force_doctype_quirks();
                        self.reconsume();
                        self.state = HtmlTokenizerState::BogusDoctype;
                    }
                }
            }
            HtmlTokenizerState::AfterDoctypePublicKeyword => {
                if is_html_whitespace(ch) {
                    self.state = HtmlTokenizerState::BeforeDoctypePublicIdentifier;
                } else if ch == '"' || ch == '\'' {
                    self.error(
                        "missing-whitespace-after-doctype-public-keyword",
                        input.start,
                    );
                    self.ensure_doctype().public_id = Some(String::new());
                    self.state = if ch == '"' {
                        HtmlTokenizerState::DoctypePublicIdentifierDoubleQuoted
                    } else {
                        HtmlTokenizerState::DoctypePublicIdentifierSingleQuoted
                    };
                } else if ch == '>' {
                    self.error("missing-doctype-public-identifier", input.start);
                    self.force_doctype_quirks();
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else {
                    self.error(
                        "missing-quote-before-doctype-public-identifier",
                        input.start,
                    );
                    self.force_doctype_quirks();
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusDoctype;
                }
            }
            HtmlTokenizerState::BeforeDoctypePublicIdentifier => {
                if is_html_whitespace(ch) {
                } else if ch == '"' || ch == '\'' {
                    self.ensure_doctype().public_id = Some(String::new());
                    self.state = if ch == '"' {
                        HtmlTokenizerState::DoctypePublicIdentifierDoubleQuoted
                    } else {
                        HtmlTokenizerState::DoctypePublicIdentifierSingleQuoted
                    };
                } else if ch == '>' {
                    self.error("missing-doctype-public-identifier", input.start);
                    self.force_doctype_quirks();
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else {
                    self.error(
                        "missing-quote-before-doctype-public-identifier",
                        input.start,
                    );
                    self.force_doctype_quirks();
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusDoctype;
                }
            }
            HtmlTokenizerState::DoctypePublicIdentifierDoubleQuoted
            | HtmlTokenizerState::DoctypePublicIdentifierSingleQuoted => {
                let quote = if self.state == HtmlTokenizerState::DoctypePublicIdentifierDoubleQuoted
                {
                    '"'
                } else {
                    '\''
                };
                if ch == quote {
                    self.state = HtmlTokenizerState::AfterDoctypePublicIdentifier;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    if let Some(public) = &mut self.ensure_doctype().public_id {
                        public.push('\u{fffd}');
                    }
                } else if ch == '>' {
                    self.error("abrupt-doctype-public-identifier", input.start);
                    self.force_doctype_quirks();
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else if let Some(public) = &mut self.ensure_doctype().public_id {
                    public.push(ch);
                }
            }
            HtmlTokenizerState::AfterDoctypePublicIdentifier => {
                if is_html_whitespace(ch) {
                    self.state = HtmlTokenizerState::BetweenDoctypePublicAndSystemIdentifiers;
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else if ch == '"' || ch == '\'' {
                    self.error(
                        "missing-whitespace-between-doctype-public-and-system-identifiers",
                        input.start,
                    );
                    self.ensure_doctype().system_id = Some(String::new());
                    self.state = if ch == '"' {
                        HtmlTokenizerState::DoctypeSystemIdentifierDoubleQuoted
                    } else {
                        HtmlTokenizerState::DoctypeSystemIdentifierSingleQuoted
                    };
                } else {
                    self.error(
                        "missing-quote-before-doctype-system-identifier",
                        input.start,
                    );
                    self.force_doctype_quirks();
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusDoctype;
                }
            }
            HtmlTokenizerState::BetweenDoctypePublicAndSystemIdentifiers => {
                if is_html_whitespace(ch) {
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else if ch == '"' || ch == '\'' {
                    self.ensure_doctype().system_id = Some(String::new());
                    self.state = if ch == '"' {
                        HtmlTokenizerState::DoctypeSystemIdentifierDoubleQuoted
                    } else {
                        HtmlTokenizerState::DoctypeSystemIdentifierSingleQuoted
                    };
                } else {
                    self.error(
                        "missing-quote-before-doctype-system-identifier",
                        input.start,
                    );
                    self.force_doctype_quirks();
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusDoctype;
                }
            }
            HtmlTokenizerState::AfterDoctypeSystemKeyword => {
                if is_html_whitespace(ch) {
                    self.state = HtmlTokenizerState::BeforeDoctypeSystemIdentifier;
                } else if ch == '"' || ch == '\'' {
                    self.error(
                        "missing-whitespace-after-doctype-system-keyword",
                        input.start,
                    );
                    self.ensure_doctype().system_id = Some(String::new());
                    self.state = if ch == '"' {
                        HtmlTokenizerState::DoctypeSystemIdentifierDoubleQuoted
                    } else {
                        HtmlTokenizerState::DoctypeSystemIdentifierSingleQuoted
                    };
                } else if ch == '>' {
                    self.error("missing-doctype-system-identifier", input.start);
                    self.force_doctype_quirks();
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else {
                    self.error(
                        "missing-quote-before-doctype-system-identifier",
                        input.start,
                    );
                    self.force_doctype_quirks();
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusDoctype;
                }
            }
            HtmlTokenizerState::BeforeDoctypeSystemIdentifier => {
                if is_html_whitespace(ch) {
                } else if ch == '"' || ch == '\'' {
                    self.ensure_doctype().system_id = Some(String::new());
                    self.state = if ch == '"' {
                        HtmlTokenizerState::DoctypeSystemIdentifierDoubleQuoted
                    } else {
                        HtmlTokenizerState::DoctypeSystemIdentifierSingleQuoted
                    };
                } else if ch == '>' {
                    self.error("missing-doctype-system-identifier", input.start);
                    self.force_doctype_quirks();
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else {
                    self.error(
                        "missing-quote-before-doctype-system-identifier",
                        input.start,
                    );
                    self.force_doctype_quirks();
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusDoctype;
                }
            }
            HtmlTokenizerState::DoctypeSystemIdentifierDoubleQuoted
            | HtmlTokenizerState::DoctypeSystemIdentifierSingleQuoted => {
                let quote = if self.state == HtmlTokenizerState::DoctypeSystemIdentifierDoubleQuoted
                {
                    '"'
                } else {
                    '\''
                };
                if ch == quote {
                    self.state = HtmlTokenizerState::AfterDoctypeSystemIdentifier;
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                    if let Some(system) = &mut self.ensure_doctype().system_id {
                        system.push('\u{fffd}');
                    }
                } else if ch == '>' {
                    self.error("abrupt-doctype-system-identifier", input.start);
                    self.force_doctype_quirks();
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else if let Some(system) = &mut self.ensure_doctype().system_id {
                    system.push(ch);
                }
            }
            HtmlTokenizerState::AfterDoctypeSystemIdentifier => {
                if is_html_whitespace(ch) {
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else {
                    self.error(
                        "unexpected-character-after-doctype-system-identifier",
                        input.start,
                    );
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusDoctype;
                }
            }
            HtmlTokenizerState::BogusDoctype => {
                if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_doctype(input.end);
                } else if ch == '\0' {
                    self.error("unexpected-null-character", input.start);
                }
            }
            HtmlTokenizerState::CdataSection => {
                if ch == ']' {
                    self.state = HtmlTokenizerState::CdataSectionBracket;
                } else {
                    self.emit_char(ch, input);
                }
            }
            HtmlTokenizerState::CdataSectionBracket => {
                if ch == ']' {
                    self.state = HtmlTokenizerState::CdataSectionEnd;
                } else {
                    self.emit_literal("]", input.start, input.end);
                    self.reconsume();
                    self.state = HtmlTokenizerState::CdataSection;
                }
            }
            HtmlTokenizerState::CdataSectionEnd => {
                if ch == ']' {
                    self.emit_char(ch, input);
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                } else {
                    self.emit_literal("]]", input.start, input.end);
                    self.reconsume();
                    self.state = HtmlTokenizerState::CdataSection;
                }
            }
            HtmlTokenizerState::ProcessingInstructionOpen => {
                if ch.is_ascii_alphabetic() || ch == '_' {
                    self.reconsume();
                    self.state = HtmlTokenizerState::ProcessingInstructionTarget;
                } else {
                    self.error(
                        "invalid-first-character-of-processing-instruction-target",
                        input.start,
                    );
                    self.current_comment =
                        Some(format!("?{}", std::mem::take(&mut self.temporary_buffer)));
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusComment;
                }
            }
            HtmlTokenizerState::ProcessingInstructionTarget => {
                if is_html_whitespace(ch) || ch == '?' || ch == '>' {
                    let target = std::mem::take(&mut self.temporary_buffer);
                    if target.eq_ignore_ascii_case("xml")
                        || target.eq_ignore_ascii_case("xml-stylesheet")
                    {
                        self.error("disallowed-processing-instruction-target", input.start);
                        self.current_comment = Some(format!("?{target}"));
                        self.reconsume();
                        self.state = HtmlTokenizerState::BogusComment;
                    } else {
                        self.current_pi = Some(ProcessingInstructionBuild {
                            target,
                            data: String::new(),
                        });
                        self.reconsume();
                        self.state = HtmlTokenizerState::AfterProcessingInstructionTarget;
                    }
                } else if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                    self.temporary_buffer.push(ch);
                } else {
                    self.error("invalid-processing-instruction-target", input.start);
                    self.current_comment =
                        Some(format!("?{}", std::mem::take(&mut self.temporary_buffer)));
                    self.reconsume();
                    self.state = HtmlTokenizerState::BogusComment;
                }
            }
            HtmlTokenizerState::AfterProcessingInstructionTarget => {
                if is_html_whitespace(ch) {
                } else {
                    self.reconsume();
                    self.state = HtmlTokenizerState::ProcessingInstructionData;
                }
            }
            HtmlTokenizerState::ProcessingInstructionData => {
                if ch == '?' {
                    self.state = HtmlTokenizerState::ProcessingInstructionQuestionable;
                } else if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_processing_instruction(input.end);
                } else if let Some(pi) = &mut self.current_pi {
                    pi.data.push(ch);
                }
            }
            HtmlTokenizerState::ProcessingInstructionQuestionable => {
                if ch == '>' {
                    self.state = HtmlTokenizerState::Data;
                    self.emit_processing_instruction(input.end);
                } else {
                    if let Some(pi) = &mut self.current_pi {
                        pi.data.push('?');
                    }
                    self.reconsume();
                    self.state = HtmlTokenizerState::ProcessingInstructionData;
                }
            }
            HtmlTokenizerState::CharacterReference => {
                if ch.is_ascii_alphanumeric() {
                    self.reconsume();
                    self.state = HtmlTokenizerState::NamedCharacterReference;
                } else if ch == '#' {
                    self.temporary_buffer.push(ch);
                    self.temporary_end = input.end;
                    self.state = HtmlTokenizerState::NumericCharacterReference;
                } else {
                    self.flush_character_reference();
                    self.reconsume();
                    self.state = self.return_state;
                }
            }
            HtmlTokenizerState::NamedCharacterReference => {
                self.named_character_reference_step();
            }
            HtmlTokenizerState::AmbiguousAmpersand => {
                if ch.is_ascii_alphanumeric() {
                    if self.character_reference_in_attribute() {
                        self.append_attribute_value(&ch.to_string());
                    } else {
                        self.emit_char(ch, input);
                    }
                } else {
                    if ch == ';' {
                        self.error("unknown-named-character-reference", input.start);
                    }
                    self.reconsume();
                    self.state = self.return_state;
                }
            }
            HtmlTokenizerState::NumericCharacterReference => {
                self.character_reference_code = 0;
                if ch == 'x' || ch == 'X' {
                    self.temporary_buffer.push(ch);
                    self.temporary_end = input.end;
                    self.state = HtmlTokenizerState::HexadecimalCharacterReferenceStart;
                } else if ch.is_ascii_digit() {
                    self.reconsume();
                    self.state = HtmlTokenizerState::DecimalCharacterReference;
                } else {
                    self.error(
                        "absence-of-digits-in-numeric-character-reference",
                        input.start,
                    );
                    self.flush_character_reference();
                    self.reconsume();
                    self.state = self.return_state;
                }
            }
            HtmlTokenizerState::HexadecimalCharacterReferenceStart => {
                if ch.is_ascii_hexdigit() {
                    self.reconsume();
                    self.state = HtmlTokenizerState::HexadecimalCharacterReference;
                } else {
                    self.error(
                        "absence-of-digits-in-numeric-character-reference",
                        input.start,
                    );
                    self.flush_character_reference();
                    self.reconsume();
                    self.state = self.return_state;
                }
            }
            HtmlTokenizerState::HexadecimalCharacterReference => {
                if ch.is_ascii_digit() {
                    self.add_hex_digit(ch as u32 - '0' as u32);
                    self.temporary_end = input.end;
                } else if ('a'..='f').contains(&ch) {
                    self.add_hex_digit(ch as u32 - 'a' as u32 + 10);
                    self.temporary_end = input.end;
                } else if ('A'..='F').contains(&ch) {
                    self.add_hex_digit(ch as u32 - 'A' as u32 + 10);
                    self.temporary_end = input.end;
                } else if ch == ';' {
                    self.temporary_end = input.end;
                    self.finish_numeric_character_reference();
                    self.state = self.return_state;
                } else {
                    self.error("missing-semicolon-after-character-reference", input.start);
                    self.finish_numeric_character_reference();
                    self.reconsume();
                    self.state = self.return_state;
                }
            }
            HtmlTokenizerState::DecimalCharacterReference => {
                if ch.is_ascii_digit() {
                    self.add_numeric_digit(ch as u32 - '0' as u32);
                    self.temporary_end = input.end;
                } else if ch == ';' {
                    self.temporary_end = input.end;
                    self.finish_numeric_character_reference();
                    self.state = self.return_state;
                } else {
                    self.error("missing-semicolon-after-character-reference", input.start);
                    self.finish_numeric_character_reference();
                    self.reconsume();
                    self.state = self.return_state;
                }
            }
            HtmlTokenizerState::NumericCharacterReferenceEnd => {
                self.finish_numeric_character_reference();
                self.state = self.return_state;
            }
        }
    }

    fn named_character_reference_step(&mut self) {
        let mut scan_end = self.pos;
        while scan_end - self.pos < 31
            && self
                .input
                .get(scan_end)
                .is_some_and(|input| input.ch.is_ascii_alphanumeric())
        {
            scan_end += 1;
        }
        let available = scan_end.saturating_sub(self.pos);
        let mut selected: Option<(usize, &'static str, bool)> = None;
        for len in (1..=available).rev() {
            let mut name = String::new();
            for index in self.pos..self.pos + len {
                if let Some(input) = self.input.get(index) {
                    name.push(input.ch);
                }
            }
            let Some(value) = named_entity(&name) else {
                continue;
            };
            let has_semicolon = self
                .input
                .get(self.pos + len)
                .is_some_and(|input| input.ch == ';');
            if has_semicolon || LEGACY_SEMICOLONLESS_ENTITIES.contains(&name.as_str()) {
                let consumed = len + usize::from(has_semicolon);
                selected = Some((consumed, value, has_semicolon));
                break;
            }
        }
        if let Some((consumed, value, has_semicolon)) = selected {
            for _ in 0..consumed {
                if self.pos < self.input.len() {
                    let input = self.consume();
                    self.temporary_buffer.push(input.ch);
                    self.temporary_end = input.end;
                }
            }
            let next_is_attr_blocker = self
                .input
                .get(self.pos)
                .is_some_and(|input| input.ch == '=' || input.ch.is_ascii_alphanumeric());
            if self.character_reference_in_attribute() && !has_semicolon && next_is_attr_blocker {
                self.flush_character_reference();
            } else {
                if !has_semicolon {
                    self.error(
                        "missing-semicolon-after-character-reference",
                        self.temporary_end,
                    );
                }
                self.temporary_buffer = value.to_owned();
                self.flush_character_reference();
            }
            self.state = self.return_state;
        } else {
            self.flush_character_reference();
            self.state = HtmlTokenizerState::AmbiguousAmpersand;
        }
    }

    fn step_eof(&mut self) {
        match self.state {
            HtmlTokenizerState::Data
            | HtmlTokenizerState::Rcdata
            | HtmlTokenizerState::Rawtext
            | HtmlTokenizerState::ScriptData
            | HtmlTokenizerState::Plaintext => self.finish_at_eof(),
            HtmlTokenizerState::CdataSection => {
                self.error("eof-in-cdata", self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::TagOpen => {
                self.error("eof-before-tag-name", self.eof_byte());
                self.emit_literal("<", self.markup_start, self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::EndTagOpen => {
                self.error("eof-before-tag-name", self.eof_byte());
                self.emit_literal("</", self.markup_start, self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::TagName
            | HtmlTokenizerState::BeforeAttributeName
            | HtmlTokenizerState::AttributeName
            | HtmlTokenizerState::AfterAttributeName
            | HtmlTokenizerState::BeforeAttributeValue
            | HtmlTokenizerState::AttributeValueDoubleQuoted
            | HtmlTokenizerState::AttributeValueSingleQuoted
            | HtmlTokenizerState::AttributeValueUnquoted
            | HtmlTokenizerState::AfterAttributeValueQuoted
            | HtmlTokenizerState::SelfClosingStartTag => {
                self.error("eof-in-tag", self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::RcdataLessThan => {
                self.emit_literal("<", self.markup_start, self.eof_byte());
                self.state = HtmlTokenizerState::Rcdata;
            }
            HtmlTokenizerState::RawtextLessThan => {
                self.emit_literal("<", self.markup_start, self.eof_byte());
                self.state = HtmlTokenizerState::Rawtext;
            }
            HtmlTokenizerState::ScriptDataLessThan => {
                self.emit_literal("<", self.markup_start, self.eof_byte());
                self.state = HtmlTokenizerState::ScriptData;
            }
            HtmlTokenizerState::RcdataEndTagOpen => {
                self.emit_literal("</", self.markup_start, self.eof_byte());
                self.state = HtmlTokenizerState::Rcdata;
            }
            HtmlTokenizerState::RawtextEndTagOpen => {
                self.emit_literal("</", self.markup_start, self.eof_byte());
                self.state = HtmlTokenizerState::Rawtext;
            }
            HtmlTokenizerState::ScriptDataEndTagOpen => {
                self.emit_literal("</", self.markup_start, self.eof_byte());
                self.state = HtmlTokenizerState::ScriptData;
            }
            HtmlTokenizerState::ScriptDataEscapedEndTagOpen => {
                self.emit_literal("</", self.markup_start, self.eof_byte());
                self.state = HtmlTokenizerState::ScriptDataEscaped;
            }
            HtmlTokenizerState::RcdataEndTagName => {
                self.emit_text_like_end_tag_buffer(HtmlTokenizerState::Rcdata);
            }
            HtmlTokenizerState::RawtextEndTagName => {
                self.emit_text_like_end_tag_buffer(HtmlTokenizerState::Rawtext);
            }
            HtmlTokenizerState::ScriptDataEndTagName => {
                self.emit_text_like_end_tag_buffer(HtmlTokenizerState::ScriptData);
            }
            HtmlTokenizerState::ScriptDataEscapedEndTagName => {
                self.emit_text_like_end_tag_buffer(HtmlTokenizerState::ScriptDataEscaped);
            }
            HtmlTokenizerState::ScriptDataEscapeStart
            | HtmlTokenizerState::ScriptDataEscapeStartDash => {
                self.state = HtmlTokenizerState::ScriptData;
            }
            HtmlTokenizerState::ScriptDataEscaped
            | HtmlTokenizerState::ScriptDataEscapedDash
            | HtmlTokenizerState::ScriptDataEscapedDashDash
            | HtmlTokenizerState::ScriptDataDoubleEscaped
            | HtmlTokenizerState::ScriptDataDoubleEscapedDash
            | HtmlTokenizerState::ScriptDataDoubleEscapedDashDash => {
                self.error("eof-in-script-html-comment-like-text", self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::ScriptDataEscapedLessThan => {
                self.emit_literal("<", self.markup_start, self.eof_byte());
                self.state = HtmlTokenizerState::ScriptDataEscaped;
            }
            HtmlTokenizerState::ScriptDataDoubleEscapeStart => {
                self.state = HtmlTokenizerState::ScriptDataEscaped;
            }
            HtmlTokenizerState::ScriptDataDoubleEscapedLessThan => {
                self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
            }
            HtmlTokenizerState::ScriptDataDoubleEscapeEnd => {
                self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
            }
            HtmlTokenizerState::BogusComment => {
                self.emit_comment(self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::MarkupDeclarationOpen => {
                self.error("incorrectly-opened-comment", self.eof_byte());
                self.current_comment = Some(String::new());
                self.state = HtmlTokenizerState::BogusComment;
            }
            HtmlTokenizerState::CommentStart => {
                self.state = HtmlTokenizerState::Comment;
            }
            HtmlTokenizerState::CommentStartDash
            | HtmlTokenizerState::Comment
            | HtmlTokenizerState::CommentLessThan
            | HtmlTokenizerState::CommentLessThanBang
            | HtmlTokenizerState::CommentLessThanBangDash
            | HtmlTokenizerState::CommentLessThanBangDashDash
            | HtmlTokenizerState::CommentEndDash
            | HtmlTokenizerState::CommentEnd
            | HtmlTokenizerState::CommentEndBang => {
                self.error("eof-in-comment", self.eof_byte());
                self.emit_comment(self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::Doctype
            | HtmlTokenizerState::BeforeDoctypeName
            | HtmlTokenizerState::DoctypeName
            | HtmlTokenizerState::AfterDoctypeName
            | HtmlTokenizerState::AfterDoctypePublicKeyword
            | HtmlTokenizerState::BeforeDoctypePublicIdentifier
            | HtmlTokenizerState::DoctypePublicIdentifierDoubleQuoted
            | HtmlTokenizerState::DoctypePublicIdentifierSingleQuoted
            | HtmlTokenizerState::AfterDoctypePublicIdentifier
            | HtmlTokenizerState::BetweenDoctypePublicAndSystemIdentifiers
            | HtmlTokenizerState::AfterDoctypeSystemKeyword
            | HtmlTokenizerState::BeforeDoctypeSystemIdentifier
            | HtmlTokenizerState::DoctypeSystemIdentifierDoubleQuoted
            | HtmlTokenizerState::DoctypeSystemIdentifierSingleQuoted
            | HtmlTokenizerState::AfterDoctypeSystemIdentifier => {
                self.error("eof-in-doctype", self.eof_byte());
                self.force_doctype_quirks();
                self.emit_doctype(self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::BogusDoctype => {
                self.emit_doctype(self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::CdataSectionBracket => {
                self.emit_literal("]", self.eof_byte(), self.eof_byte());
                self.state = HtmlTokenizerState::CdataSection;
            }
            HtmlTokenizerState::CdataSectionEnd => {
                self.emit_literal("]]", self.eof_byte(), self.eof_byte());
                self.state = HtmlTokenizerState::CdataSection;
            }
            HtmlTokenizerState::ProcessingInstructionOpen
            | HtmlTokenizerState::ProcessingInstructionTarget
            | HtmlTokenizerState::AfterProcessingInstructionTarget
            | HtmlTokenizerState::ProcessingInstructionData
            | HtmlTokenizerState::ProcessingInstructionQuestionable => {
                self.error("eof-in-processing-instruction", self.eof_byte());
                self.finish_at_eof();
            }
            HtmlTokenizerState::CharacterReference => {
                self.flush_character_reference();
                self.state = self.return_state;
            }
            HtmlTokenizerState::NamedCharacterReference => {
                self.named_character_reference_step();
            }
            HtmlTokenizerState::AmbiguousAmpersand => {
                self.state = self.return_state;
            }
            HtmlTokenizerState::NumericCharacterReference
            | HtmlTokenizerState::HexadecimalCharacterReferenceStart => {
                self.error(
                    "absence-of-digits-in-numeric-character-reference",
                    self.eof_byte(),
                );
                self.flush_character_reference();
                self.state = self.return_state;
            }
            HtmlTokenizerState::HexadecimalCharacterReference
            | HtmlTokenizerState::DecimalCharacterReference => {
                self.error(
                    "missing-semicolon-after-character-reference",
                    self.eof_byte(),
                );
                self.finish_numeric_character_reference();
                self.state = self.return_state;
            }
            HtmlTokenizerState::NumericCharacterReferenceEnd => {
                self.finish_numeric_character_reference();
                self.state = self.return_state;
            }
        }
    }
}
