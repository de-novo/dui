//! The number and separator tokens SVG path data and transform attributes share
//! (SVG 2 §9.3.9, CSS Transforms 1 §8.1).

pub(crate) struct SvgNumbers<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> SvgNumbers<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            at: 0,
        }
    }

    pub(crate) fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    pub(crate) fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        if found {
            self.at += 1;
        }
        found
    }

    pub(crate) fn skip_whitespace(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    /// The ASCII letters at the cursor. Empty when there are none.
    pub(crate) fn letters(&mut self) -> &'a [u8] {
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_alphabetic()) {
            self.at += 1;
        }
        self.bytes.get(start..self.at).unwrap_or_default()
    }

    /// One number at the cursor: sign, digits, fraction and exponent. A dot needs a digit
    /// after it, and a new number may start at a sign or at a second dot.
    pub(crate) fn number(&mut self) -> Option<f64> {
        let start = self.at;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.at += 1;
        }
        let whole = self.digits();
        if self.eat(b'.') {
            if !self.digits() {
                return None;
            }
        } else if !whole {
            return None;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            let mark = self.at;
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if !self.digits() {
                self.at = mark;
            }
        }
        std::str::from_utf8(self.bytes.get(start..self.at)?)
            .ok()?
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
    }

    fn digits(&mut self) -> bool {
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at += 1;
        }
        self.at > start
    }

    /// Whitespace with at most one comma in it. Returns whether there was a comma.
    pub(crate) fn separator(&mut self) -> bool {
        self.skip_whitespace();
        let comma = self.eat(b',');
        if comma {
            self.skip_whitespace();
        }
        comma
    }
}
