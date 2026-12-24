//! Tags and their attributes.

use super::{
    HtmlTokenizer, HtmlTokenizerAttribute, HtmlTokenizerState, HtmlTokenizerToken,
    HtmlTokenizerTokenKind, InputChar, TagBuild, is_html_whitespace,
};

impl HtmlTokenizer {
    pub(super) fn start_tag_token(&mut self, is_end: bool, start: usize) {
        self.current_tag = Some(TagBuild {
            name: String::new(),
            attrs: Vec::new(),
            self_closing: false,
            is_end,
            start,
        });
    }

    pub(super) fn append_tag_name(&mut self, ch: char) {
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

    pub(super) fn start_attribute(&mut self, initial_name: String) {
        if let Some(tag) = &mut self.current_tag {
            tag.attrs.push(HtmlTokenizerAttribute {
                name: initial_name,
                value: String::new(),
                has_value: false,
            });
        }
    }

    pub(super) fn append_attribute_name(&mut self, ch: char) {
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

    pub(super) fn mark_attribute_value_present(&mut self) {
        if let Some(tag) = &mut self.current_tag
            && let Some(attr) = tag.attrs.last_mut()
        {
            attr.has_value = true;
        }
    }

    pub(super) fn append_attribute_value(&mut self, text: &str) {
        if let Some(tag) = &mut self.current_tag
            && let Some(attr) = tag.attrs.last_mut()
        {
            attr.value.push_str(text);
        }
    }

    pub(super) fn emit_tag(&mut self, end: usize) {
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

    pub(super) fn tag_open_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn end_tag_open_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn tag_name_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn before_attribute_name_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn attribute_name_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn after_attribute_name_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn before_attribute_value_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn attribute_value_double_quoted_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '"' {
            self.state = HtmlTokenizerState::AfterAttributeValueQuoted;
        } else if ch == '&' {
            self.begin_character_reference(HtmlTokenizerState::AttributeValueDoubleQuoted, input);
        } else if ch == '\0' {
            self.error("unexpected-null-character", input.start);
            self.append_attribute_value("\u{fffd}");
        } else {
            self.append_attribute_value(&ch.to_string());
        }
    }

    pub(super) fn attribute_value_single_quoted_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if ch == '\'' {
            self.state = HtmlTokenizerState::AfterAttributeValueQuoted;
        } else if ch == '&' {
            self.begin_character_reference(HtmlTokenizerState::AttributeValueSingleQuoted, input);
        } else if ch == '\0' {
            self.error("unexpected-null-character", input.start);
            self.append_attribute_value("\u{fffd}");
        } else {
            self.append_attribute_value(&ch.to_string());
        }
    }

    pub(super) fn attribute_value_unquoted_state(&mut self, input: InputChar) {
        let ch = input.ch;
        if is_html_whitespace(ch) {
            self.state = HtmlTokenizerState::BeforeAttributeName;
        } else if ch == '&' {
            self.begin_character_reference(HtmlTokenizerState::AttributeValueUnquoted, input);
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

    pub(super) fn after_attribute_value_quoted_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn self_closing_start_tag_state(&mut self, input: InputChar) {
        let ch = input.ch;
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
}
