//! Selectors against the live document (Selectors standard, level 4). A form that is no selector is
//! an error of the page. One that has no rule here is refused by name.
use super::value::Answer;
use super::{DOCUMENT, Dom, missing};
use dui_css::supports::SupportFact;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Joined {
    Inside,
    Child,
    Next,
    After,
}
#[derive(Debug)]
enum Part {
    Type(String),
    Id(String),
    Class(String),
    Attribute {
        name: String,
        /// The operator and the text, and whether small and capital letters are the same.
        value: Option<(char, String, bool)>,
    },
    Is(List),
    /// `Is` that adds nothing to the specificity.
    Where(List),
    Not(List),
    /// Each selector starts with how it is joined to the element.
    Has(Vec<(Joined, Selector)>),
    /// `an+b`, from the end, among the same type, of a list.
    Nth(i32, i32, bool, bool, Option<List>),
    Lang(Vec<String>),
    State(String),
    /// A pseudo-element, which is no element.
    Element(String),
    /// The host of the shadow tree that the selector belongs to, if it matches the list.
    Host(Option<List>),
    /// `:host-context()`.
    Around,
}
/// The compounds from the last one to the first one, each with how the next one is joined to it.
#[derive(Debug)]
struct Selector(Vec<(Vec<Part>, Joined)>);
#[derive(Debug)]
pub struct List(Vec<Selector>);

const STATES: &str = " active any-link autofill checked default defined disabled empty enabled \
    first-child first-of-type focus focus-visible focus-within fullscreen hover in-range \
    indeterminate invalid last-child last-of-type link modal only-child only-of-type open optional \
    out-of-range picture-in-picture placeholder-shown popover-open read-only read-write required \
    root scope target user-invalid user-valid valid visited ";
/// What Chromium has beside these names. None if that was not measured.
fn in_chromium(selector: &str) -> Option<bool> {
    match dui_css::supports::evaluate_supports(&format!("selector({selector})")) {
        SupportFact::Yes => Some(true),
        SupportFact::No => Some(false),
        SupportFact::Unknown => None,
    }
}
const ELEMENTS: &str = " after backdrop before cue file-selector-button first-letter first-line \
    marker placeholder selection view-transition ";

struct Reader<'a> {
    whole: &'a str,
    rest: &'a str,
}
pub fn parse(text: &str) -> Answer<List> {
    let mut reader = Reader {
        whole: text,
        rest: text,
    };
    let list = reader.list(false)?;
    if reader.rest.is_empty() {
        Ok(list)
    } else {
        reader.wrong()
    }
}

impl Reader<'_> {
    fn wrong<T>(&self) -> Answer<T> {
        Err(format!(
            "SyntaxError: '{}' is not a valid selector.",
            self.whole
        ))
    }
    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }
    fn take(&mut self, wanted: char) -> bool {
        let after = self.rest.strip_prefix(wanted);
        self.rest = after.unwrap_or(self.rest);
        after.is_some()
    }
    /// Skips spaces and comments. True if there were any.
    fn space(&mut self) -> bool {
        let before = self.rest.len();
        loop {
            self.rest = self.rest.trim_ascii_start();
            let Some(comment) = self.rest.strip_prefix("/*") else {
                break;
            };
            self.rest = comment.split_once("*/").map_or("", |(_, after)| after);
        }
        before != self.rest.len()
    }
    fn escaped(&mut self) -> Option<char> {
        let hex = self
            .rest
            .chars()
            .take(6)
            .take_while(char::is_ascii_hexdigit)
            .count();
        if hex == 0 {
            let c = self.peek().filter(|c| *c != '\n')?;
            self.rest = &self.rest[c.len_utf8()..];
            return Some(c);
        }
        let code = u32::from_str_radix(&self.rest[..hex], 16).ok()?;
        self.rest = &self.rest[hex..];
        if self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.rest = &self.rest[1..];
        }
        Some(
            char::from_u32(code)
                .filter(|c| *c != '\0')
                .unwrap_or('\u{fffd}'),
        )
    }
    fn name(&mut self) -> Answer<String> {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c == '\\' {
                self.rest = &self.rest[1..];
                match self.escaped() {
                    Some(c) => out.push(c),
                    None => return self.wrong(),
                }
            } else if c.is_ascii_alphanumeric() || c == '-' || c == '_' || !c.is_ascii() {
                out.push(c);
                self.rest = &self.rest[c.len_utf8()..];
            } else {
                break;
            }
        }
        if out.is_empty() {
            self.wrong()
        } else {
            Ok(out)
        }
    }
    /// A name that does not start with a digit.
    fn word(&mut self) -> Answer<String> {
        let mut start = self.rest.strip_prefix('-').unwrap_or(self.rest).chars();
        if start.next().is_none_or(|c| c.is_ascii_digit()) {
            return self.wrong();
        }
        self.name()
    }
    fn text(&mut self) -> Answer<String> {
        let Some(quote) = self.peek().filter(|c| "\"'".contains(*c)) else {
            return self.word();
        };
        self.rest = &self.rest[1..];
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.rest = &self.rest[c.len_utf8()..];
            match c {
                _ if c == quote => return Ok(out),
                '\n' => return self.wrong(),
                '\\' if self.take('\n') => {}
                '\\' => out.extend(self.escaped()),
                _ => out.push(c),
            }
        }
        Ok(out)
    }

    /// A list up to its end or to a closing bracket. A forgiving one drops what is no selector.
    fn list(&mut self, forgiving: bool) -> Answer<List> {
        let mut all = Vec::new();
        self.space();
        if forgiving && self.peek().is_none_or(|c| c == ')') {
            return Ok(List(all));
        }
        loop {
            let start = self.rest;
            match self.selector() {
                Ok(selector) => all.push(selector),
                Err(error) if forgiving && error.starts_with("SyntaxError") => {
                    self.rest = start;
                    self.skip();
                }
                Err(error) => return Err(error),
            }
            if !self.take(',') {
                return Ok(List(all));
            }
        }
    }
    /// Skips to the comma or bracket that ends one selector.
    fn skip(&mut self) {
        let mut depth = 0;
        while let Some(c) = self.peek() {
            match c {
                '(' | '[' => depth += 1,
                ')' if depth == 0 => return,
                ')' | ']' => depth -= 1,
                ',' if depth == 0 => return,
                _ => {}
            }
            self.rest = &self.rest[c.len_utf8()..];
        }
    }
    fn joined(&mut self) -> Option<Joined> {
        let joined = match self.peek()? {
            '>' => Joined::Child,
            '+' => Joined::Next,
            '~' => Joined::After,
            _ => return None,
        };
        self.rest = &self.rest[1..];
        self.space();
        Some(joined)
    }
    fn selector(&mut self) -> Answer<Selector> {
        self.space();
        let mut all = vec![(self.compound()?, Joined::Inside)];
        loop {
            let space = self.space();
            if self.peek().is_none_or(|c| ",)".contains(c)) {
                all.reverse();
                return Ok(Selector(all));
            }
            let Some(joined) = self.joined().or(space.then_some(Joined::Inside)) else {
                return self.wrong();
            };
            all.push((self.compound()?, joined));
        }
    }
    fn compound(&mut self) -> Answer<Vec<Part>> {
        let mut parts = Vec::new();
        match self.peek() {
            Some('*') => {
                self.rest = &self.rest[1..];
                parts.push(Part::Type("*".into()));
            }
            Some(c) if !"#.[:".contains(c) => parts.push(Part::Type(self.word()?)),
            _ => {}
        }
        if self.rest.starts_with('|') {
            return missing(&format!("selector with a namespace: {}", self.whole));
        }
        while let Some(c) = self.peek().filter(|c| "#.[:".contains(*c)) {
            self.rest = &self.rest[1..];
            parts.push(match c {
                '#' => Part::Id(self.name()?),
                '.' => Part::Class(self.word()?),
                '[' => self.attribute()?,
                _ => self.pseudo()?,
            });
        }
        if parts.is_empty() {
            self.wrong()
        } else {
            Ok(parts)
        }
    }
    fn attribute(&mut self) -> Answer<Part> {
        self.space();
        if self.rest.starts_with("*|") {
            self.rest = &self.rest[2..];
        }
        let name = self.word()?;
        self.space();
        if self.take(']') {
            return Ok(Part::Attribute { name, value: None });
        }
        let operator = self.peek().unwrap_or(' ');
        if operator != '=' {
            self.rest = &self.rest[operator.len_utf8().min(self.rest.len())..];
        }
        if !"=~|^$*".contains(operator) || !self.take('=') {
            return self.wrong();
        }
        self.space();
        let text = self.text()?;
        self.space();
        // HTML compares the values of these attributes without case.
        let mut loose = [
            "type", "rel", "lang", "dir", "media", "method", "charset", "align",
        ]
        .iter()
        .any(|own| name.eq_ignore_ascii_case(own));
        if let Some(flag) = self.peek().filter(|c| "iIsS".contains(*c)) {
            self.rest = &self.rest[1..];
            loose = flag.eq_ignore_ascii_case(&'i');
            self.space();
        }
        if !self.take(']') && !self.rest.is_empty() {
            return self.wrong();
        }
        let value = Some((operator, text, loose));
        Ok(Part::Attribute { name, value })
    }
    fn pseudo(&mut self) -> Answer<Part> {
        let element = self.take(':');
        let name = self.word()?.to_ascii_lowercase();
        if element && name == "slotted" && self.take('(') {
            // It is for no element of its own tree. `computed.rs` knows for which others.
            self.skip();
            if !self.take(')') && !self.rest.is_empty() {
                return self.wrong();
            }
            return Ok(Part::Element(name));
        }
        if element || ["before", "after", "first-line", "first-letter"].contains(&name.as_str()) {
            if matches!(
                name.as_str(),
                "view-transition-group"
                    | "view-transition-group-children"
                    | "view-transition-image-pair"
                    | "view-transition-old"
                    | "view-transition-new"
            ) {
                if !self.take('(') {
                    return self.wrong();
                }
                self.space();
                if !self.take('*') && !self.rest.starts_with('.') {
                    let ident = self.word()?.to_ascii_lowercase();
                    if matches!(
                        ident.as_str(),
                        "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
                    ) {
                        return self.wrong();
                    }
                }
                while self.take('.') {
                    self.word()?;
                }
                self.space();
                if !self.take(')') {
                    return self.wrong();
                }
                return Ok(Part::Element(name));
            }
            let known = ELEMENTS.contains(&format!(" {name} ")) || name.starts_with("-webkit-");
            if known && !self.rest.starts_with('(') {
                return Ok(Part::Element(name));
            }
            let foreign = ["-moz-", "-ms-", "-o-"]
                .iter()
                .any(|own| name.starts_with(own));
            return match in_chromium(&format!("::{name}")) {
                Some(true) => Ok(Part::Element(name)),
                None if !foreign => missing(&format!("selector ::{name}")),
                Some(false) | None => self.wrong(),
            };
        }
        if !self.take('(') {
            let own = match name.as_str() {
                "-webkit-any-link" => "any-link",
                "-webkit-autofill" => "autofill",
                name => name,
            };
            return if STATES.contains(&format!(" {own} ")) {
                Ok(Part::State(own.to_owned()))
            } else if name == "host" {
                Ok(Part::Host(None))
            } else if ["paused", "playing", "muted"].contains(&own)
                || in_chromium(&format!(":{name}")) == Some(true)
            {
                missing(&format!("selector :{name}"))
            } else {
                self.wrong()
            };
        }
        self.space();
        let part = match name.as_str() {
            "is" | "matches" | "-webkit-any" => Part::Is(self.list(true)?),
            "where" => Part::Where(self.list(true)?),
            "not" => Part::Not(self.list(false)?),
            "has" => {
                let mut all = Vec::new();
                loop {
                    self.space();
                    let joined = self.joined().unwrap_or(Joined::Inside);
                    all.push((joined, self.selector()?));
                    if !self.take(',') {
                        break Part::Has(all);
                    }
                }
            }
            "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
                let (a, b) = self.steps()?;
                self.space();
                let kind = name.ends_with("type");
                let of = self.rest.strip_prefix("of").filter(|_| !kind);
                let list = match of {
                    Some(rest) => {
                        self.rest = rest;
                        Some(self.list(false)?)
                    }
                    None => None,
                };
                Part::Nth(a, b, name.contains("last"), kind, list)
            }
            "lang" => {
                let mut all = vec![self.text()?];
                self.space();
                while self.take(',') {
                    self.space();
                    all.push(self.text()?);
                    self.space();
                }
                Part::Lang(all)
            }
            "host" => Part::Host(Some(self.list(false)?)),
            "host-context" => {
                self.skip();
                Part::Around
            }
            "dir" | "state" => {
                return missing(&format!("selector :{name}()"));
            }
            _ => return self.wrong(),
        };
        self.space();
        if self.take(')') || self.rest.is_empty() {
            Ok(part)
        } else {
            self.wrong()
        }
    }
    /// `an+b`, `even`, `odd` or one number.
    fn steps(&mut self) -> Answer<(i32, i32)> {
        let end = self.rest.find(')').unwrap_or(self.rest.len());
        let end = self.rest[..end].find(" of ").unwrap_or(end);
        let text = self.rest[..end].to_ascii_lowercase();
        let text: String = text.split_ascii_whitespace().collect();
        self.rest = &self.rest[end..];
        let number = |text: &str| text.strip_prefix('+').unwrap_or(text).parse::<i32>().ok();
        let found = match (text.as_str(), text.split_once('n')) {
            ("even", _) => Some((2, 0)),
            ("odd", _) => Some((2, 1)),
            (_, Some((a, b))) => {
                let a = match a {
                    "" | "+" => Some(1),
                    "-" => Some(-1),
                    a => number(a),
                };
                let b = if b.is_empty() {
                    Some(0)
                } else {
                    number(b).filter(|_| b.starts_with(['+', '-']))
                };
                a.zip(b)
            }
            (_, None) => number(&text).map(|b| (0, b)),
        };
        found.map_or_else(|| self.wrong(), Ok)
    }
}

impl List {
    /// Whether an element matches one of the selectors.
    pub fn matches(&self, dom: &Dom, id: u32, scope: Option<u32>) -> Answer<bool> {
        self.0.iter().try_fold(
            false,
            |found, one| Ok(found || one.matches(dom, id, scope)?),
        )
    }
}
impl List {
    pub fn is_for_slotted(&self) -> bool {
        self.0.iter().any(|own| own.pseudo() == Some("slotted"))
    }
    /// The specificity of the strongest selector that matches an element or its pseudo-element.
    /// `tree` is the shadow root whose sheet asks.
    pub fn strength(
        &self,
        dom: &Dom,
        id: u32,
        pseudo: Option<&str>,
        tree: Option<u32>,
    ) -> Answer<Option<[u32; 3]>> {
        let mut strongest = None;
        for selector in &self.0 {
            if selector.pseudo() == pseudo && selector.ends(dom, id, 0, tree)? {
                strongest = strongest.max(Some(selector.specificity()));
            }
        }
        Ok(strongest)
    }
    fn specificity(&self) -> [u32; 3] {
        let all = self.0.iter().map(Selector::specificity);
        all.max().unwrap_or_default()
    }
}
impl Selector {
    fn matches(&self, dom: &Dom, id: u32, scope: Option<u32>) -> Answer<bool> {
        Ok(self.pseudo().is_none() && self.ends(dom, id, 0, scope)?)
    }
    /// The pseudo-element that it is for.
    fn pseudo(&self) -> Option<&str> {
        self.0[0].0.iter().find_map(|part| match part {
            Part::Element(name) => Some(name.as_str()),
            Part::Type(_)
            | Part::Id(_)
            | Part::Class(_)
            | Part::Attribute { .. }
            | Part::Is(_)
            | Part::Where(_)
            | Part::Not(_)
            | Part::Has(_)
            | Part::Nth(..)
            | Part::Lang(_)
            | Part::State(_)
            | Part::Host(_)
            | Part::Around => None,
        })
    }
    /// Selectors 4 §17.
    fn specificity(&self) -> [u32; 3] {
        let mut sum = [0; 3];
        for part in self.0.iter().flat_map(|(parts, _)| parts) {
            let own = match part {
                Part::Type(name) => [0, 0, u32::from(name != "*")],
                Part::Element(_) => [0, 0, 1],
                Part::Id(_) => [1, 0, 0],
                Part::Class(_)
                | Part::Attribute { .. }
                | Part::Lang(_)
                | Part::State(_)
                | Part::Host(None)
                | Part::Around => [0, 1, 0],
                Part::Host(Some(list)) => {
                    let [a, b, c] = list.specificity();
                    [a, b + 1, c]
                }
                Part::Is(list) | Part::Not(list) => list.specificity(),
                Part::Where(_) => [0; 3],
                Part::Has(all) => {
                    let all = all.iter().map(|(_, selector)| selector.specificity());
                    all.max().unwrap_or_default()
                }
                Part::Nth(.., list) => {
                    let [a, b, c] = list.as_ref().map(List::specificity).unwrap_or_default();
                    [a, b + 1, c]
                }
            };
            for (sum, own) in sum.iter_mut().zip(own) {
                *sum += own;
            }
        }
        sum
    }
    fn ends(&self, dom: &Dom, id: u32, at: usize, scope: Option<u32>) -> Answer<bool> {
        let (parts, joined) = &self.0[at];
        // A shadow tree finds its host only by the selectors that are for it.
        let is_for_host = |part: &Part| matches!(part, Part::Host(_) | Part::Around);
        let is_host = dom.is_host_of(id, scope);
        if is_host && !parts.iter().any(is_for_host) {
            return Ok(false);
        }
        let host = |root: u32| dom.host(root).filter(|id| dom.is_host_of(*id, scope));
        for part in parts {
            if !part.matches(dom, id, scope)? {
                return Ok(false);
            }
        }
        if at + 1 == self.0.len() {
            return Ok(true);
        }
        let before = |id: u32| {
            std::iter::successors(dom.previous(id), |id| dom.previous(*id))
                .filter(|id| dom.is_element(*id))
        };
        let near: Vec<u32> = match joined {
            // Nothing around the host belongs to its tree.
            Joined::Inside | Joined::Child if is_host => Vec::new(),
            Joined::Inside => {
                let mut all: Vec<_> = dom.ancestors(id).skip(1).collect();
                all.extend(all.last().copied().and_then(host));
                all
            }
            Joined::Child => {
                let parent = dom.parent(id);
                parent
                    .map(|id| host(id).unwrap_or(id))
                    .into_iter()
                    .collect()
            }
            Joined::Next => before(id).take(1).collect(),
            Joined::After => before(id).collect(),
        };
        for id in near.into_iter().filter(|id| dom.is_element(*id)) {
            if self.ends(dom, id, at + 1, scope)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
impl Part {
    fn matches(&self, dom: &Dom, id: u32, scope: Option<u32>) -> Answer<bool> {
        let element = dom.element(id)?;
        let same = |a: &str, b: &str| {
            if dom.is_quirky(id) {
                a.eq_ignore_ascii_case(b)
            } else {
                a == b
            }
        };
        let own = |name: &str| dom.attribute(id, name).ok().flatten();
        Ok(match self {
            Self::Type(name) if name == "*" => true,
            Self::Type(name) if element.is_html() => name.eq_ignore_ascii_case(&element.name),
            Self::Type(name) => *name == element.name,
            Self::Id(wanted) => own("id").is_some_and(|id| same(id, wanted)),
            Self::Class(wanted) => {
                let class = own("class").unwrap_or_default();
                class
                    .split_ascii_whitespace()
                    .any(|class| same(class, wanted))
            }
            Self::Attribute { name, value } => {
                let html = element.is_html();
                let named = |own: &str| {
                    if html {
                        own.eq_ignore_ascii_case(name)
                    } else {
                        own == name
                    }
                };
                let mut all = element.attributes.iter().filter(|a| named(a.local()));
                match value {
                    None => all.next().is_some(),
                    Some((operator, wanted, loose)) => {
                        let html = html && *loose;
                        all.any(|own| compare(*operator, &own.value, wanted, html))
                    }
                }
            }
            Self::Is(list) | Self::Where(list) => list.matches(dom, id, scope)?,
            Self::Not(list) => !list.matches(dom, id, scope)?,
            Self::Has(all) => {
                for (joined, selector) in all {
                    if has(dom, id, *joined, selector)? {
                        return Ok(true);
                    }
                }
                false
            }
            Self::Nth(a, b, last, kind, list) => {
                let mut place = 0;
                let step = |id: &u32| {
                    if *last {
                        dom.next(*id)
                    } else {
                        dom.previous(*id)
                    }
                };
                for other in std::iter::successors(Some(id), step).filter(|id| dom.is_element(*id))
                {
                    let other_element = dom.element(other)?;
                    let counts = match list {
                        Some(list) => list.matches(dom, other, scope)?,
                        None => {
                            !kind
                                || (&other_element.name, &other_element.namespace)
                                    == (&element.name, &element.namespace)
                        }
                    };
                    if other == id && !counts {
                        return Ok(false);
                    }
                    place += i32::from(counts);
                }
                let rest = place - b;
                if *a == 0 {
                    rest == 0
                } else {
                    rest % a == 0 && rest / a >= 0
                }
            }
            Self::Lang(wanted) => {
                let own = dom
                    .ancestors(id)
                    .find_map(|id| dom.attribute(id, "lang").ok().flatten());
                let own = own.unwrap_or_default().to_ascii_lowercase();
                wanted.iter().any(|wanted| {
                    let wanted = wanted.to_ascii_lowercase();
                    let rest = own.strip_prefix(wanted.trim_start_matches("*-"));
                    !own.is_empty()
                        && (wanted == "*"
                            || rest.is_some_and(|r| r.is_empty() || r.starts_with('-')))
                })
            }
            Self::State(name) => state(dom, id, name, scope)?,
            // The selector itself says which pseudo-element it is for.
            Self::Element(_) => true,
            Self::Host(list) => {
                dom.is_host_of(id, scope)
                    && match list {
                        // The host itself is matched from outside.
                        Some(list) => list.matches(dom, id, None)?,
                        None => true,
                    }
            }
            Self::Around => {
                return if dom.is_host_of(id, scope) {
                    missing("selector :host-context()")
                } else {
                    Ok(false)
                };
            }
        })
    }
}
fn compare(operator: char, own: &str, wanted: &str, loose: bool) -> bool {
    let (own, wanted) = if loose {
        (own.to_ascii_lowercase(), wanted.to_ascii_lowercase())
    } else {
        (own.to_owned(), wanted.to_owned())
    };
    let some = !wanted.is_empty();
    match operator {
        '=' => own == wanted,
        '~' => some && own.split_ascii_whitespace().any(|word| word == wanted),
        '|' => own
            .strip_prefix(&wanted)
            .is_some_and(|r| r.is_empty() || r.starts_with('-')),
        '^' => some && own.starts_with(&wanted),
        '$' => some && own.ends_with(&wanted),
        _ => some && own.contains(&wanted),
    }
}
/// Whether something near `id` matches. The first compound of the selector has to be there too.
fn has(dom: &Dom, id: u32, joined: Joined, selector: &Selector) -> Answer<bool> {
    let after =
        std::iter::successors(dom.next(id), |id| dom.next(*id)).filter(|id| dom.is_element(*id));
    let deep = selector.0.len() > 1;
    let starts: Vec<u32> = match joined {
        Joined::Inside => dom.elements_below(id).collect(),
        Joined::Child => dom.elements(id).collect(),
        Joined::Next => after.take(1).collect(),
        Joined::After => after.collect(),
    };
    let mut all = starts.clone();
    if deep && joined != Joined::Inside {
        for start in &starts {
            all.extend(dom.elements_below(*start));
            let next = std::iter::successors(dom.next(*start), |id| dom.next(*id));
            for next in next.filter(|id| dom.is_element(*id)) {
                all.push(next);
                all.extend(dom.elements_below(next));
            }
        }
    }
    for found in all {
        if selector.matches(dom, found, Some(id))?
            && (!deep || starts_in(dom, selector, found, &starts)?)
        {
            return Ok(true);
        }
    }
    Ok(false)
}
/// Whether a match that ends at `id` begins at one of `starts`.
fn starts_in(dom: &Dom, selector: &Selector, id: u32, starts: &[u32]) -> Answer<bool> {
    let mut near = vec![id];
    for (at, (parts, joined)) in selector.0.iter().enumerate() {
        let mut kept = Vec::new();
        for id in near {
            let mut all = parts.iter();
            if all.try_fold(true, |ok, part| {
                Ok::<_, String>(ok && part.matches(dom, id, None)?)
            })? {
                kept.push(id);
            }
        }
        if at + 1 == selector.0.len() {
            return Ok(kept.iter().any(|id| starts.contains(id)));
        }
        near = kept
            .iter()
            .flat_map(|id| {
                let before = std::iter::successors(dom.previous(*id), |id| dom.previous(*id));
                let before = before.filter(|id| dom.is_element(*id));
                match joined {
                    Joined::Inside => dom.ancestors(*id).skip(1).collect::<Vec<_>>(),
                    Joined::Child => dom.parent(*id).into_iter().collect(),
                    Joined::Next => before.take(1).collect(),
                    Joined::After => before.collect(),
                }
            })
            .filter(|id| dom.is_element(*id))
            .collect();
    }
    Ok(false)
}

fn state(dom: &Dom, id: u32, name: &str, scope: Option<u32>) -> Answer<bool> {
    let element = dom.element(id)?;
    let same = |other: u32| {
        dom.element(other)
            .is_ok_and(|e| (&e.name, &e.namespace) == (&element.name, &element.namespace))
    };
    let alone = |back: bool, kind: bool| {
        let step = |id: &u32| {
            if back {
                dom.previous(*id)
            } else {
                dom.next(*id)
            }
        };
        let mut others = std::iter::successors(step(&id), step).filter(|id| dom.is_element(*id));
        !others.any(|id| !kind || same(id))
    };
    let html = |names: &[&str]| element.is_html() && names.contains(&element.name.as_str());
    let link = || {
        (html(&["a", "area"]) && dom.has(id, "href"))
            || (element.name == "a" && dom.has(id, "xlink:href"))
    };
    let can_disable = html(&[
        "button", "input", "select", "textarea", "optgroup", "option", "fieldset",
    ]);
    let edits = || {
        let writable = !dom.has(id, "readonly") && !dom.is_disabled(id);
        let kinds = [
            "checkbox", "radio", "button", "submit", "reset", "image", "hidden", "range", "color",
            "file",
        ];
        let text = html(&["textarea"])
            || (html(&["input"]) && !kinds.contains(&dom.input_type(id).as_str()));
        let editable = dom
            .ancestors(id)
            .find_map(|id| dom.attribute(id, "contenteditable").ok().flatten());
        (text && writable)
            || (!text && editable.is_some_and(|own| !own.eq_ignore_ascii_case("false")))
    };
    Ok(match name {
        "root" => dom.parent(id).is_some_and(|id| {
            let parent = dom.node(id).map(|node| &node.kind);
            matches!(parent, Ok(super::tree::Kind::Document(_)))
        }),
        "scope" => match scope.filter(|id| dom.is_element(*id)) {
            Some(scope) => scope == id,
            None => dom.root_element(DOCUMENT) == Some(id),
        },
        "empty" => dom
            .children(id)
            .all(|id| match dom.node(id).map(super::tree::Node::number) {
                Ok(3) => dom.data(id).is_ok_and(str::is_empty),
                Ok(number) => number == 8,
                Err(_) => true,
            }),
        "first-child" => alone(true, false),
        "last-child" => alone(false, false),
        "only-child" => alone(true, false) && alone(false, false),
        "first-of-type" => alone(true, true),
        "last-of-type" => alone(false, true),
        "only-of-type" => alone(true, true) && alone(false, true),
        "link" | "any-link" => link(),
        "checked" => {
            (dom.is_checkable(id) && dom.is_checked(id))
                || (html(&["option"]) && dom.is_selected(id))
        }
        "indeterminate" => {
            dom.is_indeterminate(id)
                || (html(&["progress"]) && !dom.has(id, "value"))
                || (html(&["input"])
                    && dom.input_type(id) == "radio"
                    && !dom.is_checked(id)
                    && !dom
                        .radio_group(id)?
                        .into_iter()
                        .any(|id| dom.is_checked(id)))
        }
        "disabled" => can_disable && dom.is_disabled(id),
        "enabled" => can_disable && !dom.is_disabled(id),
        "required" => html(&["input", "select", "textarea"]) && dom.has(id, "required"),
        "optional" => html(&["input", "select", "textarea"]) && !dom.has(id, "required"),
        "read-write" => edits(),
        "read-only" => !edits(),
        "placeholder-shown" => {
            html(&["input", "textarea"])
                && dom.has(id, "placeholder")
                && dom.value_of(id)?.is_empty()
        }
        "focus" | "focus-visible" => dom.focused == Some(id),
        "focus-within" => dom
            .focused
            .is_some_and(|own| dom.outside(own).any(|own| own == id)),
        "target" => {
            let hash = dom.address.part("hash");
            hash.len() > 1 && dom.attribute(id, "id")? == Some(&hash[1..])
        }
        "open" => html(&["details", "dialog"]) && dom.has(id, "open"),
        // No pointer is over this page, nothing was visited and nothing was filled in for a user.
        "active" | "autofill" | "fullscreen" | "hover" | "picture-in-picture" | "visited" => false,
        "popover-open" => dom.is_shown(id),
        // Only the worker knows whether a mapped dialog was shown modally.
        "modal" if html(&["dialog"]) && dom.has(id, "open") => {
            return missing(":modal of an open dialog");
        }
        "modal" => false,
        "defined" => {
            !element.is_html()
                || !element.name.contains('-')
                || matches!(element.custom, super::custom::State::Custom(_))
        }
        _ => return missing(&format!("selector :{name}")),
    })
}

#[test]
fn transition_targets_are_pseudo_elements() {
    for target in [
        "old(root)",
        "new(*)",
        "group(card)",
        "image-pair(.slide)",
        "group-children(*.slide)",
    ] {
        let list = parse(&format!("::view-transition-{target}")).expect("valid selector");
        assert!(list.0[0].pseudo().is_some());
    }
    for target in ["old()", "new", "old(a b)", "group(*)junk", "new(23)"] {
        assert!(parse(&format!("::view-transition-{target}")).is_err());
    }
}
