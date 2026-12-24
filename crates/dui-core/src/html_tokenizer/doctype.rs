//! DOCTYPE states.

use super::{
    DoctypeBuild, HtmlTokenizer, HtmlTokenizerState, HtmlTokenizerToken, HtmlTokenizerTokenKind,
    InputChar, is_html_whitespace,
};

impl HtmlTokenizer {
    pub(super) fn ensure_doctype(&mut self) -> &mut DoctypeBuild {
        self.current_doctype
            .get_or_insert_with(DoctypeBuild::default)
    }

    pub(super) fn emit_doctype(&mut self, end: usize) {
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

    pub(super) fn force_doctype_quirks(&mut self) {
        self.ensure_doctype().force_quirks = true;
    }

    pub(super) fn doctype_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn before_doctype_name_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn doctype_name_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn after_doctype_name_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn after_doctype_public_keyword_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn before_doctype_public_identifier_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn doctype_public_identifier_quoted_state(&mut self, input: InputChar) {
        let ch = input.ch;
        let quote = if self.state == HtmlTokenizerState::DoctypePublicIdentifierDoubleQuoted {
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

    pub(super) fn after_doctype_public_identifier_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn between_doctype_public_and_system_identifiers_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn after_doctype_system_keyword_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn before_doctype_system_identifier_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn doctype_system_identifier_quoted_state(&mut self, input: InputChar) {
        let ch = input.ch;
        let quote = if self.state == HtmlTokenizerState::DoctypeSystemIdentifierDoubleQuoted {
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

    pub(super) fn after_doctype_system_identifier_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn bogus_doctype_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '>' {
            self.state = HtmlTokenizerState::Data;
            self.emit_doctype(input.end);
        } else if ch == '\0' {
            self.error("unexpected-null-character", input.start);
        }
    }
}
