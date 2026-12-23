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
        self.skip_ws();
        let start = self.pos;
        let c = self.chars.get(self.pos).copied();
        let mut node = match c {
            None => return Some(None),
            Some('[') => {
                self.pos += 1;
                let inner = self.parse_alt()?;
                if !self.eat(']') {
                    return None;
                }
                inner
            }
            Some('<') => {
                let end = self.chars[self.pos..]
                    .iter()
                    .position(|c| *c == '>')
                    .map(|i| self.pos + i)?;
                let inner: String = self.chars[self.pos + 1..end].iter().collect();
                self.pos = end + 1;
                parse_type_ref(&inner)?
            }
            Some('\'') | Some('"') => {
                let quote = c?;
                self.pos += 1;
                let lit_start = self.pos;
                while self.pos < self.chars.len() && self.chars[self.pos] != quote {
                    self.pos += 1;
                }
                if self.pos >= self.chars.len() {
                    return None;
                }
                let text: String = self.chars[lit_start..self.pos].iter().collect();
                self.pos += 1;
                literal_node(&text)?
            }
            Some(',') => {
                self.pos += 1;
                Node::Literal(',')
            }
            Some('/') => {
                self.pos += 1;
                Node::Literal('/')
            }
            Some('(') => {
                self.pos += 1;
                Node::Literal('(')
            }
            Some(')') => {
                self.pos += 1;
                Node::Literal(')')
            }
            Some(c) if is_ident_start(c) || c == '-' => {
                let mut end = self.pos;
                while end < self.chars.len() && is_ident_char(self.chars[end]) {
                    end += 1;
                }
                if end == self.pos {
                    return None;
                }
                let name: String = self.chars[self.pos..end].iter().collect();
                if self.chars.get(end) == Some(&'(') {
                    // A literal function form inside a grammar, such as
                    // `rgb( <number>#{3} , <alpha-value>? )`. The contents are a grammar
                    // of the function's arguments; keep it when it parses completely.
                    let mut depth = 0usize;
                    let mut scan = end;
                    let mut closed = false;
                    while scan < self.chars.len() {
                        match self.chars[scan] {
                            '(' => depth += 1,
                            ')' => {
                                depth -= 1;
                                if depth == 0 {
                                    closed = true;
                                    scan += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                        scan += 1;
                    }
                    if !closed {
                        return None;
                    }
                    let inner_text: String = self.chars[end + 1..scan - 1].iter().collect();
                    self.pos = scan;
                    let inner = GrammarScanner::new(&inner_text).parse().map(Rc::new);
                    Node::FuncToken { name, inner }
                } else {
                    self.pos = end;
                    Node::Keyword(name)
                }
            }
            Some(_) => return Some(None),
        };
        loop {
            self.skip_ws();
            let Some(&c) = self.chars.get(self.pos) else {
                break;
            };
            let single = match c {
                '?' => Some((0, Some(1), false)),
                '*' => Some((0, None, false)),
                '+' => Some((1, None, false)),
                '#' => Some((1, None, true)),
                '!' => {
                    self.pos += 1;
                    node = Node::NonEmpty(Box::new(node));
                    continue;
                }
                '{' => {
                    let end = self.chars[self.pos..]
                        .iter()
                        .position(|c| *c == '}')
                        .map(|i| self.pos + i)?;
                    let spec: String = self.chars[self.pos + 1..end].iter().collect();
                    let mut parts = spec.split(',');
                    let min: u32 = parts.next()?.trim().parse().ok()?;
                    let max = match parts.next() {
                        None => Some(min),
                        Some(text) => {
                            let text = text.trim();
                            if text.is_empty() || text == "\u{221e}" {
                                None
                            } else {
                                text.parse::<u32>().ok()
                            }
                        }
                    };
                    self.pos = end;
                    Some((min, max, false))
                }
                _ => None,
            };
            let Some((mut min, mut max, comma)) = single else {
                break;
            };
            self.pos += 1;
            // `#` may be refined by a following `{a,b}` count or `?`.
            if comma && self.chars.get(self.pos) == Some(&'{') {
                let end = self.chars[self.pos..]
                    .iter()
                    .position(|c| *c == '}')
                    .map(|i| self.pos + i)?;
                let spec: String = self.chars[self.pos + 1..end].iter().collect();
                let mut parts = spec.split(',');
                min = parts.next()?.trim().parse().ok()?;
                max = match parts.next() {
                    None => Some(min),
                    Some(text) => {
                        let text = text.trim();
                        if text.is_empty() || text == "\u{221e}" {
                            None
                        } else {
                            text.parse::<u32>().ok()
                        }
                    }
                };
                self.pos = end + 1;
            }
            node = Node::Repeat {
                node: Box::new(node),
                min,
                max,
                comma,
            };
        }
        debug_assert!(self.pos > start || matches!(node, Node::Keyword(_) | Node::Literal(_)));
        Some(Some(node))
    }
}

fn literal_node(text: &str) -> Option<Node> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_ascii_alphanumeric() => Some(Node::Literal(c)),
        _ => Some(Node::Keyword(text.to_owned())),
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
            text.parse().ok()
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
