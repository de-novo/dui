//! Processing instruction states.

use super::{
    HtmlTokenizer, HtmlTokenizerState, HtmlTokenizerToken, HtmlTokenizerTokenKind, InputChar,
    ProcessingInstructionBuild, is_html_whitespace,
};

impl HtmlTokenizer {
    pub(super) fn emit_processing_instruction(&mut self, end: usize) {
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

    pub(super) fn processing_instruction_open_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch.is_ascii_alphabetic() || ch == '_' {
            self.reconsume();
            self.state = HtmlTokenizerState::ProcessingInstructionTarget;
        } else {
            self.error(
                "invalid-first-character-of-processing-instruction-target",
                input.start,
            );
            self.current_comment = Some(format!("?{}", std::mem::take(&mut self.temporary_buffer)));
            self.reconsume();
            self.state = HtmlTokenizerState::BogusComment;
        }
    }

    pub(super) fn processing_instruction_target_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if is_html_whitespace(ch) || ch == '?' || ch == '>' {
            let target = std::mem::take(&mut self.temporary_buffer);
            if target.eq_ignore_ascii_case("xml") || target.eq_ignore_ascii_case("xml-stylesheet") {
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
            self.current_comment = Some(format!("?{}", std::mem::take(&mut self.temporary_buffer)));
            self.reconsume();
            self.state = HtmlTokenizerState::BogusComment;
        }
    }

    pub(super) fn after_processing_instruction_target_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if is_html_whitespace(ch) {
        } else {
            self.reconsume();
            self.state = HtmlTokenizerState::ProcessingInstructionData;
        }
    }

    pub(super) fn processing_instruction_data_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '?' {
            self.state = HtmlTokenizerState::ProcessingInstructionQuestionable;
        } else if ch == '>' {
            self.state = HtmlTokenizerState::Data;
            self.emit_processing_instruction(input.end);
        } else if let Some(pi) = &mut self.current_pi {
            pi.data.push(ch);
        }
    }

    pub(super) fn processing_instruction_questionable_state(&mut self, input: InputChar) {
        let ch = input.ch;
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
}
