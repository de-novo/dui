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
    let bytes: Vec<char> = text.chars().collect();
    let mut pos = 0usize;
    let out = tokenize_block(&bytes, &mut pos, None)?;
    if pos != bytes.len() {
        return None;
    }
    Some(out)
}

fn tokenize_block(chars: &[char], pos: &mut usize, close: Option<char>) -> Option<Vec<Cv>> {
    let mut out = Vec::new();
    while *pos < chars.len() {
        let c = chars[*pos];
        if c.is_whitespace() {
            *pos += 1;
            continue;
        }
        if c == '/' && chars.get(*pos + 1) == Some(&'*') {
            let mut end = *pos + 2;
            while end + 1 < chars.len() && !(chars[end] == '*' && chars[end + 1] == '/') {
                end += 1;
            }
            if end + 1 >= chars.len() {
                return None;
            }
            *pos = end + 2;
            continue;
        }
        if let Some(close) = close
            && c == close
        {
            *pos += 1;
            return Some(out);
        }
        if matches!(c, ')' | ']' | '}') {
            return None;
        }
        if matches!(c, '(' | '[' | '{') {
            let matching = match c {
                '(' => ')',
                '[' => ']',
                _ => '}',
            };
            // Value grammars operate on tokens: bracketed spans such as grid line names
            // and calc parentheses appear as literal tokens in spec grammars, so blocks
            // are flattened into their delimiters and inner tokens rather than kept as
            // one opaque component value.
            out.push(Cv::Delim(c));
            *pos += 1;
            let inner = tokenize_block(chars, pos, Some(matching))?;
            out.extend(inner);
            out.push(Cv::Delim(matching));
            continue;
        }
        if c == ',' {
            out.push(Cv::Delim(','));
            *pos += 1;
            continue;
        }
        if c == '"' || c == '\'' {
            *pos += 1;
            let start = *pos;
            let mut closed = false;
            while *pos < chars.len() {
                let ch = chars[*pos];
                if ch == '\\' {
                    return None;
                }
                if ch == c {
                    closed = true;
                    *pos += 1;
                    break;
                }
                if ch == '\n' {
                    return None;
                }
                *pos += 1;
            }
            if !closed {
                return None;
            }
            out.push(Cv::Str(chars[start..*pos - 1].iter().collect()));
            continue;
        }
        if c == '#' {
            *pos += 1;
            let start = *pos;
            while *pos < chars.len() && is_ident_char(chars[*pos]) {
                *pos += 1;
            }
            if *pos == start {
                out.push(Cv::Delim('#'));
            } else {
                out.push(Cv::Hash(chars[start..*pos].iter().collect()));
            }
            continue;
        }
        if c == '\\' {
            return None;
        }
        if let Some((number_end, value, integer)) = scan_number(chars, *pos) {
            let after = number_end;
            if chars.get(after) == Some(&'%') {
                *pos = after + 1;
                out.push(Cv::Percentage(value));
                continue;
            }
            // An identifier straight after the number makes a dimension. A leading
            // escape or non-ASCII edge case is left unknown rather than guessed.
            if let Some(&first) = chars.get(after) {
                let unit_start = if first == '-' {
                    chars
                        .get(after + 1)
                        .is_some_and(|second| is_ident_start(*second) || *second == '-')
                } else {
                    is_ident_start(first)
                };
                if unit_start {
                    let mut end = after;
                    while end < chars.len() && is_ident_char(chars[end]) {
                        end += 1;
                    }
                    if end == after {
                        return None;
                    }
                    let unit: String = chars[after..end].iter().collect();
                    *pos = end;
                    out.push(Cv::Dimension {
                        value,
                        integer,
                        unit: unit.to_ascii_lowercase(),
                    });
                    continue;
                }
                if first == '\\' {
                    return None;
                }
            }
            *pos = after;
            out.push(Cv::Number { value, integer });
            continue;
        }
        if is_ident_start(c)
            || (c == '-'
                && chars
                    .get(*pos + 1)
                    .is_some_and(|n| is_ident_start(*n) || *n == '-'))
        {
            let mut end = *pos;
            while end < chars.len() && is_ident_char(chars[end]) {
                end += 1;
            }
            let name: String = chars[*pos..end].iter().collect();
            if chars.get(end) == Some(&'(') {
                *pos = end + 1;
                if name.eq_ignore_ascii_case("url") {
                    // `url()` accepts an unquoted url-token whose content is not
                    // component values at all. The matcher treats a URL as one opaque
                    // component value either way, so scan to the closing parenthesis.
                    let mut depth = 1usize;
                    let mut closed = false;
                    while *pos < chars.len() {
                        match chars[*pos] {
                            '(' => depth += 1,
                            ')' => {
                                depth -= 1;
                                if depth == 0 {
                                    closed = true;
                                    *pos += 1;
                                    break;
                                }
                            }
                            '\\' => return None,
                            _ => {}
                        }
                        *pos += 1;
                    }
                    if !closed {
                        return None;
                    }
                    out.push(Cv::Url);
                    continue;
                }
                let inner = tokenize_block(chars, pos, Some(')'))?;
                out.push(Cv::Function { name, args: inner });
                continue;
            }
            *pos = end;
            out.push(Cv::Ident(name));
            continue;
        }
        out.push(Cv::Delim(c));
        *pos += 1;
    }
    if close.is_some() {
        return None;
    }
    Some(out)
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
