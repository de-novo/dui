//! The rules of style sheets (CSS Syntax 3, CSS Nesting 1, CSS Cascade 5), as far as the computed
//! style of an element depends on them. `dui-css` reads sheets with a C parser, which does not
//! build for WebAssembly.
use super::selector::{self, List};
use dui_css::supports::{SupportFact, evaluate_supports};
use dui_css::syntax::strip_css_comments;
use std::collections::{BTreeMap, BTreeSet};

/// The unconditional quoted imports used by the built sheets. Leave an
/// unrecognized address or condition to the normal refusal in Rules::at.
fn imported(prelude: &str) -> Option<&str> {
    let quote = prelude.chars().next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    let url = prelude.strip_prefix(quote)?.strip_suffix(quote)?;
    (url.starts_with("https://") && !url.contains([quote, '\\', '\r', '\n'])).then_some(url)
}

#[cfg(any(test, target_arch = "wasm32"))]
pub fn imports(text: &str) -> Vec<String> {
    let text = strip_css_comments(text);
    items(&text, false)
        .into_iter()
        .filter_map(|item| {
            if let Item::At(name, prelude, None) = item
                && name.eq_ignore_ascii_case("import")
            {
                return imported(prelude).map(str::to_owned);
            }
            None
        })
        .collect()
}

/// One entry of a sheet or of a block.
#[derive(Debug, PartialEq)]
pub enum Item<'a> {
    Declaration(&'a str, &'a str),
    Rule(&'a str, &'a str),
    /// The name, what follows it and the block.
    At(&'a str, &'a str, Option<&'a str>),
}

/// Where the first of the `stops` is that no string and no bracket hides. The end if there is none.
pub fn find(text: &str, stops: &str) -> usize {
    let mut open = Vec::new();
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => drop(chars.next()),
            '"' | '\'' => {
                while let Some((_, inner)) = chars.next() {
                    match inner {
                        '\\' => drop(chars.next()),
                        '\n' => break,
                        _ if inner == c => break,
                        _ => {}
                    }
                }
            }
            _ if open.is_empty() && stops.contains(c) => return at,
            '(' => open.push(')'),
            '[' => open.push(']'),
            '{' => open.push('}'),
            _ if open.last() == Some(&c) => drop(open.pop()),
            _ => {}
        }
    }
    text.len()
}
/// What is in a block, and what follows it. The block ends at the end of the text at the latest.
fn block(text: &str) -> (&str, &str) {
    let end = find(text, "}");
    (&text[..end], text.get(end + 1..).unwrap_or_default())
}
pub fn items(text: &str, in_rule: bool) -> Vec<Item<'_>> {
    let mut all = Vec::new();
    let mut rest = text;
    loop {
        rest = rest.trim_ascii_start();
        if rest.is_empty() {
            return all;
        }
        let skipped = if in_rule {
            rest.strip_prefix(';')
        } else {
            rest.strip_prefix("<!--").or(rest.strip_prefix("-->"))
        };
        if let Some(after) = skipped {
            rest = after;
            continue;
        }
        if let Some(at) = rest.strip_prefix('@') {
            let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            let name = at.find(|c| !is_name(c)).unwrap_or(at.len());
            let (name, after) = at.split_at(name);
            let end = find(after, ";{");
            let (prelude, after) = after.split_at(end);
            let (inner, after) = match after.strip_prefix('{') {
                Some(after) => {
                    let (inner, after) = block(after);
                    (Some(inner), after)
                }
                None => (None, after.get(1..).unwrap_or_default()),
            };
            all.push(Item::At(name, prelude.trim_ascii(), inner));
            rest = after;
            continue;
        }
        let custom = rest.starts_with("--")
            && rest
                .find([':', '{'])
                .is_some_and(|at| rest[at..].starts_with(':'));
        let stops = match (in_rule, custom) {
            (true, true) => ";",
            (true, false) => ";{",
            (false, _) => "{",
        };
        let (head, after) = rest.split_at(find(rest, stops));
        if let Some(after) = after.strip_prefix('{') {
            let (inner, after) = block(after);
            all.push(Item::Rule(head.trim_ascii(), inner));
            rest = after;
        } else {
            if let Some((name, value)) = head.split_once(':').filter(|_| in_rule) {
                all.push(Item::Declaration(name.trim_ascii(), value.trim_ascii()));
            }
            rest = after;
        }
    }
}

/// What must hold for a rule to apply.
#[derive(Clone, Debug)]
pub enum Condition {
    Media(String),
    /// Nothing here says whether it holds.
    Unknown(String),
}
#[derive(Debug)]
pub struct Rule {
    /// The error if nothing here can tell which elements it is for.
    pub selectors: Result<List, String>,
    pub declarations: Vec<(String, String)>,
    pub conditions: Vec<Condition>,
    /// The order of its layer: numbers from the outer layer to the inner one. A rule in no
    /// further layer comes after all layers, so its last number is the largest.
    pub layer: Vec<usize>,
    /// Whether the browser has it, and not the page.
    pub built_in: bool,
    /// The namespace that its elements are in.
    pub namespace: Option<&'static str>,
}
/// `@property`.
#[derive(Clone, Debug)]
pub struct Registered {
    pub any: bool,
    pub inherits: bool,
    pub initial: Option<String>,
}
#[derive(Default)]
pub struct Keyframes {
    pub properties: BTreeSet<String>,
    /// Values of display at explicit stops. At implicit stops the element keeps its own value.
    pub displays: BTreeSet<String>,
}

#[derive(Default)]
pub struct Rules {
    pub all: Vec<Rule>,
    pub failed_imports: BTreeSet<String>,
    pub registered: BTreeMap<String, Registered>,
    /// The properties that the keyframes with a name set.
    pub keyframes: BTreeMap<String, Keyframes>,
    /// The names of the layers in each layer, in their order.
    layers: BTreeMap<Vec<usize>, Vec<String>>,
}

#[derive(Clone, Default)]
struct Context {
    /// The selectors of the rules around it, as one list.
    parent: Option<String>,
    conditions: Vec<Condition>,
    layer: Vec<usize>,
    built_in: Option<&'static str>,
}

impl Rules {
    /// Whether a rule is for elements that a slot shows.
    pub fn for_slotted(&self) -> bool {
        let own = |rule: &Rule| rule.selectors.as_ref().is_ok_and(List::is_for_slotted);
        self.all.iter().any(own)
    }
    /// Reads a sheet of the page. Sheets come in the order of the document.
    pub fn read(&mut self, text: &str, conditions: Vec<Condition>) {
        let text = strip_css_comments(text);
        let mut context = Context {
            conditions,
            ..Context::default()
        };
        // A namespace without a prefix limits every selector of the sheet that names none.
        for item in items(&text, false) {
            if let Item::At(name, prelude, None) = item
                && name.eq_ignore_ascii_case("namespace")
                && (prelude.starts_with(['"', '\'']) || find(prelude, " (") == find(prelude, "("))
            {
                let what = format!("@namespace {prelude}");
                context.conditions.push(Condition::Unknown(what));
            }
        }
        self.walk(&text, &context);
    }
    /// Reads a sheet of the browser for the elements of one namespace.
    pub fn read_built_in(&mut self, text: &str, namespace: &'static str) {
        let context = Context {
            built_in: Some(namespace),
            ..Context::default()
        };
        self.walk(&strip_css_comments(text), &context);
    }

    fn walk(&mut self, text: &str, context: &Context) {
        let mut own = Vec::new();
        for item in items(text, context.parent.is_some()) {
            match item {
                Item::Declaration(name, value) => {
                    own.push((name.to_owned(), value.to_owned()));
                }
                Item::Rule(selectors, block) => {
                    self.add(&mut own, context);
                    let nested = Context {
                        parent: Some(nested(selectors, context.parent.as_deref())),
                        ..context.clone()
                    };
                    self.walk(block, &nested);
                }
                Item::At(name, prelude, block) => {
                    self.add(&mut own, context);
                    self.at(&name.to_ascii_lowercase(), prelude, block, context);
                }
            }
        }
        self.add(&mut own, context);
    }
    fn at(&mut self, name: &str, prelude: &str, block: Option<&str>, context: &Context) {
        let mut inner = context.clone();
        match (name, block) {
            ("media", Some(_)) => inner.conditions.push(Condition::Media(prelude.to_owned())),
            ("supports", Some(_)) => match evaluate_supports(prelude) {
                SupportFact::No => return,
                SupportFact::Yes => {}
                SupportFact::Unknown => {
                    let what = format!("@supports {prelude}");
                    inner.conditions.push(Condition::Unknown(what));
                }
            },
            ("container" | "scope", Some(_)) => {
                let what = format!("@{name} {prelude}");
                inner.conditions.push(Condition::Unknown(what));
            }
            ("layer", Some(_)) => inner.layer = self.layer(&context.layer, prelude),
            ("layer", None) => {
                for name in prelude.split(',') {
                    self.layer(&context.layer, name.trim_ascii());
                }
                return;
            }
            ("import", None) => {
                if imported(prelude).is_some_and(|url| self.failed_imports.contains(url)) {
                    return;
                }
                // The rules of the other sheet are not here.
                let what = format!("@import {prelude}");
                self.all.push(Rule {
                    selectors: Err(what),
                    declarations: Vec::new(),
                    conditions: context.conditions.clone(),
                    layer: layer_of(context),
                    built_in: false,
                    namespace: None,
                });
                return;
            }
            ("property", Some(block)) => return self.register(prelude, block),
            ("keyframes" | "-webkit-keyframes", Some(block)) => {
                let steps = items(block, false);
                let steps = steps.iter().filter_map(|item| match item {
                    Item::Rule(_, block) => Some(*block),
                    Item::Declaration(..) | Item::At(..) => None,
                });
                let mut frames = Keyframes::default();
                for item in steps.flat_map(|block| items(block, true)) {
                    if let Item::Declaration(name, value) = item
                        && let Some(parts) = super::computed::parts(name, value)
                    {
                        for (property, _) in parts {
                            if property == "display" {
                                frames.displays.insert(value.to_ascii_lowercase());
                            }
                            frames.properties.insert(property);
                        }
                    }
                }
                let quotes: &[char] = &['"', '\''];
                self.keyframes
                    .insert(prelude.trim_matches(quotes).to_owned(), frames);
                return;
            }
            // The other rules set no property of an element.
            _ => return,
        }
        if let Some(block) = block {
            self.walk(block, &inner);
        }
    }
    fn add(&mut self, own: &mut Vec<(String, String)>, context: &Context) {
        let declarations = std::mem::take(own);
        let Some(text) = context
            .parent
            .as_deref()
            .filter(|_| !declarations.is_empty())
        else {
            return;
        };
        let selectors = match selector::parse(text) {
            // One selector that is wrong makes the whole list wrong.
            Err(error) if error.starts_with("SyntaxError") => return,
            selectors => selectors,
        };
        self.all.push(Rule {
            selectors,
            declarations,
            conditions: context.conditions.clone(),
            layer: layer_of(context),
            built_in: context.built_in.is_some(),
            namespace: context.built_in,
        });
    }
    /// The place of a layer. Its name may have several parts. One without a name is always new.
    fn layer(&mut self, outer: &[usize], name: &str) -> Vec<usize> {
        let mut place = outer.to_vec();
        for part in name.split('.') {
            let known = self.layers.entry(place.clone()).or_default();
            let at = known.iter().position(|own| own == part && !part.is_empty());
            place.push(at.unwrap_or(known.len()));
            if at.is_none() {
                known.push(part.to_owned());
            }
        }
        place
    }
    fn register(&mut self, name: &str, block: &str) {
        let mut found = [None, None, None];
        for item in items(block, true) {
            if let Item::Declaration(own, value) = item {
                let names = ["syntax", "inherits", "initial-value"];
                if let Some(at) = names.iter().position(|name| own.eq_ignore_ascii_case(name)) {
                    found[at] = Some(value.to_owned());
                }
            }
        }
        let [Some(syntax), Some(inherits), initial] = found else {
            return;
        };
        let quotes: &[char] = &['"', '\'', ' '];
        let any = syntax.trim_matches(quotes) == "*";
        if name.starts_with("--") && (any || initial.is_some()) {
            let inherits = inherits.eq_ignore_ascii_case("true");
            let registered = Registered {
                any,
                inherits,
                initial,
            };
            self.registered.insert(name.to_owned(), registered);
        }
    }
}
fn layer_of(context: &Context) -> Vec<usize> {
    let mut layer = context.layer.clone();
    layer.push(usize::MAX);
    layer
}

/// The selectors of a rule inside another one, without what it takes from there.
fn nested(selectors: &str, parent: Option<&str>) -> String {
    let Some(parent) = parent else {
        return selectors.to_owned();
    };
    let parent = format!(":is({parent})");
    let mut all = Vec::new();
    let mut rest = selectors;
    loop {
        let (one, after) = rest.split_at(find(rest, ","));
        let one = one.trim_ascii();
        let mut text = String::new();
        let (mut refers, mut part) = (false, one);
        while !part.is_empty() {
            let (before, after) = part.split_at(find_nested(part));
            text.push_str(before);
            part = after.strip_prefix('&').map_or("", |after| {
                refers = true;
                text.push_str(&parent);
                after
            });
        }
        all.push(if refers && !one.starts_with(['>', '+', '~']) {
            text
        } else {
            format!("{parent} {text}")
        });
        let Some(after) = after.strip_prefix(',') else {
            return all.join(", ");
        };
        rest = after;
    }
}
/// The next `&`, also inside of brackets but in no string.
fn find_nested(text: &str) -> usize {
    let mut quote = None;
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        match (quote, c) {
            _ if escaped => escaped = false,
            (_, '\\') => escaped = true,
            (Some(own), _) => quote = quote.filter(|_| own != c),
            (None, '"' | '\'') => quote = Some(c),
            (None, '&') => return at,
            (None, _) => {}
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_has_declarations_and_rules() {
        let text = "color: red; --x: {a;b}; &:hover, > a { top: 0 } @media print { left: 0; } b:hover{}\
            ; background: url(data:image/svg+xml;utf8,<a>) ; content: '}'";
        let at = Item::At("media", "print", Some(" left: 0; "));
        assert_eq!(
            items(text, true),
            [
                Item::Declaration("color", "red"),
                Item::Declaration("--x", "{a;b}"),
                Item::Rule("&:hover, > a", " top: 0 "),
                at,
                Item::Rule("b:hover", ""),
                Item::Declaration("background", "url(data:image/svg+xml;utf8,<a>)"),
                Item::Declaration("content", "'}'"),
            ]
        );
        // The end of the text ends every block.
        assert_eq!(items("a { b: c", false), [Item::Rule("a", " b: c")]);
    }

    #[test]
    fn a_nested_selector_names_its_parent() {
        assert_eq!(
            nested("&:hover, > b, c &", Some("a, i")),
            ":is(a, i):hover, :is(a, i) > b, c :is(a, i)"
        );
        assert_eq!(nested("[x='&'] d", Some("a")), ":is(a) [x='&'] d");
    }

    #[test]
    fn layers_keep_the_order_of_their_first_name() {
        let mut rules = Rules::default();
        let text = "@layer base, theme.dark; a{top:0} @layer theme { a{top:1px} @layer dark { a{top:2px} } }
            @layer base { a{top:3px} } @layer { a{top:4px} }";
        rules.read(text, Vec::new());
        let mut order: Vec<_> = rules
            .all
            .iter()
            .map(|rule| (&rule.layer, &rule.declarations[0].1))
            .collect();
        order.sort();
        let order: Vec<_> = order.iter().map(|(_, value)| value.as_str()).collect();
        assert_eq!(order, ["3px", "2px", "1px", "4px", "0"]);
    }
}
