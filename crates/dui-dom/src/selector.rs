//! Selectors that the recorded screens use: compounds of a type, `#id`, `.class`, `[attribute]`
//! and `[attribute=value]`, joined by a space or `>`, in a list. Any other form is refused by
//! name when an element could match it.
use super::nodes::{Element, HTML};
use super::{Dom, missing};

enum Part {
    Type(String),
    Class(String),
    Attribute(String, Option<String>),
    /// A part with no rule here, as written.
    Unknown(String),
}
struct Compound {
    parts: Vec<Part>,
    /// The parent has to match the compound before this one. Otherwise any ancestor.
    child: bool,
}
pub struct Selector(Vec<Compound>);

/// Reads one name or quoted text. None at anything else.
fn name(text: &str) -> Option<(String, &str)> {
    if let Some(quote) = text.chars().next().filter(|c| "\"'".contains(*c)) {
        let (inside, rest) = text[1..].split_once(quote)?;
        return (!inside.contains('\\')).then(|| (inside.to_owned(), rest));
    }
    let mut out = String::new();
    let mut rest = text.chars();
    loop {
        let before = rest.as_str();
        match rest.next() {
            Some(c) if c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii() => out.push(c),
            // An escaped letter or digit starts a code point, which these sheets do not have.
            Some('\\') => out.push(rest.next().filter(|c| !c.is_ascii_hexdigit())?),
            _ => return (!out.is_empty()).then_some((out, before)),
        }
    }
}

/// The text up to the end of a block that starts here, and what follows.
fn block(text: &str) -> (&str, &str) {
    let mut depth = 0;
    let mut quote = None;
    for (at, c) in text.char_indices() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => {
                depth -= 1;
                if depth == 0 {
                    return text.split_at(at + 1);
                }
            }
            (None, _) => {}
        }
    }
    (text, "")
}

impl Selector {
    /// Each selector of a list.
    pub fn list(text: &str) -> Vec<Self> {
        let mut all = Vec::new();
        let mut start = 0;
        let mut at = 0;
        while at < text.len() {
            let rest = &text[at..];
            let step = match rest.as_bytes()[0] {
                b'(' | b'[' => block(rest).0.len(),
                b'\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
                _ => rest.chars().next().map_or(1, char::len_utf8),
            };
            if rest.starts_with(',') {
                all.push(Self::one(&text[start..at]));
                start = at + 1;
            }
            at += step;
        }
        all.push(Self::one(&text[start..]));
        all
    }
    fn one(text: &str) -> Self {
        let mut compounds = vec![Compound {
            parts: Vec::new(),
            child: false,
        }];
        let mut rest = text.trim_ascii();
        while let Some(first) = rest.chars().next() {
            if first.is_ascii_whitespace() || first == '>' {
                let after = rest.trim_ascii_start();
                let child = after.starts_with('>');
                rest = after.strip_prefix('>').unwrap_or(after).trim_ascii_start();
                compounds.push(Compound {
                    parts: Vec::new(),
                    child,
                });
                continue;
            }
            let (part, after) = Self::part(rest).unwrap_or_else(|| {
                let end = rest[1..].find([' ', '>']).map_or(rest.len(), |end| end + 1);
                // A pseudo-class can have an argument with any text.
                let end = rest
                    .find('(')
                    .filter(|open| *open < end)
                    .map_or(end, |open| open + block(&rest[open..]).0.len());
                (Part::Unknown(rest[..end].to_owned()), &rest[end..])
            });
            if let Some(last) = compounds.last_mut() {
                last.parts.push(part);
            }
            rest = after;
        }
        Self(compounds)
    }
    fn part(text: &str) -> Option<(Part, &str)> {
        if let Some(rest) = text.strip_prefix('.') {
            return name(rest).map(|(name, rest)| (Part::Class(name), rest));
        }
        if let Some(rest) = text.strip_prefix('#') {
            return name(rest).map(|(id, rest)| (Part::Attribute("id".into(), Some(id)), rest));
        }
        if let Some(rest) = text.strip_prefix('[') {
            let (attribute, rest) = name(rest.trim_ascii_start())?;
            let rest = rest.trim_ascii_start();
            if let Some(rest) = rest.strip_prefix(']') {
                return Some((Part::Attribute(attribute, None), rest));
            }
            let (value, rest) = name(rest.strip_prefix('=')?.trim_ascii_start())?;
            let rest = rest.trim_ascii_start().strip_prefix(']')?;
            return Some((Part::Attribute(attribute, Some(value)), rest));
        }
        let (tag, rest) = name(text).filter(|_| !text.starts_with(['"', '\'']))?;
        Some((Part::Type(tag), rest))
    }

    /// Whether an element matches. An error if a part without a rule would decide it.
    pub fn matches(&self, dom: &Dom, id: u32) -> Result<bool, String> {
        self.ends_at(dom, id, self.0.len() - 1)
    }
    fn ends_at(&self, dom: &Dom, id: u32, at: usize) -> Result<bool, String> {
        let compound = &self.0[at];
        let element = dom.get(id)?;
        let known = |part: &Part| match part {
            Part::Type(tag) if element.namespace == HTML => tag.eq_ignore_ascii_case(&element.name),
            Part::Type(tag) => *tag == element.name,
            Part::Class(class) => element.has_class(class),
            Part::Attribute(name, None) => element.attribute(name).is_some(),
            Part::Attribute(name, Some(value)) => element.attribute(name) == Some(value.as_str()),
            Part::Unknown(_) => true,
        };
        if compound.parts.is_empty() || !compound.parts.iter().all(known) {
            return Ok(false);
        }
        if at > 0 {
            let mut above = dom.ancestors(id);
            above.remove(0);
            above.retain(|id| dom.get(*id).is_ok());
            above.truncate(if compound.child { 1 } else { above.len() });
            let mut found = false;
            for id in above {
                found = found || self.ends_at(dom, id, at - 1)?;
            }
            if !found {
                return Ok(false);
            }
        }
        for part in &compound.parts {
            if let Part::Unknown(text) = part {
                return missing(&format!("selector {text}"));
            }
        }
        Ok(true)
    }
}

impl Element {
    pub fn classes(&self) -> Vec<&str> {
        let mut all = Vec::new();
        for class in self
            .attribute("class")
            .unwrap_or_default()
            .split_ascii_whitespace()
        {
            if !all.contains(&class) {
                all.push(class);
            }
        }
        all
    }
    fn has_class(&self, class: &str) -> bool {
        self.classes().contains(&class)
    }
}
impl Dom {
    /// The first of these elements that matches a selector of the list.
    pub fn select(&self, elements: &[u32], text: &str) -> Result<Option<u32>, String> {
        let list = Selector::list(text);
        for id in elements {
            for selector in &list {
                if selector.matches(self, *id)? {
                    return Ok(Some(*id));
                }
            }
        }
        Ok(None)
    }
}
