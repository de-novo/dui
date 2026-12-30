//! Divides the characters of a block into tokens, between which lines can break.

use super::{
    atomic_token::{atomic_box_of, atomic_token},
    items::{INLINE_EDGE_CLOSE, InlineChar, InlineItem, InlineToken},
    tokens::measured_token,
    white_space::wrapping_space,
};
use crate::{
    engine::{atomic_inline::known::KnownLayouts, static_position, text_rules},
    measure::TextMeasurer,
};

/// Tokens, each with its first character and the one after its last.
#[derive(Default)]
pub(super) struct Tokens {
    pub(super) tokens: Vec<InlineToken>,
    pub(super) spans: Vec<(usize, usize)>,
}

struct Tokenizer<'a> {
    items: &'a mut [InlineItem],
    chars: &'a [InlineChar],
    measurer: &'a mut dyn TextMeasurer,
    known: &'a KnownLayouts,
    out: Tokens,
    word: Vec<InlineChar>,
    index: usize,
}

impl Tokenizer<'_> {
    fn end_word(&mut self) {
        if !self.word.is_empty() {
            let token = measured_token(self.items, &self.word, self.measurer, false);
            self.out.tokens.push(token);
            self.out
                .spans
                .push((self.index - self.word.len(), self.index));
            self.word.clear();
        }
    }

    /// Adds a token of the current character alone.
    fn single(&mut self, part: InlineChar, space: bool) -> &mut InlineToken {
        let token = measured_token(self.items, &[part], self.measurer, space);
        self.out.spans.push((self.index, self.index + 1));
        self.out.tokens.push_mut(token)
    }

    fn atomic(&mut self, item: usize) {
        self.end_word();
        let mut end = self.index + 1;
        while end < self.chars.len() && atomic_box_of(self.items, &self.chars[end]) == Some(item) {
            end += 1;
        }
        let chars = &self.chars[self.index..end];
        let token = atomic_token(self.items, item, chars, self.measurer, self.known);
        self.out.tokens.push(token);
        self.out.spans.push((self.index, end));
        self.index = end;
    }

    /// Adds a character to the word, which ends after it where a hyphen can follow.
    fn letter(&mut self, part: InlineChar) {
        let hyphen = part.hyphen_after.clone();
        let hyphen_style = part.style.clone();
        self.word.push(part);
        self.index += 1;
        if let Some(text) = hyphen {
            self.end_word();
            let width = self.measurer.measure(&text, &hyphen_style, None).width;
            if let Some(token) = self.out.tokens.last_mut() {
                token.hyphen = Some((text, width));
            }
        }
    }

    fn step(&mut self, breaks: &text_rules::Breaks) {
        let part = self.chars[self.index].clone();
        if let Some(item) = atomic_box_of(self.items, &part) {
            self.atomic(item);
            return;
        }
        // CSS Text 3 §4.1.3: with `break-spaces` a preserved space never hangs, and the
        // only break around it is after it. The first space after a word joins the word.
        if part.ch == ' ' && part.style.white_space == "break-spaces" && !self.word.is_empty() {
            self.word.push(part);
            self.index += 1;
            self.end_word();
            return;
        }
        if part.ch == static_position::PLACEHOLDER && part.edge.is_some() {
            // The place of an out-of-flow box never moves with the word around it.
            self.end_word();
            self.single(part, false);
        } else if part.ch == text_rules::BREAK_HERE && part.edge.is_some() {
            self.end_word();
        } else if part.edge.is_some()
            && part.ch == INLINE_EDGE_CLOSE
            && self.word.is_empty()
            && self
                .out
                .tokens
                .last()
                .is_some_and(|last| last.tail || last.space && !last.hard_break)
        {
            self.single(part, false).tail = true;
        } else if wrapping_space(part.ch) || matches!(part.ch, '\u{2028}' | '\u{2029}') {
            self.end_word();
            self.single(part, true);
        } else {
            if breaks.before(self.index) {
                self.end_word();
            }
            self.letter(part);
            return;
        }
        self.index += 1;
    }
}

pub(super) fn tokenize(
    items: &mut [InlineItem],
    chars: &[InlineChar],
    breaks: &text_rules::Breaks,
    measurer: &mut dyn TextMeasurer,
    known: &KnownLayouts,
) -> Tokens {
    let mut tokenizer = Tokenizer {
        items,
        chars,
        measurer,
        known,
        out: Tokens::default(),
        word: Vec::new(),
        index: 0,
    };
    while tokenizer.index < chars.len() {
        tokenizer.step(breaks);
    }
    tokenizer.end_word();
    tokenizer.out
}
