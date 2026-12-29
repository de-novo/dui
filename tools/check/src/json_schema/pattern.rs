//! JavaScript regular expressions with the `u` flag, as JSON Schema reads them: `\s` and `.`
//! have JavaScript's meaning, and `(?!…)` works. Syntax that no schema of dui uses is an error.
use std::{collections::BTreeSet, iter::Peekable, str::Chars};

const NEWLINES: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];
const SYNTAX: &str = r"^$\.*+?()[]{}|/";

#[derive(Debug)]
enum Node {
    Start,
    End,
    /// One character. The flag inverts the set.
    One(bool, Vec<Item>),
    Not(Box<Node>),
    Any(Vec<Node>),
    All(Vec<Node>),
    Repeat(Box<Node>, usize, usize),
}
#[derive(Debug)]
enum Item {
    Range(char, char),
    Space(bool),
}
impl Item {
    fn has(&self, c: char) -> bool {
        match self {
            Self::Range(from, to) => (*from..=*to).contains(&c),
            Self::Space(inside) => {
                *inside == ((c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
            }
        }
    }
}

struct Parser<'a> {
    text: Peekable<Chars<'a>>,
}
type Parsed<T> = Result<T, String>;
impl Parser<'_> {
    fn eat(&mut self, c: char) -> bool {
        self.text.next_if_eq(&c).is_some()
    }
    fn next(&mut self) -> Parsed<char> {
        self.text.next().ok_or_else(|| "it ends early".to_owned())
    }
    fn need(&mut self, c: char) -> Parsed<()> {
        let found = self.next()?;
        (found == c)
            .then_some(())
            .ok_or_else(|| format!("expected {c:?} instead of {found:?}"))
    }
    fn any(&mut self) -> Parsed<Node> {
        let mut choices = vec![self.all()?];
        while self.eat('|') {
            choices.push(self.all()?);
        }
        Ok(Node::Any(choices))
    }
    fn all(&mut self) -> Parsed<Node> {
        let mut parts = Vec::new();
        while self.text.peek().is_some_and(|c| !matches!(c, '|' | ')')) {
            let node = self.atom()?;
            let (min, max) = match self.text.peek() {
                Some('*') => (0, usize::MAX),
                Some('+') => (1, usize::MAX),
                Some('?') => (0, 1),
                Some('{') => {
                    self.next()?;
                    let min = self.number()?;
                    let max = match self.eat(',') {
                        false => min,
                        true if self.text.peek() == Some(&'}') => usize::MAX,
                        true => self.number()?,
                    };
                    if min > max || self.text.peek() != Some(&'}') {
                        return Err("invalid repetition".into());
                    }
                    (min, max)
                }
                _ => {
                    parts.push(node);
                    continue;
                }
            };
            if matches!(node, Node::Start | Node::End | Node::Not(_)) {
                return Err("an assertion cannot repeat".into());
            }
            self.next()?;
            parts.push(Node::Repeat(Box::new(node), min, max));
        }
        Ok(Node::All(parts))
    }
    fn number(&mut self) -> Parsed<usize> {
        let mut digits = String::new();
        while let Some(c) = self.text.next_if(char::is_ascii_digit) {
            digits.push(c);
        }
        digits.parse().map_err(|_| "invalid repetition".to_owned())
    }
    fn atom(&mut self) -> Parsed<Node> {
        Ok(match self.next()? {
            '^' => Node::Start,
            '$' => Node::End,
            '.' => Node::One(true, NEWLINES.map(|c| Item::Range(c, c)).into()),
            '\\' => Node::One(false, vec![self.escape(false)?]),
            '[' => self.set()?,
            '(' => {
                let not = if self.eat('?') {
                    match self.next()? {
                        '!' => true,
                        ':' => false,
                        c => return Err(format!("unsupported group (?{c}")),
                    }
                } else {
                    false
                };
                let inner = self.any()?;
                self.need(')')?;
                if not {
                    Node::Not(Box::new(inner))
                } else {
                    inner
                }
            }
            c if SYNTAX.contains(c) && c != '/' => return Err(format!("unexpected {c:?}")),
            c => Node::One(false, vec![Item::Range(c, c)]),
        })
    }
    fn set(&mut self) -> Parsed<Node> {
        let inverted = self.eat('^');
        let mut items = Vec::new();
        while !self.eat(']') {
            let item = self.member()?;
            let Item::Range(from, _) = item else {
                items.push(item);
                if self.eat('-') {
                    // JavaScript allows no range from a class. A last dash is a plain one.
                    if self.text.peek() != Some(&']') {
                        return Err("invalid range".into());
                    }
                    items.push(Item::Range('-', '-'));
                }
                continue;
            };
            if self.text.peek() == Some(&'-') {
                self.next()?;
                if self.text.peek() == Some(&']') {
                    items.extend([item, Item::Range('-', '-')]);
                    continue;
                }
                match self.member()? {
                    Item::Range(to, _) if from <= to => items.push(Item::Range(from, to)),
                    Item::Range(..) | Item::Space(_) => return Err("invalid range".into()),
                }
            } else {
                items.push(item);
            }
        }
        Ok(Node::One(inverted, items))
    }
    fn member(&mut self) -> Parsed<Item> {
        match self.next()? {
            '\\' => self.escape(true),
            c => Ok(Item::Range(c, c)),
        }
    }
    fn escape(&mut self, in_set: bool) -> Parsed<Item> {
        let length = match self.next()? {
            's' => return Ok(Item::Space(true)),
            'S' => return Ok(Item::Space(false)),
            'u' => 4,
            'x' => 2,
            c if SYNTAX.contains(c) || (in_set && c == '-') => return Ok(Item::Range(c, c)),
            c => return Err(format!("unsupported escape \\{c}")),
        };
        let digits: String = self.text.by_ref().take(length).collect();
        let code = u32::from_str_radix(&digits, 16).ok();
        let c = code.filter(|_| digits.len() == length && !digits.starts_with('+'));
        let c = c.and_then(char::from_u32).ok_or("invalid escape")?;
        Ok(Item::Range(c, c))
    }
}

type Places = BTreeSet<usize>;
/// Where the node can end when it starts at one of these places.
fn ends(node: &Node, text: &[char], starts: Places) -> Places {
    match node {
        Node::Start => starts.into_iter().filter(|at| *at == 0).collect(),
        Node::End => starts.into_iter().filter(|at| *at == text.len()).collect(),
        Node::One(inverted, items) => {
            let has = |c: char| items.iter().any(|item| item.has(c)) != *inverted;
            let starts = starts.into_iter();
            let starts = starts.filter(|at| text.get(*at).is_some_and(|c| has(*c)));
            starts.map(|at| at + 1).collect()
        }
        Node::Not(inner) => {
            let free = |at: &usize| ends(inner, text, Places::from([*at])).is_empty();
            starts.into_iter().filter(free).collect()
        }
        Node::Any(choices) => choices
            .iter()
            .flat_map(|choice| ends(choice, text, starts.clone()))
            .collect(),
        Node::All(parts) => parts
            .iter()
            .fold(starts, |starts, part| ends(part, text, starts)),
        Node::Repeat(inner, min, max) => {
            let mut last = starts;
            for _ in 0..*min {
                last = ends(inner, text, last);
            }
            let mut all = last.clone();
            for _ in *min..*max {
                last = ends(inner, text, last);
                last.retain(|at| all.insert(*at));
                if last.is_empty() {
                    break;
                }
            }
            all
        }
    }
}

#[derive(Debug)]
pub struct Pattern(Node);
impl Pattern {
    pub fn new(source: &str) -> Parsed<Self> {
        let mut parser = Parser {
            text: source.chars().peekable(),
        };
        let node = parser.any();
        let node = node.and_then(|node| match parser.text.next() {
            None => Ok(node),
            Some(c) => Err(format!("unexpected {c:?}")),
        });
        node.map(Self)
            .map_err(|error| format!("pattern {source:?}: {error}"))
    }
    pub fn is_match(&self, text: &str) -> bool {
        let text: Vec<char> = text.chars().collect();
        !ends(&self.0, &text, (0..=text.len()).collect()).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::Pattern;

    #[test]
    fn patterns_match_like_javascript() {
        for (source, yes, no) in [
            ("b", vec!["abc"], vec!["", "ac"]),
            ("^a|b$", vec!["ax", "xb"], vec!["xa", "bx"]),
            ("^[a-c]{2,3}$", vec!["ab", "abc"], vec!["a", "abca", "ad"]),
            ("^(ab?){2}$", vec!["aa", "aba", "abab"], vec!["a", "aaa"]),
            ("^x{2,}[+-]?$", vec!["xx", "xxx-"], vec!["x", "xx+-"]),
            (r"^.$", vec!["é", "😀", "\u{85}"], vec!["\n", "\u{2028}"]),
            (r"^\s$", vec!["\u{a0}", "\u{feff}"], vec!["\u{85}", "a"]),
            (
                r"^[^\s\u0000-\u001f\x7f]+$",
                vec!["a가"],
                vec!["a b", "\u{7f}"],
            ),
            (
                r"^(?!/)(?!.*\.\.)[^\\]+$",
                vec!["a/b."],
                vec!["/a", "a..b", r"a\"],
            ),
            (r"^(\.|(?!a).+)$", vec![".", "ba"], vec!["", "a", "ab"]),
            ("^()*$", vec![""], vec!["a"]),
        ] {
            let pattern = Pattern::new(source).expect(source);
            for text in yes {
                assert!(pattern.is_match(text), "{source} {text:?}");
            }
            for text in no {
                assert!(!pattern.is_match(text), "{source} {text:?}");
            }
        }
    }

    #[test]
    fn unsupported_syntax_is_an_error() {
        for source in [
            "(", ")", "a)", "[a", "*", "a**", "a+?", "a{2", "a{3,2}", "{", "]", "^*", "(?!a)*",
            "(?=a)", "(?<n>a)", r"\d", r"\-", r"\", r"\u12", "[b-a]", r"[a-\s]",
        ] {
            assert!(Pattern::new(source).is_err(), "{source}");
        }
    }
}
