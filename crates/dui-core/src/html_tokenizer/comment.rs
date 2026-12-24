//! Markup declarations and comments.

use super::{
    HtmlTokenizer, HtmlTokenizerState, HtmlTokenizerToken, HtmlTokenizerTokenKind, InputChar,
};

impl HtmlTokenizer {
    pub(super) fn emit_comment(&mut self, end: usize) {
        let data = self.current_comment.take().unwrap_or_default();
        self.queue.push_back(HtmlTokenizerToken {
            kind: HtmlTokenizerTokenKind::Comment(data),
            start: self.markup_start,
            end,
        });
    }

    pub(super) fn bogus_comment_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn markup_declaration_open_state(&mut self, input: InputChar) {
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

    pub(super) fn comment_start_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn comment_start_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn comment_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn comment_less_than_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn comment_less_than_bang_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '-' {
            self.state = HtmlTokenizerState::CommentLessThanBangDash;
        } else {
            self.reconsume();
            self.state = HtmlTokenizerState::Comment;
        }
    }

    pub(super) fn comment_less_than_bang_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '-' {
            self.state = HtmlTokenizerState::CommentLessThanBangDashDash;
        } else {
            self.reconsume();
            self.state = HtmlTokenizerState::CommentEndDash;
        }
    }

    pub(super) fn comment_less_than_bang_dash_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '>' {
            self.reconsume();
            self.state = HtmlTokenizerState::CommentEnd;
        } else {
            self.error("nested-comment", input.start);
            self.reconsume();
            self.state = HtmlTokenizerState::CommentEnd;
        }
    }

    pub(super) fn comment_end_dash_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn comment_end_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn comment_end_bang_state(&mut self, input: InputChar) {
        let ch = input.ch;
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
}
