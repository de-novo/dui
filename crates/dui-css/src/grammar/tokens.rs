//! CSS Syntax 3 component values of a declaration value.

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Cv {
    Ident(String),
    Function {
        name: String,
        args: Vec<Cv>,
    },
    Number {
        value: f64,
        integer: bool,
    },
    Percentage(f64),
    Dimension {
        value: f64,
        integer: bool,
        unit: String,
    },
    Str(String),
    Hash(String),
    Url,
    Delim(char),
}

pub(super) fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || !c.is_ascii()
}

pub(super) fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii()
}

/// Tokenize a declaration value into CSS Syntax 3 component values. Whitespace only
/// separates. Returns None when the text uses escapes, bad strings or unbalanced
/// blocks, none of which this matcher reasons about; callers treat that as unknown.
pub(super) fn tokenize_value(text: &str) -> Option<Vec<Cv>> {
    let chars: Vec<char> = text.chars().collect();
    Tokenizer {
        chars: &chars,
        pos: 0,
    }
    .block(None)
}

struct Tokenizer<'a> {
    chars: &'a [char],
    pos: usize,
}

impl Tokenizer<'_> {
    fn next(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    /// The component values up to `close`, or to the end of the text without one.
    fn block(&mut self, close: Option<char>) -> Option<Vec<Cv>> {
        let mut out = Vec::new();
        while let Some(c) = self.next() {
            if c.is_whitespace() {
                self.pos += 1;
            } else if c == '/' && self.chars.get(self.pos + 1) == Some(&'*') {
                self.skip_comment()?;
            } else if close == Some(c) {
                self.pos += 1;
                return Some(out);
            } else {
                self.component(c, &mut out)?;
            }
        }
        close.is_none().then_some(out)
    }

    fn component(&mut self, c: char, out: &mut Vec<Cv>) -> Option<()> {
        match c {
            ')' | ']' | '}' | '\\' => return None,
            '(' => self.bracketed(c, ')', out)?,
            '[' => self.bracketed(c, ']', out)?,
            '{' => self.bracketed(c, '}', out)?,
            '"' | '\'' => out.push(self.string(c)?),
            '#' => {
                self.pos += 1;
                let name = self.name();
                out.push(if name.is_empty() {
                    Cv::Delim('#')
                } else {
                    Cv::Hash(name)
                });
            }
            _ => {
                if let Some((end, value, integer)) = scan_number(self.chars, self.pos) {
                    self.pos = end;
                    out.push(self.numeric(value, integer)?);
                } else if self.starts_ident() {
                    out.push(self.ident_like()?);
                } else {
                    out.push(Cv::Delim(c));
                    self.pos += 1;
                }
            }
        }
        Some(())
    }

    fn skip_comment(&mut self) -> Option<()> {
        let body = self.pos + 2;
        let end = self.chars[body..]
            .windows(2)
            .position(|pair| pair == ['*', '/'])?;
        self.pos = body + end + 2;
        Some(())
    }

    /// Value grammars operate on tokens: bracketed spans such as grid line names and calc
    /// parentheses appear as literal tokens in spec grammars, so blocks are flattened into
    /// their delimiters and inner tokens rather than kept as one opaque component value.
    fn bracketed(&mut self, open: char, close: char, out: &mut Vec<Cv>) -> Option<()> {
        self.pos += 1;
        out.push(Cv::Delim(open));
        out.extend(self.block(Some(close))?);
        out.push(Cv::Delim(close));
        Some(())
    }

    fn string(&mut self, quote: char) -> Option<Cv> {
        self.pos += 1;
        let start = self.pos;
        loop {
            match self.next()? {
                '\\' | '\n' => return None,
                c if c == quote => break,
                _ => self.pos += 1,
            }
        }
        let text = self.chars[start..self.pos].iter().collect();
        self.pos += 1;
        Some(Cv::Str(text))
    }

    fn starts_ident(&self) -> bool {
        self.next().is_some_and(|c| {
            is_ident_start(c)
                || c == '-'
                    && self
                        .chars
                        .get(self.pos + 1)
                        .is_some_and(|second| is_ident_start(*second) || *second == '-')
        })
    }

    /// The identifier characters here; empty when there are none.
    fn name(&mut self) -> String {
        let start = self.pos;
        while self.next().is_some_and(is_ident_char) {
            self.pos += 1;
        }
        self.chars[start..self.pos].iter().collect()
    }

    /// The token of a number whose digits are already read. An identifier straight after it
    /// makes a dimension; a leading escape is left unknown rather than guessed.
    fn numeric(&mut self, value: f64, integer: bool) -> Option<Cv> {
        if self.next() == Some('%') {
            self.pos += 1;
            return Some(Cv::Percentage(value));
        }
        if self.starts_ident() {
            return Some(Cv::Dimension {
                value,
                integer,
                unit: self.name().to_ascii_lowercase(),
            });
        }
        (self.next() != Some('\\')).then_some(Cv::Number { value, integer })
    }

    fn ident_like(&mut self) -> Option<Cv> {
        let name = self.name();
        if self.next() != Some('(') {
            return Some(Cv::Ident(name));
        }
        self.pos += 1;
        if name.eq_ignore_ascii_case("url") {
            self.skip_url_body()?;
            return Some(Cv::Url);
        }
        let args = self.block(Some(')'))?;
        Some(Cv::Function { name, args })
    }

    /// `url()` accepts an unquoted url-token whose content is not component values at all.
    /// The matcher treats a URL as one opaque component value either way, so this scans to
    /// the closing parenthesis.
    fn skip_url_body(&mut self) -> Option<()> {
        let mut depth = 1usize;
        while depth > 0 {
            match self.next()? {
                '(' => depth += 1,
                ')' => depth -= 1,
                '\\' => return None,
                _ => {}
            }
            self.pos += 1;
        }
        Some(())
    }
}

/// Scan a CSS number token starting at `start`: an optional sign, digits with an
/// optional fraction, or a leading-dot fraction, plus an optional exponent. Returns
/// the end position, the numeric value and whether the token is an integer.
fn scan_number(chars: &[char], start: usize) -> Option<(usize, f64, bool)> {
    let mut pos = start;
    if matches!(chars.get(pos), Some('+') | Some('-')) {
        pos += 1;
    }
    let digits_start = pos;
    while pos < chars.len() && chars[pos].is_ascii_digit() {
        pos += 1;
    }
    let mut integer = true;
    let mut digits = pos - digits_start;
    if chars.get(pos) == Some(&'.') && chars.get(pos + 1).is_some_and(|c| c.is_ascii_digit()) {
        integer = false;
        pos += 1;
        let fraction_start = pos;
        while pos < chars.len() && chars[pos].is_ascii_digit() {
            pos += 1;
        }
        digits += pos - fraction_start;
    }
    if digits == 0 {
        return None;
    }
    if matches!(chars.get(pos), Some('e') | Some('E')) {
        let mut exp = pos + 1;
        if matches!(chars.get(exp), Some('+') | Some('-')) {
            exp += 1;
        }
        let exp_digits = exp;
        while exp < chars.len() && chars[exp].is_ascii_digit() {
            exp += 1;
        }
        if exp > exp_digits {
            integer = false;
            pos = exp;
        }
    }
    let text: String = chars[start..pos].iter().collect();
    let value: f64 = text.parse().ok()?;
    Some((pos, value, integer && value.fract() == 0.0))
}

pub(super) fn contains_var_like(tokens: &[Cv]) -> bool {
    tokens.iter().any(|token| match token {
        Cv::Function { name, args } => {
            matches!(name.to_ascii_lowercase().as_str(), "var" | "env" | "attr")
                || contains_var_like(args)
        }
        _ => false,
    })
}

/// Whether the value contains an identifier or function name in the vendor-extension
/// namespace. Standard grammars cannot disprove vendor extensions: engines may accept
/// them even when no standard production names them, so an otherwise failing match is
/// unknown rather than invalid. Custom properties and dashed idents (`--*`) are author
/// names, not vendor extensions.
pub(super) fn contains_vendor_prefixed_ident(tokens: &[Cv]) -> bool {
    fn prefixed(text: &str) -> bool {
        text.len() > 1 && text.starts_with('-') && !text.starts_with("--")
    }
    tokens.iter().any(|token| match token {
        Cv::Ident(text) => prefixed(text),
        Cv::Function { name, args } => prefixed(name) || contains_vendor_prefixed_ident(args),
        _ => false,
    })
}

pub(super) fn css_wide_keyword_only(tokens: &[Cv]) -> bool {
    matches!(
        tokens,
        [Cv::Ident(text)]
            if matches!(
                text.to_ascii_lowercase().as_str(),
                "initial" | "inherit" | "unset" | "revert" | "revert-layer"
            )
    )
}
