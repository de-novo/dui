//! What each state does when the input ends.

use super::{HtmlTokenizer, HtmlTokenizerState};

impl HtmlTokenizer {
    pub(super) fn step_eof(&mut self) {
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
