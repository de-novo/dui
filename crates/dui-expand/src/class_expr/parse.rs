//! Parses the source text of a class expression.

use serde_json::Value;

#[derive(Clone, Debug)]
pub(super) enum PExpr {
    Literal(Value),
    Dynamic(String),
    Array(Vec<PExpr>),
    Join(Vec<PExpr>, String),
    Unary(String, Box<PExpr>),
    Binary(String, Box<PExpr>, Box<PExpr>),
    Conditional(Box<PExpr>, Box<PExpr>, Box<PExpr>),
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Str(String),
    Num(f64),
    Ident(String),
    Op(&'static str),
    LP,
    RP,
    LB,
    RB,
    Comma,
    Question,
    Colon,
    Unknown,
}

fn lex(text: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0usize;
    let mut out = Vec::new();
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
            continue;
        }
        if c == '"' || c == '\'' || c == '`' {
            let quote = c;
            at += 1;
            let mut value = String::new();
            loop {
                if at >= chars.len() {
                    return None;
                }
                let ch = chars[at];
                at += 1;
                if ch == quote {
                    break;
                }
                if ch == '\\' {
                    if at >= chars.len() {
                        return None;
                    }
                    let escaped = chars[at];
                    at += 1;
                    value.push(match escaped {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        'b' => '\u{8}',
                        'f' => '\u{c}',
                        'v' => '\u{b}',
                        '0' => '\0',
                        other => other,
                    });
                } else {
                    if quote == '`' && ch == '$' && at < chars.len() && chars[at] == '{' {
                        // Interpolated templates are normally structured extractor data.
                        // Treat one appearing inside an opaque concatenation as opaque.
                        out.push(Tok::Unknown);
                        let mut depth = 1usize;
                        while at < chars.len() && depth > 0 {
                            if chars[at] == '{' {
                                depth += 1;
                            }
                            if chars[at] == '}' {
                                depth -= 1;
                            }
                            at += 1;
                        }
                        // Skip to the closing backtick conservatively.
                        while at < chars.len() && chars[at] != '`' {
                            at += 1;
                        }
                        if at < chars.len() {
                            at += 1;
                        }
                        break;
                    }
                    value.push(ch);
                }
            }
            if !matches!(out.last(), Some(Tok::Unknown)) || !value.is_empty() {
                if value.is_empty() && matches!(out.last(), Some(Tok::Unknown)) {
                } else {
                    out.push(Tok::Str(value));
                }
            }
            continue;
        }
        if c.is_ascii_digit() {
            let start = at;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            let text: String = chars[start..at].iter().collect();
            out.push(Tok::Num(text.parse().ok()?));
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '$' {
            let start = at;
            while at < chars.len()
                && (chars[at].is_alphanumeric() || matches!(chars[at], '_' | '$'))
            {
                at += 1;
            }
            out.push(Tok::Ident(chars[start..at].iter().collect()));
            continue;
        }
        let rest: String = chars[at..].iter().take(3).collect();
        let mut matched = None;
        for op in [
            "===", "!==", "&&", "||", "??", ">=", "<=", "+", ">", "<", "!", ".",
        ] {
            if rest.starts_with(op) {
                matched = Some(op);
                break;
            }
        }
        if let Some(op) = matched {
            out.push(Tok::Op(op));
            at += op.chars().count();
            continue;
        }
        match c {
            '(' => out.push(Tok::LP),
            ')' => out.push(Tok::RP),
            '[' => out.push(Tok::LB),
            ']' => out.push(Tok::RB),
            ',' => out.push(Tok::Comma),
            '?' => out.push(Tok::Question),
            ':' => out.push(Tok::Colon),
            _ => return None,
        }
        at += 1;
    }
    Some(out)
}

struct Parser {
    tokens: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at)
    }
    fn take(&mut self) -> Option<Tok> {
        let token = self.tokens.get(self.at).cloned();
        if token.is_some() {
            self.at += 1;
        }
        token
    }
    fn op(&mut self, op: &'static str) -> bool {
        if self.peek() == Some(&Tok::Op(op)) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn parse(&mut self) -> Option<PExpr> {
        let out = self.ternary(0)?;
        (self.at == self.tokens.len()).then_some(out)
    }
    fn ternary(&mut self, depth: usize) -> Option<PExpr> {
        if depth > 32 {
            return None;
        }
        let condition = self.binary(1, depth + 1)?;
        if self.peek() == Some(&Tok::Question) {
            self.at += 1;
            let yes = self.ternary(depth + 1)?;
            if self.take() != Some(Tok::Colon) {
                return None;
            }
            let no = self.ternary(depth + 1)?;
            return Some(PExpr::Conditional(
                Box::new(condition),
                Box::new(yes),
                Box::new(no),
            ));
        }
        Some(condition)
    }
    fn binary(&mut self, min: u8, depth: usize) -> Option<PExpr> {
        if depth > 32 {
            return None;
        }
        let mut left = self.unary(depth + 1)?;
        while let Some(Tok::Op(op)) = self.peek() {
            let precedence = match *op {
                "||" | "??" => 1,
                "&&" => 2,
                "===" | "!==" => 3,
                ">" | ">=" | "<" | "<=" => 4,
                "+" => 5,
                _ => break,
            };
            if precedence < min {
                break;
            }
            let op = (*op).to_owned();
            self.at += 1;
            let right = self.binary(precedence + 1, depth + 1)?;
            left = PExpr::Binary(op, Box::new(left), Box::new(right));
        }
        Some(left)
    }
    fn unary(&mut self, depth: usize) -> Option<PExpr> {
        if self.op("!") {
            return Some(PExpr::Unary("!".into(), Box::new(self.unary(depth + 1)?)));
        }
        self.primary(depth + 1)
    }
    fn primary(&mut self, depth: usize) -> Option<PExpr> {
        if depth > 32 {
            return None;
        }
        let mut out = match self.take()? {
            Tok::Str(value) => PExpr::Literal(Value::String(value)),
            Tok::Num(value) => PExpr::Literal(Value::Number(serde_json::Number::from_f64(value)?)),
            Tok::Ident(name) if name == "true" => PExpr::Literal(Value::Bool(true)),
            Tok::Ident(name) if name == "false" => PExpr::Literal(Value::Bool(false)),
            Tok::Ident(name) if name == "null" => PExpr::Literal(Value::Null),
            Tok::Ident(name) if name == "undefined" => PExpr::Literal(Value::Null),
            Tok::Ident(name) => PExpr::Dynamic(name),
            Tok::Unknown => PExpr::Unknown,
            Tok::LP => {
                let inner = self.ternary(depth + 1)?;
                if self.take() != Some(Tok::RP) {
                    return None;
                }
                inner
            }
            Tok::LB => {
                let mut items = Vec::new();
                if self.peek() != Some(&Tok::RB) {
                    loop {
                        items.push(self.ternary(depth + 1)?);
                        if self.take() != Some(Tok::Comma) {
                            break;
                        }
                    }
                    self.at = self.at.saturating_sub(1);
                }
                if self.take() != Some(Tok::RB) {
                    return None;
                }
                PExpr::Array(items)
            }
            _ => return None,
        };
        // Recognize exactly `<array>.join("literal")`. Other calls/member reads are opaque.
        while self.op(".") {
            let Some(Tok::Ident(member)) = self.take() else {
                return None;
            };
            if self.peek() == Some(&Tok::LP) {
                self.at += 1;
                if member == "join" {
                    let mut args = Vec::new();
                    if self.peek() != Some(&Tok::RP) {
                        loop {
                            args.push(self.ternary(depth + 1)?);
                            if self.take() != Some(Tok::Comma) {
                                break;
                            }
                        }
                        self.at = self.at.saturating_sub(1);
                    }
                    if self.take() != Some(Tok::RP) {
                        return None;
                    }
                    if let (PExpr::Array(items), [PExpr::Literal(Value::String(separator))]) =
                        (out.clone(), args.as_slice())
                    {
                        out = PExpr::Join(items, separator.clone());
                    } else {
                        out = PExpr::Unknown;
                    }
                } else {
                    // Parse and discard balanced arguments approximately; unsupported calls stay opaque.
                    let mut nested = 0usize;
                    while let Some(token) = self.take() {
                        match token {
                            Tok::LP => nested += 1,
                            Tok::RP if nested == 0 => break,
                            Tok::RP => nested -= 1,
                            _ => {}
                        }
                    }
                    out = PExpr::Unknown;
                }
            } else if let PExpr::Dynamic(name) = out {
                out = PExpr::Dynamic(format!("{name}.{member}"));
            } else {
                out = PExpr::Unknown;
            }
        }
        Some(out)
    }
}

pub(super) fn parse_finite(text: &str) -> Option<PExpr> {
    if text.len() > 4_096 {
        return None;
    }
    let tokens = lex(text)?;
    let mut parser = Parser { tokens, at: 0 };
    parser.parse()
}
