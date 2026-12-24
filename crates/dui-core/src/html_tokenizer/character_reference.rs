//! Named and numeric character references (HTML Standard §13.5).

use super::{HtmlTokenizer, HtmlTokenizerState, InputChar};
use crate::html_entities::NAMED_ENTITIES;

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

pub(super) fn is_noncharacter(code: u32) -> bool {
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

impl HtmlTokenizer {
    pub(super) fn begin_character_reference(
        &mut self,
        return_state: HtmlTokenizerState,
        input: InputChar,
    ) {
        self.return_state = return_state;
        self.state = HtmlTokenizerState::CharacterReference;
        self.temporary_buffer.clear();
        self.temporary_buffer.push('&');
        self.temporary_start = input.start;
        self.temporary_end = input.end;
    }

    pub(super) fn character_reference_in_attribute(&self) -> bool {
        matches!(
            self.return_state,
            HtmlTokenizerState::AttributeValueDoubleQuoted
                | HtmlTokenizerState::AttributeValueSingleQuoted
                | HtmlTokenizerState::AttributeValueUnquoted
        )
    }

    pub(super) fn flush_character_reference(&mut self) {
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

    pub(super) fn finish_numeric_character_reference(&mut self) {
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

    pub(super) fn add_numeric_digit(&mut self, digit: u32) {
        self.character_reference_code = self
            .character_reference_code
            .saturating_mul(10)
            .saturating_add(digit)
            .min(0x11_0000);
    }

    pub(super) fn add_hex_digit(&mut self, digit: u32) {
        self.character_reference_code = self
            .character_reference_code
            .saturating_mul(16)
            .saturating_add(digit)
            .min(0x11_0000);
    }

    pub(super) fn named_character_reference_step(&mut self) {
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

    pub(super) fn character_reference_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn ambiguous_ampersand_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn numeric_character_reference_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn hexadecimal_character_reference_start_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn hexadecimal_character_reference_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn decimal_character_reference_state(&mut self, input: InputChar) {
        let ch = input.ch;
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

    pub(super) fn numeric_character_reference_end_state(&mut self) {
        self.finish_numeric_character_reference();
        self.state = self.return_state;
    }
}
