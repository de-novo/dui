//! Script data states, including the escaped comment-like forms.

use super::{HtmlTokenizer, HtmlTokenizerState, InputChar, is_html_whitespace};

impl HtmlTokenizer {
    pub(super) fn script_data_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_less_than_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_end_tag_open_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_end_tag_name_state(&mut self, input: InputChar) {
        self.end_tag_name_step(input, HtmlTokenizerState::ScriptData);
    }

    pub(super) fn script_data_escape_start_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '-' {
            self.state = HtmlTokenizerState::ScriptDataEscapeStartDash;
            self.emit_char(ch, input);
        } else {
            self.reconsume();
            self.state = HtmlTokenizerState::ScriptData;
        }
    }

    pub(super) fn script_data_escape_start_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '-' {
            self.state = HtmlTokenizerState::ScriptDataEscapedDashDash;
            self.emit_char(ch, input);
        } else {
            self.reconsume();
            self.state = HtmlTokenizerState::ScriptData;
        }
    }

    pub(super) fn script_data_escaped_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_escaped_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_escaped_dash_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_escaped_less_than_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_escaped_end_tag_open_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_escaped_end_tag_name_state(&mut self, input: InputChar) {
        self.end_tag_name_step(input, HtmlTokenizerState::ScriptDataEscaped);
    }

    pub(super) fn script_data_double_escape_start_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_double_escaped_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_double_escaped_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_double_escaped_dash_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn script_data_double_escaped_less_than_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '/' {
            self.temporary_buffer.clear();
            self.state = HtmlTokenizerState::ScriptDataDoubleEscapeEnd;
            self.emit_char(ch, input);
        } else {
            self.reconsume();
            self.state = HtmlTokenizerState::ScriptDataDoubleEscaped;
        }
    }

    pub(super) fn script_data_double_escape_end_state(&mut self, input: InputChar) {
        let ch = input.ch;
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
}
