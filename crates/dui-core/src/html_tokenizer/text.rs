//! Text content outside scripts: data, RCDATA, RAWTEXT, PLAINTEXT and CDATA sections.

use super::{HtmlTokenizer, HtmlTokenizerState, InputChar, is_html_whitespace};

impl HtmlTokenizer {
    pub(super) fn appropriate_end_tag(&self) -> bool {
        self.current_tag.as_ref().is_some_and(|tag| {
            tag.is_end
                && self
                    .last_start_tag
                    .as_deref()
                    .is_some_and(|last| last == tag.name)
        })
    }

    pub(super) fn emit_text_like_end_tag_buffer(&mut self, state: HtmlTokenizerState) {
        let buffered = std::mem::take(&mut self.temporary_buffer);
        let text = format!("</{buffered}");
        self.emit_text(text, self.markup_start, self.temporary_end);
        self.state = state;
    }

    pub(super) fn end_tag_name_step(
        &mut self,
        input: InputChar,
        content_state: HtmlTokenizerState,
    ) {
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

    pub(super) fn data_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn rcdata_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn rawtext_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn plaintext_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '\0' {
            self.error("unexpected-null-character", input.start);
            self.emit_replacement(input);
        } else {
            self.emit_char(ch, input);
        }
    }

    pub(super) fn rcdata_less_than_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn rcdata_end_tag_open_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn rcdata_end_tag_name_state(&mut self, input: InputChar) {
        self.end_tag_name_step(input, HtmlTokenizerState::Rcdata);
    }

    pub(super) fn rawtext_less_than_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn rawtext_end_tag_open_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn rawtext_end_tag_name_state(&mut self, input: InputChar) {
        self.end_tag_name_step(input, HtmlTokenizerState::Rawtext);
    }

    pub(super) fn cdata_section_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == ']' {
            self.state = HtmlTokenizerState::CdataSectionBracket;
        } else {
            self.emit_char(ch, input);
        }
    }

    pub(super) fn cdata_section_bracket_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == ']' {
            self.state = HtmlTokenizerState::CdataSectionEnd;
        } else {
            self.emit_literal("]", input.start, input.end);
            self.reconsume();
            self.state = HtmlTokenizerState::CdataSection;
        }
    }

    pub(super) fn cdata_section_end_state(&mut self, input: InputChar) {
        let ch = input.ch;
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
}
