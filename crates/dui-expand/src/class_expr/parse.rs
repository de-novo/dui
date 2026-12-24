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

const OPERATORS: [&str; 12] = [
    "===", "!==", "&&", "||", "??", ">=", "<=", "+", ">", "<", "!", ".",
];

struct Lexer {
    chars: Vec<char>,
    at: usize,
    out: Vec<Tok>,
}

fn lex(text: &str) -> Option<Vec<Tok>> {
    let mut lexer = Lexer {
        chars: text.chars().collect(),
        at: 0,
        out: Vec::new(),
    };
    while let Some(c) = lexer.next() {
        if c.is_whitespace() {
            lexer.at += 1;
        } else {
            lexer.token(c)?;
        }
    }
    Some(lexer.out)
}

impl Lexer {
    fn next(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn take(&mut self) -> Option<char> {
        let c = self.next()?;
        self.at += 1;
        Some(c)
    }

    fn take_while(&mut self, accepts: impl Fn(char) -> bool) -> String {
        let start = self.at;
        while self.next().is_some_and(&accepts) {
            self.at += 1;
        }
        self.chars[start..self.at].iter().collect()
    }

    fn token(&mut self, c: char) -> Option<()> {
        if matches!(c, '"' | '\'' | '`') {
            self.at += 1;
            return self.string(c);
        }
        if c.is_ascii_digit() {
            let number = self.take_while(|c| c.is_ascii_digit() || c == '.');
            self.out.push(Tok::Num(number.parse().ok()?));
            return Some(());
        }
        if c.is_alphabetic() || matches!(c, '_' | '$') {
            let name = self.take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$'));
            self.out.push(Tok::Ident(name));
            return Some(());
        }
        let rest: String = self.chars[self.at..].iter().take(3).collect();
        if let Some(operator) = OPERATORS.iter().find(|op| rest.starts_with(**op)) {
            self.out.push(Tok::Op(operator));
            self.at += operator.len();
            return Some(());
        }
        self.out.push(match c {
            '(' => Tok::LP,
            ')' => Tok::RP,
            '[' => Tok::LB,
            ']' => Tok::RB,
            ',' => Tok::Comma,
            '?' => Tok::Question,
            ':' => Tok::Colon,
            _ => return None,
        });
        self.at += 1;
        Some(())
    }

    /// The rest of a string after its opening `quote`.
    fn string(&mut self, quote: char) -> Option<()> {
        let mut value = String::new();
        loop {
            match self.take()? {
                c if c == quote => break,
                '\\' => value.push(match self.take()? {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    'v' => '\u{b}',
                    '0' => '\0',
                    other => other,
                }),
                '$' if quote == '`' && self.next() == Some('{') => {
                    self.skip_interpolation();
                    break;
                }
                c => value.push(c),
            }
        }
        if !value.is_empty() || self.out.last() != Some(&Tok::Unknown) {
            self.out.push(Tok::Str(value));
        }
        Some(())
    }

    /// Interpolated templates are normally structured extractor data. One that appears inside
    /// an opaque concatenation is opaque up to its closing backtick.
    fn skip_interpolation(&mut self) {
        self.out.push(Tok::Unknown);
        let mut depth = 1usize;
        while depth > 0
            && let Some(c) = self.take()
        {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        while self.take().is_some_and(|c| c != '`') {}
    }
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
