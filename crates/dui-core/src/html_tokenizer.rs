//! Clean-room HTML Standard (§13.2.5) tokenizer.
//!
//! The tokenizer operates on the HTML input stream (CR/CRLF normalized to LF) while keeping
//! original UTF-8 byte offsets on emitted tokens. It is pure data-in/data-out code: no I/O, no
//! clock, and no randomness.

use character_reference::is_noncharacter;
use std::collections::VecDeque;

mod character_reference;
mod comment;
mod doctype;
mod end_of_input;
mod processing_instruction;
mod script_data;
mod tag;
mod text;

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

fn is_html_whitespace(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\u{000c}' | ' ')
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

    fn finish_at_eof(&mut self) {
        // Input-stream validation errors are recorded during preprocessing, while state-machine
        // errors are recorded as states consume input. html5lib orders its diagnostics by input
        // position, so restore that order once tokenization is complete.
        self.errors.sort_by_key(|error| error.byte);
        self.finished = true;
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

    fn step(&mut self) {
        use HtmlTokenizerState as State;

        if self.pos >= self.input.len() {
            self.step_eof();
            return;
        }
        if self.state == HtmlTokenizerState::NamedCharacterReference {
            self.named_character_reference_step();
            return;
        }
        let input = self.consume();
        match self.state {
            State::Data => self.data_state(input),
            State::Rcdata => self.rcdata_state(input),
            State::Rawtext => self.rawtext_state(input),
            State::ScriptData => self.script_data_state(input),
            State::Plaintext => self.plaintext_state(input),
            State::TagOpen => self.tag_open_state(input),
            State::EndTagOpen => self.end_tag_open_state(input),
            State::TagName => self.tag_name_state(input),
            State::RcdataLessThan => self.rcdata_less_than_state(input),
            State::RcdataEndTagOpen => self.rcdata_end_tag_open_state(input),
            State::RcdataEndTagName => self.rcdata_end_tag_name_state(input),
            State::RawtextLessThan => self.rawtext_less_than_state(input),
            State::RawtextEndTagOpen => self.rawtext_end_tag_open_state(input),
            State::RawtextEndTagName => self.rawtext_end_tag_name_state(input),
            State::ScriptDataLessThan => self.script_data_less_than_state(input),
            State::ScriptDataEndTagOpen => self.script_data_end_tag_open_state(input),
            State::ScriptDataEndTagName => self.script_data_end_tag_name_state(input),
            State::ScriptDataEscapeStart => self.script_data_escape_start_state(input),
            State::ScriptDataEscapeStartDash => self.script_data_escape_start_dash_state(input),
            State::ScriptDataEscaped => self.script_data_escaped_state(input),
            State::ScriptDataEscapedDash => self.script_data_escaped_dash_state(input),
            State::ScriptDataEscapedDashDash => self.script_data_escaped_dash_dash_state(input),
            State::ScriptDataEscapedLessThan => self.script_data_escaped_less_than_state(input),
            State::ScriptDataEscapedEndTagOpen => {
                self.script_data_escaped_end_tag_open_state(input)
            }
            State::ScriptDataEscapedEndTagName => {
                self.script_data_escaped_end_tag_name_state(input)
            }
            State::ScriptDataDoubleEscapeStart => self.script_data_double_escape_start_state(input),
            State::ScriptDataDoubleEscaped => self.script_data_double_escaped_state(input),
            State::ScriptDataDoubleEscapedDash => self.script_data_double_escaped_dash_state(input),
            State::ScriptDataDoubleEscapedDashDash => {
                self.script_data_double_escaped_dash_dash_state(input)
            }
            State::ScriptDataDoubleEscapedLessThan => {
                self.script_data_double_escaped_less_than_state(input)
            }
            State::ScriptDataDoubleEscapeEnd => self.script_data_double_escape_end_state(input),
            State::BeforeAttributeName => self.before_attribute_name_state(input),
            State::AttributeName => self.attribute_name_state(input),
            State::AfterAttributeName => self.after_attribute_name_state(input),
            State::BeforeAttributeValue => self.before_attribute_value_state(input),
            State::AttributeValueDoubleQuoted => self.attribute_value_double_quoted_state(input),
            State::AttributeValueSingleQuoted => self.attribute_value_single_quoted_state(input),
            State::AttributeValueUnquoted => self.attribute_value_unquoted_state(input),
            State::AfterAttributeValueQuoted => self.after_attribute_value_quoted_state(input),
            State::SelfClosingStartTag => self.self_closing_start_tag_state(input),
            State::BogusComment => self.bogus_comment_state(input),
            State::MarkupDeclarationOpen => self.markup_declaration_open_state(input),
            State::CommentStart => self.comment_start_state(input),
            State::CommentStartDash => self.comment_start_dash_state(input),
            State::Comment => self.comment_state(input),
            State::CommentLessThan => self.comment_less_than_state(input),
            State::CommentLessThanBang => self.comment_less_than_bang_state(input),
            State::CommentLessThanBangDash => self.comment_less_than_bang_dash_state(input),
            State::CommentLessThanBangDashDash => {
                self.comment_less_than_bang_dash_dash_state(input)
            }
            State::CommentEndDash => self.comment_end_dash_state(input),
            State::CommentEnd => self.comment_end_state(input),
            State::CommentEndBang => self.comment_end_bang_state(input),
            State::Doctype => self.doctype_state(input),
            State::BeforeDoctypeName => self.before_doctype_name_state(input),
            State::DoctypeName => self.doctype_name_state(input),
            State::AfterDoctypeName => self.after_doctype_name_state(input),
            State::AfterDoctypePublicKeyword => self.after_doctype_public_keyword_state(input),
            State::BeforeDoctypePublicIdentifier => {
                self.before_doctype_public_identifier_state(input)
            }
            State::DoctypePublicIdentifierDoubleQuoted
            | State::DoctypePublicIdentifierSingleQuoted => {
                self.doctype_public_identifier_quoted_state(input)
            }
            State::AfterDoctypePublicIdentifier => {
                self.after_doctype_public_identifier_state(input)
            }
            State::BetweenDoctypePublicAndSystemIdentifiers => {
                self.between_doctype_public_and_system_identifiers_state(input)
            }
            State::AfterDoctypeSystemKeyword => self.after_doctype_system_keyword_state(input),
            State::BeforeDoctypeSystemIdentifier => {
                self.before_doctype_system_identifier_state(input)
            }
            State::DoctypeSystemIdentifierDoubleQuoted
            | State::DoctypeSystemIdentifierSingleQuoted => {
                self.doctype_system_identifier_quoted_state(input)
            }
            State::AfterDoctypeSystemIdentifier => {
                self.after_doctype_system_identifier_state(input)
            }
            State::BogusDoctype => self.bogus_doctype_state(input),
            State::CdataSection => self.cdata_section_state(input),
            State::CdataSectionBracket => self.cdata_section_bracket_state(input),
            State::CdataSectionEnd => self.cdata_section_end_state(input),
            State::ProcessingInstructionOpen => self.processing_instruction_open_state(input),
            State::ProcessingInstructionTarget => self.processing_instruction_target_state(input),
            State::AfterProcessingInstructionTarget => {
                self.after_processing_instruction_target_state(input)
            }
            State::ProcessingInstructionData => self.processing_instruction_data_state(input),
            State::ProcessingInstructionQuestionable => {
                self.processing_instruction_questionable_state(input)
            }
            State::CharacterReference => self.character_reference_state(input),
            State::NamedCharacterReference => self.named_character_reference_step(),
            State::AmbiguousAmpersand => self.ambiguous_ampersand_state(input),
            State::NumericCharacterReference => self.numeric_character_reference_state(input),
            State::HexadecimalCharacterReferenceStart => {
                self.hexadecimal_character_reference_start_state(input)
            }
            State::HexadecimalCharacterReference => {
                self.hexadecimal_character_reference_state(input)
            }
            State::DecimalCharacterReference => self.decimal_character_reference_state(input),
            State::NumericCharacterReferenceEnd => self.numeric_character_reference_end_state(),
        }
    }
}
