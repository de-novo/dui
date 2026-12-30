//! The value definition syntax of CSS Values 4 §2, parsed into a tree.

use super::tokens::{is_ident_char, is_ident_start};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub(super) enum Node {
    Keyword(String),
    Literal(char),
    /// A literal function form written inside a grammar (`name( ... )`). When the
    /// contents parse as a grammar they must match the function arguments; otherwise
    /// the token is accepted opaque, which is lenient.
    FuncToken {
        name: String,
        inner: Option<Rc<Node>>,
    },
    TypeRef {
        name: String,
        min: Option<f64>,
        max: Option<f64>,
    },
    Seq(Vec<Node>),
    All(Vec<Node>),
    AnyOrder(Vec<Node>),
    Alt(Vec<Node>),
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
        comma: bool,
    },
    NonEmpty(Box<Node>),
}

pub(super) struct GrammarScanner {
    chars: Vec<char>,
    pub(super) pos: usize,
}

impl GrammarScanner {
    pub(super) fn new(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    pub(super) fn peek(&mut self) -> Option<char> {
        self.skip_ws();
        self.chars.get(self.pos).copied()
    }

    pub(super) fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_str(&mut self, s: &str) -> bool {
        self.skip_ws();
        let chars: Vec<char> = s.chars().collect();
        if self.chars.len() - self.pos >= chars.len()
            && self.chars[self.pos..self.pos + chars.len()] == chars[..]
        {
            self.pos += chars.len();
            true
        } else {
            false
        }
    }

    /// Parse the whole definition as the loosest alternation.
    pub(super) fn parse(mut self) -> Option<Node> {
        let node = self.parse_alt()?;
        self.skip_ws();
        if self.pos != self.chars.len() {
            return None;
        }
        Some(node)
    }

    fn parse_alt(&mut self) -> Option<Node> {
        let mut parts = vec![self.parse_any_order()?];
        while self.peek() == Some('|') && !self.eat_str_check("||") {
            self.pos += 1;
            parts.push(self.parse_any_order()?);
        }
        Some(if parts.len() == 1 {
            parts.pop()?
        } else {
            Node::Alt(parts)
        })
    }

    fn eat_str_check(&mut self, s: &str) -> bool {
        let chars: Vec<char> = s.chars().collect();
        self.chars.len() - self.pos >= chars.len()
            && self.chars[self.pos..self.pos + chars.len()] == chars[..]
    }

    fn parse_any_order(&mut self) -> Option<Node> {
        let mut parts = vec![self.parse_all()?];
        while self.eat_str("||") {
            parts.push(self.parse_all()?);
        }
        Some(if parts.len() == 1 {
            parts.pop()?
        } else {
            Node::AnyOrder(parts)
        })
    }

    fn parse_all(&mut self) -> Option<Node> {
        let mut parts = vec![self.parse_seq()?];
        while self.eat_str("&&") {
            parts.push(self.parse_seq()?);
        }
        Some(if parts.len() == 1 {
            parts.pop()?
        } else {
            Node::All(parts)
        })
    }

    fn parse_seq(&mut self) -> Option<Node> {
        let mut parts = Vec::new();
        while let Some(term) = self.parse_term()? {
            parts.push(term);
        }
        if parts.is_empty() {
            return None;
        }
        Some(if parts.len() == 1 {
            parts.pop()?
        } else {
            Node::Seq(parts)
        })
    }

    /// One grammar term with its postfix multipliers, or None when no term starts here.
    /// The Option inside is only None at positions where a term cannot begin.
    fn parse_term(&mut self) -> Option<Option<Node>> {
        let Some(c) = self.peek() else {
            return Some(None);
        };
        let node = match c {
            '[' => {
                self.pos += 1;
                let inner = self.parse_alt()?;
                if !self.eat(']') {
                    return None;
                }
                inner
            }
            '<' => parse_type_ref(&self.enclosed('>')?)?,
            '\'' | '"' => literal_node(&self.enclosed(c)?),
            ',' | '/' | '(' | ')' => {
                self.pos += 1;
                Node::Literal(c)
            }
            c if is_ident_start(c) || c == '-' => self.parse_name()?,
            _ => return Some(None),
        };
        self.parse_multipliers(node).map(Some)
    }

    /// The text between the character here and the next `close`.
    fn enclosed(&mut self, close: char) -> Option<String> {
        let start = self.pos + 1;
        let length = self.chars[start..].iter().position(|c| *c == close)?;
        self.pos = start + length + 1;
        Some(self.chars[start..start + length].iter().collect())
    }

    /// A keyword, or a literal function form such as `rgb( <number>#{3} , <alpha-value>? )`.
    /// The contents are a grammar of the function's arguments, kept when it parses completely.
    fn parse_name(&mut self) -> Option<Node> {
        let start = self.pos;
        while self.chars.get(self.pos).is_some_and(|c| is_ident_char(*c)) {
            self.pos += 1;
        }
        let name: String = self.chars[start..self.pos].iter().collect();
        if self.chars.get(self.pos) != Some(&'(') {
            return Some(Node::Keyword(name));
        }
        let open = self.pos;
        let mut depth = 0usize;
        loop {
            match self.chars.get(self.pos)? {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            self.pos += 1;
            if depth == 0 {
                break;
            }
        }
        let arguments: String = self.chars[open + 1..self.pos - 1].iter().collect();
        let inner = GrammarScanner::new(&arguments).parse().map(Rc::new);
        Some(Node::FuncToken { name, inner })
    }

    fn parse_multipliers(&mut self, mut node: Node) -> Option<Node> {
        while let Some(c) = self.peek() {
            if self.eat('!') {
                node = Node::NonEmpty(Box::new(node));
                continue;
            }
            if matches!(c, '?' | '*' | '+' | '#') {
                self.pos += 1;
            }
            let ((min, max), comma) = match c {
                '?' => ((0, Some(1)), false),
                '*' => ((0, None), false),
                '+' => ((1, None), false),
                // `#` may be refined by a `{a,b}` count straight after it.
                '#' if self.chars.get(self.pos) == Some(&'{') => (self.parse_counts()?, true),
                '#' => ((1, None), true),
                '{' => (self.parse_counts()?, false),
                _ => break,
            };
            node = Node::Repeat {
                node: Box::new(node),
                min,
                max,
                comma,
            };
        }
        Some(node)
    }

    /// The least and the most repetitions of `{a}`, `{a,}` or `{a,b}`.
    fn parse_counts(&mut self) -> Option<(u32, Option<u32>)> {
        let spec = self.enclosed('}')?;
        let mut parts = spec.split(',');
        let min: u32 = parts.next()?.trim().parse().ok()?;
        let max = match parts.next().map(str::trim) {
            None => Some(min),
            Some("" | "\u{221e}") => None,
            Some(text) => text.parse().ok(),
        };
        Some((min, max))
    }
}

fn literal_node(text: &str) -> Node {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_ascii_alphanumeric() => Node::Literal(c),
        _ => Node::Keyword(text.to_owned()),
    }
}

/// Parse `<name>`, `<name [min,max]>`, `<fn()>` or `<'property'>` contents.
fn parse_type_ref(inner: &str) -> Option<Node> {
    let inner = inner.trim();
    let (name, range) = if let Some(open) = inner.find('[') {
        let close = inner.rfind(']')?;
        let range_text = &inner[open + 1..close];
        let mut parts = range_text.split(',');
        let parse_bound = |text: &str| -> Option<f64> {
            let text = text.trim();
            if text == "∞" || text.eq_ignore_ascii_case("infinite") {
                return Some(f64::INFINITY);
            }
            if text == "-∞" {
                return Some(f64::NEG_INFINITY);
            }
            // `match_primitive` compares angles in degrees.
            text.strip_suffix("deg").unwrap_or(text).parse().ok()
        };
        let min = parse_bound(parts.next()?);
        let max = parts.next().and_then(parse_bound);
        if min.is_none() && max.is_none() {
            return None;
        }
        (inner[..open].trim().to_owned(), (min, max))
    } else {
        (inner.to_owned(), (None, None))
    };
    if name.is_empty() {
        return None;
    }
    Some(Node::TypeRef {
        name,
        min: range.0,
        max: range.1,
    })
}

thread_local! {
    static GRAMMAR_CACHE: RefCell<HashMap<String, Option<Rc<Node>>>> = RefCell::new(HashMap::new());
}

pub(super) fn parsed_grammar(text: &str) -> Option<Rc<Node>> {
    if let Some(cached) = GRAMMAR_CACHE.with(|cache| cache.borrow().get(text).cloned()) {
        return cached;
    }
    let parsed = GrammarScanner::new(text).parse().map(Rc::new);
    GRAMMAR_CACHE.with(|cache| {
        cache.borrow_mut().insert(text.to_owned(), parsed.clone());
    });
    parsed
}

/// Whether a grammar node can match without consuming any input.
pub(super) fn can_match_empty(node: &Node) -> bool {
    match node {
        Node::Keyword(_) | Node::Literal(_) | Node::FuncToken { .. } | Node::TypeRef { .. } => {
            false
        }
        Node::NonEmpty(_) => false,
        Node::Repeat { node, min, .. } => *min == 0 || can_match_empty(node),
        Node::Seq(parts) | Node::All(parts) => parts.iter().all(can_match_empty),
        Node::Alt(parts) | Node::AnyOrder(parts) => parts.iter().any(can_match_empty),
    }
}
