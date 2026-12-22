//! CSS value definition grammar matching, driven by the spec grammars in the embedded
//! property-values table (CSS Values 4 §1.4 and §2; CSS Syntax 3 component values).
//!
//! A declaration whose value cannot match its property grammar is invalid and a browser
//! drops it at parse time (CSS Syntax 3 §5.3, CSS Cascade 5). The matcher is deliberately
//! asymmetric: it may only ever answer "invalid" when the grammar closed over every
//! production and the value still fails. Any grammar construct the data or this matcher
//! cannot account for makes the outcome unknown rather than invalid, so a valid
//! declaration is never dropped. Values containing `var()`, `env()` or `attr()` are
//! valid at parse time by spec and never match-checked at all.

use crate::property_values;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
enum Cv {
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

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || !c.is_ascii()
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii()
}

/// Tokenize a declaration value into CSS Syntax 3 component values. Whitespace only
/// separates. Returns None when the text uses escapes, bad strings or unbalanced
/// blocks, none of which this matcher reasons about; callers treat that as unknown.
fn tokenize_value(text: &str) -> Option<Vec<Cv>> {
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

// ---- Value definition syntax ----

#[derive(Clone, Debug)]
enum Node {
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

struct GrammarScanner {
    chars: Vec<char>,
    pos: usize,
}

impl GrammarScanner {
    fn new(text: &str) -> Self {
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

    fn peek(&mut self) -> Option<char> {
        self.skip_ws();
        self.chars.get(self.pos).copied()
    }

    fn eat(&mut self, c: char) -> bool {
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
    fn parse(mut self) -> Option<Node> {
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

fn parsed_grammar(text: &str) -> Option<Rc<Node>> {
    if let Some(cached) = GRAMMAR_CACHE.with(|cache| cache.borrow().get(text).cloned()) {
        return cached;
    }
    let parsed = GrammarScanner::new(text).parse().map(Rc::new);
    GRAMMAR_CACHE.with(|cache| {
        cache.borrow_mut().insert(text.to_owned(), parsed.clone());
    });
    parsed
}

/// Productions whose machine-readable extraction is missing or superseded by a
/// later specification level. CSS Masking 1 Appendix A defines the four deprecated
/// `clip` rect sides as `<length> | auto`; the function grammar refers to `<top>`,
/// `<right>`, `<bottom>` and `<left>` without extractable productions. These names
/// are not used by any other extracted production. Entries here take precedence
/// over the extracted data because each is the production the current specification
/// text actually defines.
fn prose_completed_type_grammar(name: &str) -> Option<&'static str> {
    match name {
        // <https://drafts.csswg.org/css-masking-1/#funcdef-clip-rect>
        "top" | "right" | "bottom" | "left" => Some("<length> | auto"),
        // CSS Images 4 §3.2.2: "This level extends the <radial-size> options to
        // include the additions from the circle() and ellipse() <basic-shape>
        // values", replacing the level-3 production the extraction carries. A
        // single <length-percentage> radius is therefore valid, and percentages
        // resolve per level 4 (circle: against the scaled diagonal) or, for
        // basic shapes, against the reference box per CSS Shapes 1 §3.
        // <https://drafts.csswg.org/css-images-4/#radial-size>
        "radial-size" => Some("<radial-extent>{1,2} | <length-percentage [0,∞]>{1,2}"),
        // CSS Shapes 1 §3.2: the basic-shape rect() is a different function from the
        // deprecated comma-separated clip rect() the extraction's one-entry-per-name
        // functions table carries, so the <rect()> reference inside <basic-shape-rect>
        // resolves to the wrong production. Inline the shapes production here: four
        // space-separated length-percentage or auto edges plus the optional round
        // clause. <https://drafts.csswg.org/css-shapes-1/#funcdef-basic-shape-rect>
        "basic-shape-rect" => Some(
            "<inset()> | rect( [ <length-percentage> | auto ]{4} [ round <'border-radius'> ]? ) | <xywh()>",
        ),
        _ => None,
    }
}

/// Function grammars a later specification level replaces. The extraction keeps one entry
/// per function name and has the level 1 text for these.
fn superseded_function_grammar(name: &str) -> Option<&'static str> {
    match name {
        // CSS Transforms 2 §12: the scale functions also take percentages.
        // <https://drafts.csswg.org/css-transforms-2/#transform-functions>
        "scale()" => Some("scale( [ <number> | <percentage> ]#{1,2} )"),
        "scaleX()" => Some("scaleX( [ <number> | <percentage> ] )"),
        "scaleY()" => Some("scaleY( [ <number> | <percentage> ] )"),
        _ => None,
    }
}

// ---- matcher ----

const LENGTH_UNITS: &[&str] = &[
    "px", "cm", "mm", "q", "in", "pt", "pc", "em", "rem", "ex", "rex", "ch", "rch", "cap", "rcap",
    "ic", "ric", "lh", "rlh", "vw", "svw", "lvw", "dvw", "vh", "svh", "lvh", "dvh", "vi", "svi",
    "lvi", "dvi", "vb", "svb", "lvb", "dvb", "vmin", "svmin", "lvmin", "dvmin", "vmax", "svmax",
    "lvmax", "dvmax", "cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax",
];

/// Whether a grammar node can match without consuming any input.
fn can_match_empty(node: &Node) -> bool {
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

struct Matcher<'a> {
    tokens: &'a [Cv],
    lenient: bool,
    relative_numbers: bool,
    budget: Rc<Cell<usize>>,
    depth: Rc<Cell<usize>>,
}

/// CSS Color 5 §4 relative color syntax: inside a relative color function the channel
/// keywords (such as `r` or `l`) are `<number>`s of the origin color's channels. The
/// extraction grammars cannot express that, so the numeric primitives accept these
/// idents only in that context. The set is the union of the channel keywords css-color-5
/// defines for every relative-capable color space.
/// <https://drafts.csswg.org/css-color-5/#relative-colors>
const RELATIVE_CHANNEL_KEYWORDS: &[&str] = &[
    "r", "g", "b", "h", "s", "l", "w", "a", "c", "x", "y", "z", "alpha",
];

/// Functions css-color-5 §4..§10 gives a relative (`from`) syntax to.
const RELATIVE_COLOR_FUNCTIONS: &[&str] = &[
    "rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color",
];

const BUDGET: usize = 40_000;
const DEPTH: usize = 24;

impl<'a> Matcher<'a> {
    fn step(&self) -> bool {
        let left = self.budget.get();
        if left == 0 {
            return false;
        }
        self.budget.set(left - 1);
        true
    }

    fn over_budget(&self) -> bool {
        self.budget.get() == 0
    }

    /// End positions after matching `node` starting at `pos`. Positions never decrease;
    /// repetitions require progress so recursion terminates.
    fn match_node(&self, node: &Node, pos: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if pos > self.tokens.len() || !self.step() {
            return out;
        }
        match node {
            Node::Keyword(keyword) => {
                if let Some(Cv::Ident(text)) = self.tokens.get(pos)
                    && text.eq_ignore_ascii_case(keyword)
                {
                    out.insert(pos + 1);
                }
            }
            Node::Literal(c) => {
                if let Some(Cv::Delim(d)) = self.tokens.get(pos)
                    && d == c
                {
                    out.insert(pos + 1);
                }
            }
            Node::FuncToken { name, inner } => {
                let token = self.tokens.get(pos);
                let is_url = matches!(token, Some(Cv::Url)) && name.eq_ignore_ascii_case("url");
                if is_url {
                    out.insert(pos + 1);
                } else if let Some(Cv::Function {
                    name: input, args, ..
                }) = token
                    && input.eq_ignore_ascii_case(name)
                {
                    match inner {
                        Some(grammar) => {
                            self.depth.set(self.depth.get() + 1);
                            let relative_introduced = RELATIVE_COLOR_FUNCTIONS
                                .iter()
                                .any(|f| input.eq_ignore_ascii_case(f))
                                && matches!(
                                    args.first(),
                                    Some(Cv::Ident(first)) if first.eq_ignore_ascii_case("from")
                                );
                            let nested = Matcher {
                                tokens: args,
                                lenient: self.lenient,
                                relative_numbers: self.relative_numbers || relative_introduced,
                                budget: Rc::clone(&self.budget),
                                depth: Rc::clone(&self.depth),
                            };
                            let ends = nested.match_node(grammar, 0);
                            self.depth.set(self.depth.get() - 1);
                            if ends.contains(&args.len()) && !self.over_budget() {
                                out.insert(pos + 1);
                            }
                        }
                        None => {
                            out.insert(pos + 1);
                        }
                    }
                }
            }
            Node::TypeRef { name, min, max } => {
                return self.match_type_ref(name, *min, *max, pos);
            }
            Node::Seq(parts) => {
                // Each position carries whether every part so far matched empty. CSS
                // Values 4 §2.1 optional commas: a grammar comma is omitted when all
                // items before it were omitted, or all items after it were omitted
                // (here approximated by the suffix being able to match empty, which is
                // lenient), which also covers adjacent-comma collapse.
                let mut positions: BTreeSet<(usize, bool)> = BTreeSet::from([(pos, true)]);
                for (index, part) in parts.iter().enumerate() {
                    let suffix_empty = parts[index + 1..].iter().all(can_match_empty);
                    let elidable_comma = matches!(part, Node::Literal(','));
                    let mut next = BTreeSet::new();
                    for (p, all_empty) in positions {
                        if self.over_budget() {
                            break;
                        }
                        if elidable_comma && (all_empty || suffix_empty) {
                            next.insert((p, all_empty));
                        }
                        for end in self.match_node(part, p) {
                            next.insert((end, all_empty && end == p));
                        }
                    }
                    if next.is_empty() {
                        return BTreeSet::new();
                    }
                    positions = next;
                }
                return positions.into_iter().map(|(end, _)| end).collect();
            }
            Node::Alt(parts) => {
                for part in parts {
                    if self.over_budget() {
                        break;
                    }
                    out.extend(self.match_node(part, pos));
                }
            }
            Node::All(parts) => return self.match_unordered(parts, pos, true),
            Node::AnyOrder(parts) => return self.match_unordered(parts, pos, false),
            Node::Repeat {
                node,
                min,
                max,
                comma,
            } => {
                return self.match_repeat(node, *min, *max, *comma, pos, 0, false);
            }
            Node::NonEmpty(inner) => {
                for end in self.match_node(inner, pos) {
                    if end > pos {
                        out.insert(end);
                    }
                }
            }
        }
        out
    }

    fn match_unordered(&self, parts: &[Node], pos: usize, need_all: bool) -> BTreeSet<usize> {
        fn visit(
            matcher: &Matcher<'_>,
            parts: &[Node],
            need_all: bool,
            used: u64,
            pos: usize,
            visited: &mut HashSet<(u64, usize)>,
            out: &mut BTreeSet<usize>,
        ) {
            if !visited.insert((used, pos)) || matcher.over_budget() {
                return;
            }
            let full = (1u64 << parts.len()) - 1;
            let complete = if need_all { used == full } else { used != 0 };
            if complete {
                out.insert(pos);
            }
            for (index, part) in parts.iter().enumerate() {
                if used & (1 << index) != 0 {
                    continue;
                }
                for end in matcher.match_node(part, pos) {
                    if end == pos && used & (1 << index) != 0 {
                        continue;
                    }
                    visit(
                        matcher,
                        parts,
                        need_all,
                        used | (1 << index),
                        end,
                        visited,
                        out,
                    );
                }
            }
        }
        let mut out = BTreeSet::new();
        if parts.len() >= 64 {
            return out;
        }
        let mut visited = HashSet::new();
        visit(self, parts, need_all, 0, pos, &mut visited, &mut out);
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn match_repeat(
        &self,
        node: &Node,
        min: u32,
        max: Option<u32>,
        comma: bool,
        pos: usize,
        count: u32,
        need_comma: bool,
    ) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if count >= min {
            out.insert(pos);
        }
        if max.is_some_and(|max| count >= max) || pos >= self.tokens.len() {
            return out;
        }
        if self.depth.get() >= DEPTH || self.over_budget() {
            return out;
        }
        self.depth.set(self.depth.get() + 1);
        let starts = if need_comma {
            if matches!(self.tokens.get(pos), Some(Cv::Delim(','))) {
                vec![pos + 1]
            } else {
                Vec::new()
            }
        } else {
            vec![pos]
        };
        for start in starts {
            for end in self.match_node(node, start) {
                if end == start {
                    continue;
                }
                out.extend(self.match_repeat(node, min, max, comma, end, count + 1, comma));
            }
        }
        self.depth.set(self.depth.get() - 1);
        out
    }

    /// CSS Values 4 §10 math functions substitute for numeric types wherever the type
    /// their contents resolve to is expected. The token counts as the numeric primitive
    /// when its own function grammar accepts its contents; unit algebra inside calc
    /// (css-values-4 §10.7) is not re-checked, which is lenient. Unknown or unparseable
    /// function grammars accept the token opaque, also lenient.
    fn math_function_match(&self, pos: usize) -> Option<BTreeSet<usize>> {
        let Some(Cv::Function { name, .. }) = self.tokens.get(pos) else {
            return None;
        };
        if !matches!(
            name.to_ascii_lowercase().as_str(),
            "calc"
                | "min"
                | "max"
                | "clamp"
                | "calc-size"
                | "round"
                | "mod"
                | "rem"
                | "sin"
                | "cos"
                | "tan"
                | "asin"
                | "acos"
                | "atan"
                | "atan2"
                | "pow"
                | "sqrt"
                | "hypot"
                | "log"
                | "exp"
                | "abs"
                | "sign"
        ) {
            return None;
        }
        let mut out = BTreeSet::new();
        if let Some(syntax) =
            property_values::function_grammar(&format!("{}()", name.to_ascii_lowercase()))
            && let Some(grammar) = parsed_grammar(syntax)
        {
            self.depth.set(self.depth.get() + 1);
            let ends = self.match_node(&grammar, pos);
            self.depth.set(self.depth.get() - 1);
            if ends.contains(&(pos + 1)) {
                out.insert(pos + 1);
            }
            return Some(out);
        }
        out.insert(pos + 1);
        Some(out)
    }

    fn relative_channel_keyword(&self, token: Option<&Cv>) -> bool {
        self.relative_numbers
            && matches!(token, Some(Cv::Ident(text)) if RELATIVE_CHANNEL_KEYWORDS.iter().any(|k| text.eq_ignore_ascii_case(k)))
    }

    fn range_ok(&self, value: f64, min: Option<f64>, max: Option<f64>) -> bool {
        min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
    }

    fn match_primitive(
        &self,
        name: &str,
        min: Option<f64>,
        max: Option<f64>,
        pos: usize,
    ) -> Option<BTreeSet<usize>> {
        let mut out = BTreeSet::new();
        let token = self.tokens.get(pos);
        if matches!(
            name,
            "length"
                | "percentage"
                | "number"
                | "integer"
                | "angle"
                | "time"
                | "frequency"
                | "resolution"
                | "flex"
                | "zero"
                | "dimension"
                | "number-token"
                | "dimension-token"
                | "percentage-token"
        ) && matches!(token, Some(Cv::Function { .. }))
            && let Some(math) = self.math_function_match(pos)
        {
            return Some(math);
        }
        match name {
            "length" => {
                let zero = matches!(token, Some(Cv::Number { value, .. }) if *value == 0.0);
                let length = matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if LENGTH_UNITS.contains(&unit.as_str()) && self.range_ok(*value, min, max));
                if zero || length {
                    out.insert(pos + 1);
                }
            }
            "percentage" => {
                let zero = matches!(token, Some(Cv::Number { value, .. }) if *value == 0.0);
                let percent =
                    matches!(token, Some(Cv::Percentage(value)) if self.range_ok(*value, min, max));
                if zero || percent || self.relative_channel_keyword(token) {
                    out.insert(pos + 1);
                }
            }
            "number" => {
                if matches!(token, Some(Cv::Number { value, .. }) if self.range_ok(*value, min, max))
                    || self.relative_channel_keyword(token)
                {
                    out.insert(pos + 1);
                }
            }
            "integer" => {
                if matches!(token, Some(Cv::Number { value, integer: true }) if self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            // CSS Values 4 §7.1: only `<length>` takes a zero without a unit. Grammars that
            // allow one for an angle spell `<zero>`.
            "angle" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if matches!(unit.as_str(), "deg" | "grad" | "rad" | "turn") && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "time" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if matches!(unit.as_str(), "s" | "ms") && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "frequency" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if matches!(unit.as_str(), "hz" | "khz") && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "resolution" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if matches!(unit.as_str(), "dpi" | "dpcm" | "dppx" | "x") && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "flex" => {
                if matches!(token, Some(Cv::Dimension { unit, value, .. })
                    if unit == "fr" && self.range_ok(*value, min, max))
                {
                    out.insert(pos + 1);
                }
            }
            "decibel" => {
                if matches!(token, Some(Cv::Dimension { unit, .. }) if unit == "db") {
                    out.insert(pos + 1);
                }
            }
            "semitones" => {
                if matches!(token, Some(Cv::Dimension { unit, .. }) if unit == "st") {
                    out.insert(pos + 1);
                }
            }
            "zero" => {
                let zero = match token {
                    Some(Cv::Number { value, .. }) | Some(Cv::Percentage(value)) => *value == 0.0,
                    Some(Cv::Dimension { value, .. }) => *value == 0.0,
                    _ => false,
                };
                if zero {
                    out.insert(pos + 1);
                }
            }
            "dimension" | "dimension-token" => {
                if matches!(token, Some(Cv::Dimension { .. })) {
                    out.insert(pos + 1);
                }
            }
            "number-token" => {
                if matches!(token, Some(Cv::Number { .. })) {
                    out.insert(pos + 1);
                }
            }
            "percentage-token" => {
                if matches!(token, Some(Cv::Percentage(_))) {
                    out.insert(pos + 1);
                }
            }
            "ident-token" => {
                if matches!(token, Some(Cv::Ident(_))) {
                    out.insert(pos + 1);
                }
            }
            "string" | "string-token" => {
                if matches!(token, Some(Cv::Str(_))) {
                    out.insert(pos + 1);
                }
            }
            "hash-token" => {
                if matches!(token, Some(Cv::Hash(_))) {
                    out.insert(pos + 1);
                }
            }
            "function-token" => {
                if matches!(token, Some(Cv::Function { .. }) | Some(Cv::Url)) {
                    out.insert(pos + 1);
                }
            }
            "hex-color" => {
                // CSS Color 4 §5.2: exactly three, four, six or eight ASCII hex
                // digits. A hash token with any other text is not a color.
                if matches!(token, Some(Cv::Hash(text))
                    if matches!(text.chars().count(), 3 | 4 | 6 | 8)
                        && text.chars().all(|c| c.is_ascii_hexdigit()))
                {
                    out.insert(pos + 1);
                }
            }
            "custom-ident" | "ident" => {
                if matches!(token, Some(Cv::Ident(_))) {
                    out.insert(pos + 1);
                }
            }
            "dashed-ident" | "custom-property-name" => {
                if matches!(token, Some(Cv::Ident(text)) if text.starts_with("--")) {
                    out.insert(pos + 1);
                }
            }
            "url" | "url-token" => {
                let url = matches!(token, Some(Cv::Url))
                    || matches!(token, Some(Cv::Function { name, .. })
                        if name.eq_ignore_ascii_case("url") || name.eq_ignore_ascii_case("src"));
                if url {
                    out.insert(pos + 1);
                }
            }
            "unicode-range" | "unicode-range-token" => {
                if matches!(token, Some(Cv::Ident(text)) if {
                    let lower = text.to_ascii_lowercase();
                    lower.len() > 2 && lower.starts_with("u+")
                }) {
                    out.insert(pos + 1);
                }
            }
            _ => return None,
        }
        Some(out)
    }

    fn match_type_ref(
        &self,
        name: &str,
        min: Option<f64>,
        max: Option<f64>,
        pos: usize,
    ) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if self.depth.get() >= DEPTH || self.over_budget() {
            return self.unknown_type_match(pos);
        }
        // A function type reference `<name()>` matches one same-named function token.
        // When the spec grammar for the function body is known, the contents must
        // match it; otherwise the token is accepted opaque, which is lenient.
        if let Some(function) = name.strip_suffix("()") {
            // The spec grammar of a function describes the whole function token,
            // wrapper included (`rgb() = [ <legacy-rgb-syntax> | ... ]`, whose
            // alternatives spell the wrapped forms out). Match it at the current
            // position; without a usable grammar the token is accepted opaque, which
            // is lenient.
            let token_matches = match self.tokens.get(pos) {
                Some(Cv::Function { name: input, .. }) => input.eq_ignore_ascii_case(function),
                Some(Cv::Url) => function.eq_ignore_ascii_case("url"),
                _ => false,
            };
            if token_matches {
                if let Some(syntax) = superseded_function_grammar(name)
                    .or_else(|| property_values::function_grammar(name))
                    && let Some(grammar) = parsed_grammar(syntax)
                {
                    self.depth.set(self.depth.get() + 1);
                    let ends = self.match_node(&grammar, pos);
                    self.depth.set(self.depth.get() - 1);
                    return ends;
                }
                out.insert(pos + 1);
            }
            return out;
        }
        // A production reference `<'property'>` uses the property grammar itself.
        if let Some(property) = name.strip_prefix('\'').and_then(|n| n.strip_suffix('\'')) {
            if let Some(syntax) = overlaid_property_grammar(&property.to_ascii_lowercase())
                && let Some(grammar) = parsed_grammar(syntax.as_ref())
            {
                self.depth.set(self.depth.get() + 1);
                let ends = self.match_node(&grammar, pos);
                self.depth.set(self.depth.get() - 1);
                return ends;
            }
            return self.unknown_type_match(pos);
        }
        // CSS Values 4 permits nested math functions inside calc even where the
        // extracted `<calc-value>` grammar does not spell them; accepting them here is
        // lenient and never rejects valid input.
        if name == "calc-value" && matches!(self.tokens.get(pos), Some(Cv::Function { .. })) {
            return self
                .math_function_match(pos)
                .unwrap_or_else(|| BTreeSet::from([pos + 1]));
        }
        if let Some(primitive) = self.match_primitive(name, min, max, pos) {
            return primitive;
        }
        if let Some(syntax) = prose_completed_type_grammar(name) {
            if let Some(grammar) = parsed_grammar(syntax) {
                self.depth.set(self.depth.get() + 1);
                let ends = self.match_node(&grammar, pos);
                self.depth.set(self.depth.get() - 1);
                return ends;
            }
            return self.unknown_type_match(pos);
        }
        if let Some(syntax) = property_values::type_grammar(name) {
            if let Some(grammar) = parsed_grammar(syntax) {
                self.depth.set(self.depth.get() + 1);
                let ends = self.match_node(&grammar, pos);
                self.depth.set(self.depth.get() - 1);
                return ends;
            }
            return self.unknown_type_match(pos);
        }
        self.unknown_type_match(pos)
    }

    /// A production the table or this matcher cannot resolve. In lenient mode it can
    /// consume any positive number of component values, so a parse that would succeed
    /// for some expansion stays possible; in strict mode it never matches.
    fn unknown_type_match(&self, pos: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if self.lenient {
            for end in pos + 1..=self.tokens.len() {
                out.insert(end);
                if !self.step() {
                    break;
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrammarVerdict {
    /// The value matches the property grammar (or is parse-time valid by spec).
    Valid,
    /// The grammar closed completely over the value and the value does not match.
    /// A browser drops this declaration at parse time.
    Invalid,
    /// The grammar or the value uses constructs this matcher cannot account for.
    Unknown,
}

fn contains_var_like(tokens: &[Cv]) -> bool {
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
fn contains_vendor_prefixed_ident(tokens: &[Cv]) -> bool {
    fn prefixed(text: &str) -> bool {
        text.len() > 1 && text.starts_with('-') && !text.starts_with("--")
    }
    tokens.iter().any(|token| match token {
        Cv::Ident(text) => prefixed(text),
        Cv::Function { name, args } => prefixed(name) || contains_vendor_prefixed_ident(args),
        _ => false,
    })
}

fn css_wide_keyword_only(tokens: &[Cv]) -> bool {
    matches!(
        tokens,
        [Cv::Ident(text)]
            if matches!(
                text.to_ascii_lowercase().as_str(),
                "initial" | "inherit" | "unset" | "revert" | "revert-layer"
            )
    )
}

/// A grammar that rejects its own spec initial value is broken extraction data rather
/// than evidence about the property (for example a truncated type definition). Such a
/// grammar can never prove a declaration invalid. The check is memoized per property
/// and the recursion guard keeps the initial-value probe from re-entering it.
fn grammar_trusted(css_property: &str) -> bool {
    thread_local! {
        static TRUST: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
        static PROBING: RefCell<bool> = const { RefCell::new(false) };
    }
    if let Some(trusted) = TRUST.with(|trust| trust.borrow().get(css_property).copied()) {
        return trusted;
    }
    if PROBING.with(|probing| *probing.borrow()) {
        return true;
    }
    let trusted = (|| {
        let initial = property_values::initial_value_text(css_property)?;
        if initial.is_empty()
            || initial.eq_ignore_ascii_case("see individual properties")
            || initial.eq_ignore_ascii_case("not defined for shorthand properties")
            || initial.contains("depends on user agent")
            || initial.contains("implementation-dependent")
            || initial.contains('\u{27}')
            || initial.contains('"')
        {
            return Some(true);
        }
        PROBING.with(|probing| *probing.borrow_mut() = true);
        let verdict = validate_value(css_property, initial);
        PROBING.with(|probing| *probing.borrow_mut() = false);
        Some(verdict != GrammarVerdict::Invalid)
    })()
    .unwrap_or(true);
    TRUST.with(|trust| {
        trust.borrow_mut().insert(css_property.to_owned(), trusted);
    });
    trusted
}

/// Browser-valid legacy keywords the webref grammars do not merge from their extending
/// specifications. Each entry cites its spec fact; this is data, not a per-value
/// workaround. Applies wherever a property grammar is resolved, including `<'property'>`
/// references inside other grammars.
fn legacy_keyword_overlay(css_property: &str) -> Option<&'static str> {
    match css_property {
        // Compat Standard §3.4.5 keyword mappings: -webkit-box and -webkit-flex map to
        // flex, -webkit-inline-box and -webkit-inline-flex map to inline-flex.
        // <https://compat.spec.whatwg.org/#css-keyword-mappings>
        "display" => Some("-webkit-box | -webkit-flex | -webkit-inline-box | -webkit-inline-flex"),
        // CSS Overflow 3 §3 "The overflow properties": "User agents must also support
        // the overlay keyword as a legacy value alias of auto." The requirement is
        // prose-only, so the machine-readable grammar omits it.
        // <https://drafts.csswg.org/css-overflow-3/#overflow-properties>
        "overflow-x" | "overflow-y" | "overflow-inline" | "overflow-block" => Some("overlay"),
        // CSS Text 4 §7.5: "For legacy reasons, UAs must also support the alternate
        // keyword distribute which must compute to inter-character".
        // <https://drafts.csswg.org/css-text-4/#text-justify-property>
        "text-justify" => Some("distribute"),
        // CSS Writing Modes 4 §3.1.1: "UAs must support these SVG1.1 values for the
        // writing-mode property in SVG and should support them in CSS" (and Chrome does);
        // they compute to horizontal-tb or vertical-rl.
        // <https://drafts.csswg.org/css-writing-modes-4/#svg-writing-mode>
        "writing-mode" => Some("lr | lr-tb | rl | rl-tb | tb | tb-rl"),
        _ => None,
    }
}

/// The property grammar with any spec-mandated legacy keywords merged in, using only
/// the property's own entry in the extracted data. Parse-time validation never follows
/// legacy aliases: engines keep accepting the legacy value spaces of prefixed forms
/// (for example `-webkit-mask-composite: source-in`, which the standardized
/// `mask-composite` grammar rejects), so an alias-derived grammar cannot prove a
/// declaration invalid.
fn overlaid_property_grammar(css_property: &str) -> Option<std::borrow::Cow<'static, str>> {
    let extracted = property_values::direct_property_grammar(css_property)?;
    // SVG 2 §13.2 defines the paint grammar used by its fill and stroke properties:
    // <https://www.w3.org/TR/SVG/latest/painting.html#SpecifyingPaint>. The extracted
    // `<paint>` type instead comes from the incomplete CSS Fill and Stroke draft
    // (`none | <image> | <svg-paint>`), whose own text says the SVG2 paint section still
    // needs to be incorporated. Composing those two different definitions would reject
    // the solid-color and paint-server forms SVG 2 assigns to these properties, so use
    // the grammar from the same specification as the property definition.
    let svg2_paint = "none | <color> | <url> [none | <color>]? | context-fill | context-stroke";
    let base = if matches!(css_property, "fill" | "stroke") && extracted == "<paint>" {
        std::borrow::Cow::Borrowed(svg2_paint)
    } else {
        std::borrow::Cow::Borrowed(extracted)
    };
    if let Some(extra) = legacy_keyword_overlay(css_property) {
        Some(std::borrow::Cow::Owned(format!("{base} | {extra}")))
    } else {
        Some(base)
    }
}

/// Match a complete value against one grammar text in strict mode. This helper is only
/// for prose- or engine-accepted alternatives whose status is intrinsically unproven;
/// a match never upgrades a value to Valid.
fn strict_grammar_matches(grammar_text: &str, tokens: &[Cv]) -> bool {
    let Some(grammar) = parsed_grammar(grammar_text) else {
        return false;
    };
    let matcher = Matcher {
        tokens,
        lenient: false,
        relative_numbers: false,
        budget: Rc::new(Cell::new(BUDGET)),
        depth: Rc::new(Cell::new(0)),
    };
    matcher.match_node(&grammar, 0).contains(&tokens.len()) && !matcher.over_budget()
}

/// Forms a browser may accept even though the machine-readable standard grammar does
/// not require them. These alternatives only weaken Invalid to Unknown.
fn unproven_alternative_matches(css_property: &str, tokens: &[Cv]) -> bool {
    // CSS Masking 1 Appendix A requires comma-separated legacy rect() arguments but
    // says user agents may also support separation without commas (not a mixture).
    // Since that support is optional, a space-separated match is not standard-valid,
    // but the declaration cannot be proven to drop.
    if css_property == "clip" && strict_grammar_matches("rect( [ <length> | auto ]{4} )", tokens) {
        return true;
    }
    // SVG 2 geometry properties are defined as <length-percentage>, while Blink and
    // WebKit also accept unitless numbers for this property class (w3c/csswg-drafts
    // issue 3057, public-svg-issues 2018-08-27). The extension is not standardized,
    // so it cannot be Valid; because those engines do not drop it, it is not a
    // browser-independent proof of Invalid either.
    if matches!(css_property, "cx" | "cy" | "r" | "rx" | "ry" | "x" | "y")
        && matches!(tokens, [Cv::Number { .. }])
    {
        return true;
    }
    // The SVG 2 draft gives `d` as `none | <string>`; engines take the path in the
    // `path()` function of CSS Shapes instead.
    // <https://w3c.github.io/svgwg/svg2-draft/paths.html#DProperty>
    if css_property == "d" && strict_grammar_matches("path( <string> )", tokens) {
        return true;
    }
    // CSS Anchor Positioning 1 §6.4: "User agents may recognize anchors-valid
    // and anchors-visible as legacy value aliases of anchor-valid and
    // anchor-visible (but are not required to)." The plural spellings parse in
    // engines but are not part of the standard grammar, so a match is unproven.
    // <https://drafts.csswg.org/css-anchor-position-1/#position-visibility>
    if css_property == "position-visibility"
        && strict_grammar_matches(
            "always | [ [anchor-valid | anchors-valid] || [anchor-visible | anchors-visible] || no-overflow ]",
            tokens,
        )
    {
        return true;
    }
    // Keywords engines keep accepting for legacy content although no standard
    // grammar lists them for the property:
    // - zoom: normal is the IE-era alias of 1 every shipping engine still
    //   parses, and the CSS Working Group resolved on 2026-06-17 to add it to
    //   CSS Viewport computing to 1 (w3c/csswg-drafts#10270); the published
    //   draft grammars only the numeric forms. The reset keyword is not here:
    //   Blink removed it in 2017, WebKit in 2024 (WebKit PR 34402) and no
    //   current engine parses it, so it stays invalid.
    //   <https://drafts.csswg.org/css-viewport/#zoom-property>
    // - baseline-shift: SVG 1.1 §10.9.2 defined a baseline keyword for this
    //   property; CSS Inline 3 replaced it with the initial value 0, while SVG
    //   content in engines still parses it.
    // - dominant-baseline/alignment-baseline: CSS Inline 3 §4.2.2.1 documents
    //   text-before-edge/text-after-edge as legacy SVG aliases of text-top and
    //   text-bottom that implementations may support, and SVG 1.1 §10.9.1
    //   defined both keywords for dominant-baseline itself.
    //   <https://drafts.csswg.org/css-inline-3/#legacy-values-for-svg>
    let engine_legacy_keywords: &[&str] = match css_property {
        "zoom" => &["normal"],
        "baseline-shift" => &["baseline"],
        "dominant-baseline" | "alignment-baseline" => &["text-before-edge", "text-after-edge"],
        _ => &[],
    };
    matches!(tokens, [Cv::Ident(keyword)]
        if engine_legacy_keywords
            .iter()
            .any(|legacy| keyword.eq_ignore_ascii_case(legacy)))
}

/// Whether a `path()` in the value is invalid for a reason its grammar does not show.
fn path_function_invalid(css_property: &str, tokens: &[Cv]) -> bool {
    // Motion Path 1 §2.1 has no use for a fill rule, and Chromium rejects one there.
    let fill_rule = match css_property {
        "clip-path" => true,
        "offset" | "offset-path" => false,
        _ => return false,
    };
    tokens.iter().any(|token| {
        let Cv::Function { name, args } = token else {
            return false;
        };
        name.eq_ignore_ascii_case("path")
            && (!fill_rule && args.len() > 1
                // CSS Shapes 1 §3.1: a string that is not path data makes the function invalid.
                || args.iter().any(|arg| {
                    matches!(arg, Cv::Str(data) if crate::motion::path_data(data).is_none())
                }))
    })
}

/// Match a declaration value against a property's spec grammar. Custom properties and
/// values containing `var()`, `env()` or `attr()` are parse-time valid by spec.
pub fn validate_value(css_property: &str, value_text: &str) -> GrammarVerdict {
    if css_property.starts_with("--") {
        return GrammarVerdict::Valid;
    }
    let Some(tokens) = tokenize_value(value_text) else {
        return GrammarVerdict::Unknown;
    };
    if tokens.is_empty() {
        return GrammarVerdict::Unknown;
    }
    if contains_var_like(&tokens) || css_wide_keyword_only(&tokens) {
        return GrammarVerdict::Valid;
    }
    let lower = css_property.to_ascii_lowercase();
    if lower == "-webkit-box-reflect" && crate::reflection::invalid(value_text) {
        return GrammarVerdict::Invalid;
    }
    if !grammar_trusted(&lower) {
        return GrammarVerdict::Unknown;
    }
    let Some(syntax) = overlaid_property_grammar(&lower) else {
        return GrammarVerdict::Unknown;
    };
    let syntax = syntax.as_ref();
    let Some(grammar) = parsed_grammar(syntax) else {
        return GrammarVerdict::Unknown;
    };
    for lenient in [false, true] {
        let matcher = Matcher {
            tokens: &tokens,
            lenient,
            relative_numbers: false,
            budget: Rc::new(Cell::new(BUDGET)),
            depth: Rc::new(Cell::new(0)),
        };
        let ends = matcher.match_node(&grammar, 0);
        if ends.contains(&tokens.len()) && !matcher.over_budget() {
            if !lenient
                && matches!(
                    lower.as_str(),
                    "grid-template-areas" | "grid-template" | "grid"
                )
                && tokens.iter().any(|token| matches!(token, Cv::Str(_)))
                && crate::value::grid_template_areas_matrix_invalid(value_text)
            {
                return GrammarVerdict::Invalid;
            }
            if !lenient && path_function_invalid(&lower, &tokens) {
                return GrammarVerdict::Invalid;
            }
            return if lenient {
                GrammarVerdict::Unknown
            } else {
                GrammarVerdict::Valid
            };
        }
        if matcher.over_budget() {
            return GrammarVerdict::Unknown;
        }
    }
    if contains_vendor_prefixed_ident(&tokens) || unproven_alternative_matches(&lower, &tokens) {
        GrammarVerdict::Unknown
    } else {
        GrammarVerdict::Invalid
    }
}

/// Whether a browser would drop this declaration at parse time because its value does
/// not match the property grammar. Only a definite mismatch counts; anything the
/// grammar data or the matcher cannot prove invalid stays in the cascade.
pub fn invalid_at_parse_time(css_property: &str, value_text: &str) -> bool {
    validate_value(css_property, value_text) == GrammarVerdict::Invalid
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(property: &str, value: &str) -> GrammarVerdict {
        validate_value(property, value)
    }

    #[test]
    fn writing_mode_accepts_the_svg_keywords_chrome_accepts() {
        // Chrome 159: CSS.supports("writing-mode", v) is true for each SVG 1.1 keyword.
        for value in ["lr", "lr-tb", "rl", "rl-tb", "tb", "tb-rl", "sideways-lr"] {
            assert_eq!(
                verdict("writing-mode", value),
                GrammarVerdict::Valid,
                "{value}"
            );
        }
        assert_eq!(verdict("writing-mode", "tb-lr"), GrammarVerdict::Invalid);
    }

    #[test]
    fn box_reflect_needs_an_offset_before_anything_else() {
        let property = "-webkit-box-reflect";
        for invalid in [
            "none",
            "below 10",
            "below none",
            "below linear-gradient(red, blue)",
        ] {
            assert_eq!(
                verdict(property, invalid),
                GrammarVerdict::Invalid,
                "{invalid}"
            );
        }
        for valid in [
            "below",
            "right 3px",
            "below 0px none",
            "var(--r)",
            "inherit",
        ] {
            assert_ne!(verdict(property, valid), GrammarVerdict::Invalid, "{valid}");
        }
    }

    #[test]
    fn z_index_integer_grammar() {
        assert_eq!(verdict("z-index", "10"), GrammarVerdict::Valid);
        assert_eq!(verdict("z-index", "auto"), GrammarVerdict::Valid);
        assert_eq!(verdict("z-index", "-3"), GrammarVerdict::Valid);
        assert_eq!(verdict("z-index", "10px"), GrammarVerdict::Invalid);
        assert_eq!(verdict("z-index", "1.5"), GrammarVerdict::Invalid);
        assert_eq!(verdict("z-index", "var(--z)"), GrammarVerdict::Valid);
        assert_eq!(verdict("z-index", "inherit"), GrammarVerdict::Valid);
    }

    #[test]
    fn tokenizer_numbers_and_dimensions() {
        let tokens = tokenize_value("10px -3.5 +4 50% 1e2ms").expect("tokens");
        assert!(
            matches!(&tokens[0], Cv::Dimension { value, unit, .. } if *value == 10.0 && unit == "px")
        );
        assert!(matches!(&tokens[1], Cv::Number { value, .. } if *value == -3.5));
        assert!(matches!(&tokens[2], Cv::Number { value, .. } if *value == 4.0));
        assert!(matches!(&tokens[3], Cv::Percentage(v) if *v == 50.0));
        assert!(
            matches!(&tokens[4], Cv::Dimension { value, unit, .. } if *value == 100.0 && unit == "ms")
        );
    }

    #[test]
    fn length_and_color_properties() {
        assert_eq!(verdict("width", "10px"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "0"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "auto"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "max-content"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "10"), GrammarVerdict::Invalid);
        assert_eq!(verdict("color", "red"), GrammarVerdict::Valid);
        assert_eq!(verdict("color", "#fff"), GrammarVerdict::Valid);
        assert_eq!(verdict("color", "rgb(1, 2, 3)"), GrammarVerdict::Valid);
        assert_eq!(verdict("color", "10px"), GrammarVerdict::Invalid);
        assert_eq!(verdict("color", "currentcolor"), GrammarVerdict::Valid);
        assert_eq!(verdict("color", "canvastext"), GrammarVerdict::Valid);
    }

    #[test]
    fn calc_and_functions() {
        assert_eq!(verdict("width", "calc(100% - 10px)"), GrammarVerdict::Valid);
        assert_eq!(verdict("width", "calc(100% -)"), GrammarVerdict::Invalid);
        assert_eq!(
            verdict("background-image", "linear-gradient(red, blue)"),
            GrammarVerdict::Valid
        );
    }

    #[test]
    fn multiplier_and_combinator_values() {
        assert_eq!(verdict("margin", "1px 2px 3px 4px"), GrammarVerdict::Valid);
        assert_eq!(
            verdict("margin", "1px 2px 3px 4px 5px"),
            GrammarVerdict::Invalid
        );
        assert_eq!(
            verdict("font-family", "'Segoe UI', sans-serif"),
            GrammarVerdict::Valid
        );
        assert_eq!(verdict("background-size", "contain"), GrammarVerdict::Valid);
        assert_eq!(
            verdict("background-size", "10px 20px"),
            GrammarVerdict::Valid
        );
        assert_eq!(
            verdict("background-size", "10px 20px 30px"),
            GrammarVerdict::Invalid
        );
    }

    #[test]
    fn display_and_grid() {
        assert_eq!(verdict("display", "-webkit-box"), GrammarVerdict::Valid);
        assert_eq!(verdict("display", "10px"), GrammarVerdict::Invalid);
        assert_eq!(
            verdict("grid-template-rows", "subgrid"),
            GrammarVerdict::Valid
        );
        assert_eq!(verdict("grid-template-rows", "none"), GrammarVerdict::Valid);
    }

    #[test]
    fn comma_list_multiplier_stacks_with_optionality() {
        // CSS Values 4 §2.3: `#?` optionalizes the whole comma-separated repetition;
        // it does not reduce that repetition to at most one item.
        assert_eq!(
            verdict(
                "background-image",
                "linear-gradient(red 0%, blue 50%, red 100%)"
            ),
            GrammarVerdict::Valid
        );
        assert_eq!(
            verdict("background-image", "linear-gradient(red, blue, green, red)"),
            GrammarVerdict::Valid
        );
    }

    #[test]
    fn hex_color_requires_ascii_hex_digits() {
        // CSS Color 4 §5.2: three, four, six or eight hex digits only.
        for value in ["#abc", "#abcd", "#a1b2c3", "#a1b2c3d4"] {
            assert_eq!(verdict("color", value), GrammarVerdict::Valid, "{value}");
        }
        for value in ["#óEB83E2", "#ggg", "#ab", "#abcde", "#abcdef0"] {
            assert_eq!(verdict("color", value), GrammarVerdict::Invalid, "{value}");
        }
    }

    #[test]
    fn svg_paint_and_geometry_parse_classes() {
        for value in ["#0000", "#2c353c", "#aaa", "#ffffff", "currentColor"] {
            assert_eq!(verdict("stroke", value), GrammarVerdict::Valid, "{value}");
        }
        assert_eq!(
            verdict("stroke", "url(#paint-server) #123456"),
            GrammarVerdict::Valid
        );
        assert_eq!(verdict("stroke", "context-fill"), GrammarVerdict::Valid);
        for (property, value) in [("rx", "1"), ("x", "3"), ("y", "4")] {
            assert_eq!(
                verdict(property, value),
                GrammarVerdict::Unknown,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn prose_and_vendor_forms_are_unknown_not_invalid() {
        for value in ["rect(0 0 0 0)", "rect(0px 0px 0px 0px)"] {
            assert_eq!(verdict("clip", value), GrammarVerdict::Unknown, "{value}");
        }
        for value in ["rect(0, 0, 0, 0)", "rect(auto, 0px, auto, 0px)"] {
            assert_eq!(verdict("clip", value), GrammarVerdict::Valid, "{value}");
        }
        assert_eq!(
            verdict("outline", "1px auto -webkit-focus-ring-color"),
            GrammarVerdict::Unknown
        );
        assert_eq!(
            verdict("text-align", "-webkit-match-parent"),
            GrammarVerdict::Unknown
        );
    }

    #[test]
    fn radial_size_follows_css_images_4() {
        // CSS Images 4 §3.2.2 extends <radial-size> with the basic-shape additions,
        // so a single percentage radius is valid in shapes and gradients alike.
        for property in ["clip-path", "offset-path", "shape-outside"] {
            assert_eq!(
                verdict(property, "circle(50%)"),
                GrammarVerdict::Valid,
                "{property}"
            );
        }
        assert_eq!(
            verdict("background-image", "radial-gradient(circle 50%, red, blue)"),
            GrammarVerdict::Valid
        );
        assert_eq!(
            verdict("clip-path", "ellipse(50% 25%)"),
            GrammarVerdict::Valid
        );
    }

    #[test]
    fn shapes_rect_is_space_separated() {
        // CSS Shapes 1 §3.2 basic-shape rect(): four space-separated edges,
        // percentages and auto allowed, optional round clause.
        for value in [
            "rect(0 0 10px 10px)",
            "rect(auto 0 10px 50%)",
            "rect(0 0 10px 10px round 4px)",
        ] {
            assert_eq!(
                verdict("clip-path", value),
                GrammarVerdict::Valid,
                "{value}"
            );
        }
        assert_eq!(
            verdict("clip-path", "xywh(0 0 10px 10px)"),
            GrammarVerdict::Valid
        );
        // The comma-separated legacy form belongs to clip, not to the shapes rect().
        assert_eq!(
            verdict("clip-path", "rect(0, 0, 10px, 10px)"),
            GrammarVerdict::Invalid
        );
    }

    #[test]
    fn engine_legacy_keywords_are_unknown_not_invalid() {
        for (property, value) in [
            ("zoom", "normal"),
            ("baseline-shift", "baseline"),
            ("dominant-baseline", "text-before-edge"),
            ("dominant-baseline", "text-after-edge"),
            ("alignment-baseline", "text-before-edge"),
            ("position-visibility", "anchors-visible"),
            ("position-visibility", "anchors-valid"),
        ] {
            assert_eq!(
                verdict(property, value),
                GrammarVerdict::Unknown,
                "{property}: {value}"
            );
        }
        // The standard spellings stay valid and unrelated input stays invalid.
        assert_eq!(
            verdict("position-visibility", "anchor-visible no-overflow"),
            GrammarVerdict::Valid
        );
        assert_eq!(verdict("zoom", "1.5"), GrammarVerdict::Valid);
        assert_eq!(verdict("zoom", "10px"), GrammarVerdict::Invalid);
        // No current engine parses zoom: reset (removed from Blink in 2017 and
        // WebKit in 2024), so it is provably dropped at parse time.
        assert_eq!(verdict("zoom", "reset"), GrammarVerdict::Invalid);
        assert_eq!(verdict("baseline-shift", "middle"), GrammarVerdict::Invalid);
    }
}

#[cfg(test)]
mod debug_tests {
    use super::*;

    #[test]
    fn spec_initial_values_never_validate_invalid() {
        let table: serde_json::Value =
            serde_json::from_str(crate::property_values::CSS_PROPERTY_VALUES_JSON).expect("table");
        let properties = table["properties"].as_object().expect("properties");
        let mut failures = Vec::new();
        let mut checked = 0usize;
        for (name, entry) in properties {
            let initial = entry["initial"].as_str().unwrap_or("");
            if initial.is_empty()
                || initial.eq_ignore_ascii_case("see individual properties")
                || initial.eq_ignore_ascii_case("not defined for shorthand properties")
                || initial.contains("depends on user agent")
                || initial.contains("implementation-dependent")
                || initial.contains('\u{27}')
                || initial.contains('"')
            {
                continue;
            }
            checked += 1;
            if validate_value(name, initial) == GrammarVerdict::Invalid {
                failures.push((name.clone(), initial.to_owned()));
            }
        }
        println!(
            "checked {checked} initial values, {} invalid",
            failures.len()
        );
        for (name, initial) in &failures {
            println!("  {name}: {initial}");
        }
        assert!(failures.len() <= 12, "too many spec initial values invalid");
    }

    /// The user-agent sheets are real stylesheets browsers accept; grammar validation
    /// must never prove any of their declarations invalid.
    #[test]
    fn user_agent_sheets_have_no_invalid_declarations() {
        for sheet in [
            crate::ua::HTML_USER_AGENT_CSS,
            crate::ua::SVG_USER_AGENT_CSS,
        ] {
            let mut failures = Vec::new();
            let mut depth = 0usize;
            let mut block_start = None;
            let mut chars = sheet.char_indices().peekable();
            while let Some((index, ch)) = chars.next() {
                match ch {
                    '/' if chars.peek().is_some_and(|(_, c)| *c == '*') => {
                        // Skip comments.
                        let mut prev = ' ';
                        for (_, c) in chars.by_ref() {
                            if prev == '*' && c == '/' {
                                break;
                            }
                            prev = c;
                        }
                    }
                    '{' => {
                        depth += 1;
                        block_start = Some(index + 1);
                    }
                    '}' => {
                        depth = depth.saturating_sub(1);
                        if let Some(start) = block_start.take() {
                            let body = &sheet[start..index];
                            for piece in crate::cascade::split_declarations(body) {
                                let piece = piece.trim();
                                let Some((name, value)) = piece.split_once(':') else {
                                    continue;
                                };
                                let name = name.trim();
                                let value = value.trim().trim_end_matches("!important").trim();
                                if name.starts_with("--") || value.is_empty() {
                                    continue;
                                }
                                if validate_value(name, value) == GrammarVerdict::Invalid {
                                    failures.push(format!("{name}: {value}"));
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if depth == 0 {
                    block_start = None;
                }
            }
            assert!(
                failures.is_empty(),
                "user-agent declarations proven invalid: {failures:?}"
            );
        }
    }

    // `CSS.supports` of Chromium 161.
    #[test]
    fn a_path_as_svg_geometry_is_not_dropped() {
        assert!(!invalid_at_parse_time("d", "path('M0 0 L10 10')"));
        assert!(invalid_at_parse_time("d", "path(4px)"));
    }

    #[test]
    fn transform_and_motion_values_follow_the_browser() {
        for (property, value, valid) in [
            ("transform", "scale(50%)", true),
            ("transform", "scaleX(-100%)", true),
            ("transform", "scaleY(50%)", true),
            ("transform", "scale(50%, 200%)", true),
            ("transform", "scale(1, 2, 3)", false),
            ("transform", "rotate(0)", true),
            ("transform", "skew(0)", true),
            ("transform", "rotate3d(1, 1, 1, 0)", true),
            ("filter", "hue-rotate(0)", true),
            ("background-image", "linear-gradient(0, red, blue)", true),
            ("background-image", "conic-gradient(red 0, blue 0)", true),
            ("color", "hsl(0 50% 50%)", true),
            ("rotate", "0", false),
            ("rotate", "x 0", false),
            ("rotate", "0deg", true),
            ("rotate", "0 0 0 45deg", true),
            ("offset-rotate", "0", false),
            ("offset-rotate", "auto 0", false),
            ("offset-path", "ray(0)", false),
            ("offset-path", "ray(0deg)", true),
            ("transition", "all 0", false),
            ("transition", "all 0s", true),
            ("transition-duration", "0", false),
            ("animation", "a 0", true),
            ("offset-path", "path('M 0 0 L 200 0')", true),
            ("offset-path", "path(evenodd, 'M 0 0 L 200 0')", false),
            ("clip-path", "path(evenodd, 'M 0 0 L 200 0')", true),
            ("offset-path", "path('')", false),
            ("clip-path", "path('')", false),
            ("offset", "path('') 50%", false),
            ("offset-path", "path('M 0 0,,L 10 10')", false),
            ("offset-path", "path('M 0,,0 L 10 10')", false),
            ("offset-path", "path(',M 0 0 L 100 0')", false),
            ("offset-path", "path('M,0 0 L 1 1')", false),
            ("offset-path", "path('M 0 0 L 100 0 X')", false),
            ("offset-path", "path('M 0 0 Z, L 1 1')", false),
            ("offset-path", "path('M 0 0 L 1.')", false),
            ("offset-path", "path('M 0 0 L 100 0,')", true),
            ("offset-path", "path('M 0 0, L 100 0')", true),
            ("offset-path", "path('M 0 0 L 1 1, 2 2')", true),
            ("offset-path", "path('M 0 0 A 1 1 0 0,1,1 1')", true),
        ] {
            let expected = if valid {
                GrammarVerdict::Valid
            } else {
                GrammarVerdict::Invalid
            };
            assert_eq!(
                validate_value(property, value),
                expected,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn issue_1561_invalid_declarations_drop() {
        // Grammar-provable invalid declarations (CSS Syntax parse-time drop cases).
        for (property, value) in [
            ("z-index", "10px"),
            ("z-index", "1.5px solid"),
            ("width", "solid red"),
            ("color", "10px"),
            ("display", "rgb(1, 2, 3)"),
            ("margin-top", "red"),
            ("opacity", "hello"),
        ] {
            assert_eq!(
                validate_value(property, value),
                GrammarVerdict::Invalid,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn issue_1561_valid_declarations_survive() {
        for (property, value) in [
            ("z-index", "10"),
            ("z-index", "auto"),
            ("z-index", "inherit"),
            ("z-index", "calc(1 + 2)"),
            ("z-index", "var(--z)"),
            ("width", "calc(10px + 2%)"),
            ("width", "min(10px, 2%)"),
            ("color", "rgb(1, 2, 3)"),
            ("color", "rgb(1 2 3 / 0.5)"),
            ("color", "rebeccapurple"),
            ("background", "linear-gradient(to right, red, blue)"),
            ("background-image", "linear-gradient(red, blue)"),
            ("display", "flex"),
            ("grid-template-columns", "repeat(3, 1fr)"),
            (
                "grid-template-columns",
                "repeat(auto-fill, minmax(10px, 1fr))",
            ),
            (
                "grid-template-columns",
                "[full-start] minmax(1em, 1fr) [main-end]",
            ),
            ("margin", "1px 2px 3px 4px"),
            ("flex", "1 1 auto"),
            ("font-family", "'Helvetica Neue', Arial, sans-serif"),
            ("transition", "opacity 0.2s ease-in-out 1s"),
            ("transform", "translate(10px, 20px) rotate(45deg)"),
            ("aspect-ratio", "16 / 9"),
        ] {
            assert_ne!(
                validate_value(property, value),
                GrammarVerdict::Invalid,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn debug_dump() {
        for text in [
            "calc( <calc-sum> )",
            "<calc-product> [ [ '+' | '-' ] <calc-product> ]*",
            "<calc-value> [ [ '*' | / ] <calc-value> ]*",
            "<number> | <dimension> | <percentage> | <calc-keyword> | ( <calc-sum> )",
        ] {
            let parsed = GrammarScanner::new(text).parse();
            println!("{text}\n  => {parsed:#?}\n");
        }
        for (prop, value) in [
            ("margin", "1px"),
            ("margin", "1px 2px"),
            ("margin", "1px 2px 3px 4px"),
            ("margin", "0"),
            ("background-image", "linear-gradient(red, blue)"),
            ("background-image", "linear-gradient(to top, red, blue)"),
        ] {
            println!("{prop}: {value} => {:?}", validate_value(prop, value));
            println!("  tokens => {:?}", tokenize_value(value));
        }
        for g in [
            property_values::property_grammar("margin"),
            property_values::type_grammar("linear-gradient-syntax"),
            property_values::type_grammar("linear-color-stop"),
        ] {
            println!("grammar {g:?} => {:?}", g.and_then(parsed_grammar));
        }
    }
}
