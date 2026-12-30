//! The rules of a style sheet as objects that a page reads and changes (CSSOM standard, section 6).
use super::free::Names;
use super::members::{Kind::*, Member};
use super::selector;
use super::sheet::{Item, find, items};
use super::style::{parse, text};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, illegal, lists::What, missing};
use dui_css::syntax::strip_css_comments;

pub struct Rule {
    /// What it is in: a sheet or another rule. None once it was deleted.
    container: Option<u32>,
    kind: &'static Form,
    /// Its selectors, or what follows the name of an at-rule.
    head: String,
    /// Its declarations.
    pub own: String,
    inner: Vec<u32>,
    /// The text that it comes from, as long as nothing changed it.
    source: Option<String>,
    style: Option<u32>,
    media: Option<u32>,
}

/// What a rule has in its block.
#[derive(Clone, Copy, PartialEq)]
enum Block {
    /// Declarations, and rules that are nested in them.
    Style,
    Rules,
    Declarations,
    Frames,
    None,
}
#[derive(PartialEq)]
struct Form {
    /// The name after the `@`.
    name: &'static str,
    block: Block,
    interface: &'static str,
    number: u8,
}
const fn form(name: &'static str, block: Block, interface: &'static str, number: u8) -> Form {
    Form {
        name,
        block,
        interface,
        number,
    }
}
static STYLE: Form = form("", Block::Style, "CSSStyleRule", 1);
static FRAME: Form = form("", Block::Declarations, "CSSKeyframeRule", 8);
/// Declarations that follow a nested rule.
static NESTED: Form = form("", Block::Declarations, "CSSNestedDeclarations", 0);
#[rustfmt::skip]
static AT: &[Form] = &[
    form("media", Block::Rules, "CSSMediaRule", 4),
    form("supports", Block::Rules, "CSSSupportsRule", 12),
    form("container", Block::Rules, "CSSContainerRule", 0),
    form("scope", Block::Rules, "CSSScopeRule", 0),
    form("layer", Block::Rules, "CSSLayerBlockRule", 0),
    form("layer", Block::None, "CSSLayerStatementRule", 0),
    form("import", Block::None, "CSSImportRule", 3),
    form("namespace", Block::None, "CSSNamespaceRule", 10),
    form("font-face", Block::Declarations, "CSSFontFaceRule", 5),
    form("counter-style", Block::Declarations, "CSSCounterStyleRule", 11),
    form("font-palette-values", Block::Declarations, "CSSFontPaletteValuesRule", 0),
    form("property", Block::Declarations, "CSSPropertyRule", 0),
    form("keyframes", Block::Frames, "CSSKeyframesRule", 7),
    form("-webkit-keyframes", Block::Frames, "CSSKeyframesRule", 7),
];
/// Chromium has these too, but no object is built for them.
const OTHERS: &[&str] = &[
    "font-feature-values",
    "function",
    "page",
    "position-try",
    "starting-style",
    "view-transition",
];

impl Rule {
    pub fn interface(&self) -> &'static str {
        self.kind.interface
    }
    pub fn head(&self) -> &str {
        &self.head
    }
    pub fn names(&self, names: &mut Names) {
        let Self {
            container,
            inner,
            style,
            media,
            kind: _,
            head: _,
            own: _,
            source: _,
        } = self;
        names.objects.extend(inner);
        names
            .objects
            .extend([container, style, media].into_iter().flatten());
    }
}

/// White space outside of strings as one space each.
fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text.trim_ascii();
    while let Some(c) = rest.chars().next() {
        let end = match c {
            '"' | '\'' => string_end(rest, c),
            '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            _ => c.len_utf8(),
        };
        if c.is_ascii_whitespace() {
            out.push(' ');
            rest = rest.trim_ascii_start();
        } else {
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        }
    }
    out
}
fn string_end(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            _ if c == quote => return at + 1,
            _ => {}
        }
    }
    text.len()
}

/// Selectors as a browser writes them (CSSOM, section 5.2).
fn selectors(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text.trim_ascii();
    while let Some(c) = rest.chars().next() {
        let after = rest.trim_ascii_start();
        let mark = after.chars().next().unwrap_or(' ');
        if ",>+~".contains(mark) {
            out.push_str(if mark == ',' || out.is_empty() {
                ""
            } else {
                " "
            });
            out.push(mark);
            out.push(' ');
            rest = after[1..].trim_ascii_start();
            continue;
        }
        if c.is_ascii_whitespace() {
            out.push(' ');
            rest = after;
            continue;
        }
        let end = match c {
            '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            '[' | '(' => {
                let close = if c == '[' { "]" } else { ")" };
                let end = 1 + find(&rest[1..], close);
                let inner = &rest[1..end];
                let list = [
                    "is",
                    "where",
                    "not",
                    "has",
                    "-webkit-any",
                    "host",
                    "slotted",
                ]
                .iter()
                .any(|name| out.to_ascii_lowercase().ends_with(&format!(":{name}")));
                out.push(c);
                out.push_str(&if c == '[' {
                    attribute(inner)
                } else if list {
                    selectors(inner)
                } else {
                    tidy(inner)
                });
                out.push_str(close);
                rest = rest.get(end + 1..).unwrap_or_default();
                continue;
            }
            ':' if !out.ends_with(':') => {
                let name = rest[1..]
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                    .map_or(rest.len(), |at| at + 1);
                let word = rest[1..name].to_ascii_lowercase();
                // The old way to write these elements.
                if ["before", "after", "first-line", "first-letter"].contains(&word.as_str()) {
                    out.push(':');
                }
                1
            }
            _ => c.len_utf8(),
        };
        out.push_str(&rest[..end]);
        rest = &rest[end..];
    }
    out
}
/// The inside of `[name=value i]` with its quotes.
fn attribute(text: &str) -> String {
    let text = text.trim_ascii();
    let Some(at) = text.find('=') else {
        return text.to_owned();
    };
    let start = at - usize::from(text[..at].ends_with(['~', '|', '^', '$', '*']));
    let (name, operator) = (text[..start].trim_ascii_end(), &text[start..=at]);
    let value = text[at + 1..].trim_ascii_start();
    if value.starts_with('"') {
        return format!("{name}{operator}{}", tidy(value));
    }
    let (value, flag) = if let Some(quote) = value.chars().next().filter(|c| *c == '\'') {
        let end = string_end(value, quote);
        let inner = value[1..end].trim_end_matches('\'').replace('"', "\\\"");
        (inner, value[end..].trim_ascii())
    } else {
        let (value, flag) = value.split_once(' ').unwrap_or((value, ""));
        (value.to_owned(), flag.trim_ascii())
    };
    let gap = if flag.is_empty() { "" } else { " " };
    format!("{name}{operator}\"{value}\"{gap}{flag}")
}

impl Dom {
    pub fn rule(&self, id: u32) -> Answer<&Rule> {
        match self.object(id) {
            Some(Object::Rule(rule)) => Ok(rule),
            _ => illegal(),
        }
    }
    fn rule_mut(&mut self, id: u32) -> Answer<&mut Rule> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Rule(rule)) => Ok(rule),
            _ => illegal(),
        }
    }
    /// The rules directly in a sheet or in a rule.
    pub fn rules_in(&mut self, container: u32) -> Answer<Vec<u32>> {
        let Some(Object::Sheet(owner)) = self.object(container) else {
            return Ok(self.rule(container)?.inner.clone());
        };
        let owner = *owner;
        if let Some(rules) = self.styles.rules.get(&container) {
            return Ok(rules.clone());
        }
        if self.element(owner)?.sheet.map(|sheet| sheet.id) != Some(container) {
            return missing("rules of a style sheet that was replaced before they were read");
        }
        let text = match self.styles.linked.get(&owner) {
            Some(text) => text.clone().unwrap_or_default(),
            None => self.own_text(owner),
        };
        let rules = self.read_rules(&strip_css_comments(&text), container, false)?;
        self.styles.rules.insert(container, rules.clone());
        Ok(rules)
    }
    fn read_rules(&mut self, text: &str, container: u32, in_rule: bool) -> Answer<Vec<u32>> {
        let mut rules = Vec::new();
        for item in items(text, in_rule) {
            rules.extend(self.read_rule(&item, container)?);
        }
        Ok(rules)
    }
    /// A rule without its container. None if a browser ignores it.
    fn read_rule(&mut self, item: &Item, container: u32) -> Answer<Option<u32>> {
        let (kind, head, block, source) = match *item {
            Item::Declaration(..) => return Ok(None),
            Item::Rule(head, block) => {
                // A nested rule may start with a combinator, which only its parent completes.
                let nested = self.is_nested(container);
                if !nested
                    && selector::parse(head).is_err_and(|error| error.starts_with("SyntaxError"))
                {
                    return Ok(None);
                }
                let source = format!("{head} {{{block}}}");
                (&STYLE, selectors(head), Some(block), source)
            }
            Item::At(name, head, block) => {
                let name = name.to_ascii_lowercase();
                let fits = |form: &&Form| {
                    form.name == name && (form.block == Block::None) == block.is_none()
                };
                let Some(kind) = AT.iter().find(fits) else {
                    if OTHERS.contains(&name.as_str()) && block.is_some() {
                        return missing(&format!("object of an @{name} rule"));
                    }
                    return Ok(None);
                };
                let end = block.map_or(";".to_owned(), |block| format!("{{{block}}}"));
                let head = if name == "layer" {
                    let names = head.split(',').map(str::trim_ascii);
                    &names.collect::<Vec<_>>().join(", ")
                } else {
                    head
                };
                (kind, tidy(head), block, format!("@{name} {head}{end}"))
            }
        };
        let id = self.add(Object::Rule(Rule {
            container: Some(container),
            kind,
            head,
            own: String::new(),
            inner: Vec::new(),
            source: Some(source),
            style: None,
            media: None,
        }));
        self.fill(id, block.unwrap_or_default())?;
        Ok(Some(id))
    }
    fn is_nested(&self, container: u32) -> bool {
        let mut at = Some(container);
        while let Some(rule) = at.and_then(|id| self.rule(id).ok()) {
            if rule.kind == &STYLE {
                return true;
            }
            at = rule.container;
        }
        false
    }
    fn fill(&mut self, id: u32, block: &str) -> Answer<()> {
        let kind = self.rule(id)?.kind;
        let part = |kind, head: &str, own: String| {
            Object::Rule(Rule {
                container: Some(id),
                kind,
                head: head.into(),
                own,
                inner: Vec::new(),
                source: None,
                style: None,
                media: None,
            })
        };
        let mut inner = Vec::new();
        match kind.block {
            Block::None => {}
            Block::Declarations => self.rule_mut(id)?.own = block.into(),
            Block::Frames => {
                for item in items(block, false) {
                    if let Item::Rule(head, block) = item {
                        let steps = head.split(',').map(|step| match step.trim_ascii() {
                            step if step.eq_ignore_ascii_case("from") => "0%",
                            step if step.eq_ignore_ascii_case("to") => "100%",
                            step => step,
                        });
                        let head = steps.collect::<Vec<_>>().join(", ");
                        inner.push(self.add(part(&FRAME, &head, block.into())));
                    }
                }
            }
            Block::Style | Block::Rules => {
                let in_rule = self.is_nested(id);
                let mut own = String::new();
                for item in items(block, in_rule) {
                    if let Item::Declaration(name, value) = item {
                        own.push_str(&format!("{name}: {value};"));
                        continue;
                    }
                    self.keep(id, &mut own, &mut inner, &part)?;
                    inner.extend(self.read_rule(&item, id)?);
                }
                self.keep(id, &mut own, &mut inner, &part)?;
            }
        }
        self.rule_mut(id)?.inner = inner;
        Ok(())
    }
    /// Declarations belong to a style rule itself if they come first, and to a rule of their own
    /// if not.
    fn keep(
        &mut self,
        id: u32,
        own: &mut String,
        inner: &mut Vec<u32>,
        part: &dyn Fn(&'static Form, &str, String) -> Object,
    ) -> Answer<()> {
        let own = std::mem::take(own);
        if own.is_empty() {
            return Ok(());
        }
        let rule = self.rule_mut(id)?;
        if inner.is_empty() && rule.kind.block == Block::Style {
            rule.own = own;
        } else {
            inner.push(self.add(part(&NESTED, "", own)));
        }
        Ok(())
    }
    /// The text of a rule (CSSOM, section 6.4.3, in the form of Chromium).
    fn rule_text(&self, id: u32) -> Answer<String> {
        let rule = self.rule(id)?;
        let own = text(&parse(&rule.own));
        let start = match rule.kind.name {
            "" => rule.head.clone(),
            name if rule.head.is_empty() => format!("@{name}"),
            name => format!("@{name} {}", rule.head),
        };
        let inner = rule.inner.iter().map(|id| self.rule_text(*id));
        let inner = inner.collect::<Answer<Vec<_>>>()?;
        let lines = |all: &[String]| {
            all.iter()
                .map(|one| format!("\n  {one}"))
                .collect::<String>()
        };
        Ok(match rule.kind.block {
            _ if rule.kind == &NESTED => own,
            Block::None => format!("{start};"),
            Block::Declarations | Block::Style if inner.is_empty() => {
                let gap = if own.is_empty() { "" } else { " " };
                format!("{start} {{{gap}{own} }}")
            }
            Block::Frames => format!("{start} {{ {}\n}}", lines(&inner)),
            Block::Declarations | Block::Style if !own.is_empty() => {
                format!("{start} {{\n  {own}{}\n}}", lines(&inner))
            }
            Block::Declarations | Block::Style | Block::Rules => {
                format!("{start} {{{}\n}}", lines(&inner))
            }
        })
    }
    /// What the rules of a sheet say now, if a script changed them.
    pub fn changed_text(&self, sheet: u32) -> Answer<Option<String>> {
        let rules = self.styles.rules.get(&sheet);
        let Some(rules) = rules.filter(|_| self.styles.changed.contains(&sheet)) else {
            return Ok(None);
        };
        let texts = rules.iter().map(|id| match &self.rule(*id)?.source {
            Some(source) => Ok(source.clone()),
            None => self.rule_text(*id),
        });
        Ok(Some(texts.collect::<Answer<Vec<_>>>()?.join("\n")))
    }
    /// A script changed something in this sheet or rule.
    fn rules_changed(&mut self, container: u32) -> Answer<()> {
        self.version += 1;
        self.focus_style_changed = self.focused.is_some();
        let mut at = Some(container);
        while let Some(id) = at {
            if matches!(self.object(id), Some(Object::Sheet(_))) {
                self.styles.changed.insert(id);
                return Ok(());
            }
            let rule = self.rule_mut(id)?;
            rule.source = None;
            at = rule.container;
        }
        Ok(())
    }
    fn set_rules(&mut self, container: u32, rules: Vec<u32>) -> Answer<()> {
        if let Ok(rule) = self.rule_mut(container) {
            rule.inner = rules;
        } else {
            self.styles.rules.insert(container, rules);
        }
        self.rules_changed(container)
    }
    pub fn set_head(&mut self, rule: u32, head: String) -> Answer<()> {
        self.rule_mut(rule)?.head = head;
        self.rules_changed(rule)
    }
    pub fn set_declarations(&mut self, rule: u32, own: String) -> Answer<()> {
        self.rule_mut(rule)?.own = own;
        self.rules_changed(rule)
    }
    /// The text of a style element changed, or it left its place. It gets a new sheet.
    pub fn renew_sheet(&mut self, element: u32) {
        if self.focused.is_some() && (self.is(element, "style") || self.is(element, "link")) {
            self.focus_style_changed = true;
        }
        if let Ok(element) = self.element_mut(element)
            && element.sheet.is_some()
        {
            element.sheet = None;
        }
    }
    /// The sheets of a node and of all below it, which leave the document.
    pub fn renew_sheets(&mut self, node: u32) {
        let owners = self
            .styles
            .rules
            .keys()
            .filter_map(|id| match self.object(*id) {
                Some(Object::Sheet(owner)) => Some(*owner),
                _ => None,
            });
        let inside = |id: &u32| self.outside(*id).any(|own| own == node);
        for owner in owners.filter(inside).collect::<Vec<_>>() {
            self.renew_sheet(owner);
        }
    }

    fn insert_rule(&mut self, container: u32, given: &str, at: usize) -> Answer<()> {
        let mut rules = self.rules_in(container)?;
        let wrong = || {
            Err(format!(
                "SyntaxError: Failed to execute 'insertRule': Failed to parse the rule '{given}'."
            ))
        };
        if at > rules.len() {
            return Err(format!(
                "IndexSizeError: Failed to execute 'insertRule': The index provided ({at}) is larger than the maximum index ({}).",
                rules.len()
            ));
        }
        let text = strip_css_comments(given);
        let all = items(&text, self.is_nested(container));
        let [item] = all.as_slice() else {
            return wrong();
        };
        if matches!(item, Item::At(name, ..) if name.eq_ignore_ascii_case("import")) {
            return missing("insertRule of an @import rule");
        }
        let Some(new) = self.read_rule(item, container)? else {
            return wrong();
        };
        let first = |id: &u32| self.rule(*id).is_ok_and(|rule| rule.kind.name == "import");
        if rules[at..].iter().any(first) && self.rule(new)?.interface() != "CSSLayerStatementRule" {
            return Err("HierarchyRequestError: Failed to execute 'insertRule': A rule cannot come before an @import rule.".into());
        }
        rules.insert(at, new);
        self.set_rules(container, rules)
    }
    fn delete_rule(&mut self, container: u32, at: usize) -> Answer<()> {
        let mut rules = self.rules_in(container)?;
        if at >= rules.len() {
            return Err(format!(
                "IndexSizeError: Failed to execute 'deleteRule': The index provided ({at}) is larger than the maximum index ({}).",
                rules.len().saturating_sub(1)
            ));
        }
        let old = rules.remove(at);
        self.rule_mut(old)?.container = None;
        self.set_rules(container, rules)
    }
}

pub fn adopted(root: u32, _: &[Value]) -> Answer {
    dom(|dom| {
        Ok(Value::Objects(
            dom.styles.adopted.get(&root).cloned().unwrap_or_default(),
        ))
    })
}

pub fn adopt(root: u32, a: &[Value]) -> Answer {
    let Value::Objects(sheets) = &a[0] else {
        return illegal();
    };
    dom(|dom| {
        let document = if matches!(dom.node(root)?.kind, super::tree::Kind::Document(_)) {
            root
        } else {
            dom.node(root)?.owner
        };
        for id in sheets {
            let Some(Object::Sheet(owner)) = dom.object(*id) else {
                return Err("TypeError: Expected a CSSStyleSheet.".into());
            };
            if *owner != document || !dom.styles.constructed.contains_key(id) {
                return Err(
                    "NotAllowedError: Only sheets constructed in this document can be adopted."
                        .into(),
                );
            }
        }
        dom.styles.adopted.insert(root, sheets.clone());
        dom.version += 1;
        Ok(Value::Undefined)
    })
}

pub struct Constructed {
    pub state: super::tree::Sheet,
    pub media: String,
}

fn construct(_: u32, a: &[Value]) -> Answer {
    let (disabled, media) = if let Some(Value::Held(options)) = a.first() {
        let host = super::host()?;
        if host.property(*options, "baseURL", 'S')? != Value::Undefined {
            return missing("CSSStyleSheet constructor baseURL");
        }
        let disabled = host.property(*options, "disabled", 'B')?.is_true();
        let media = host.property(*options, "media", 'S')?;
        (disabled, media.text().to_owned())
    } else {
        (false, String::new())
    };
    dom(|dom| {
        let id = dom.add(Object::Sheet(super::DOCUMENT));
        let state = super::tree::Sheet {
            id,
            disabled,
            media: None,
        };
        dom.styles
            .constructed
            .insert(id, Constructed { state, media });
        dom.styles.rules.insert(id, Vec::new());
        Ok(Value::Object(id))
    })
}

fn replace_promise(this: u32, a: &[Value]) -> Answer {
    let host = super::host()?;
    let Value::Held(made) = host.promise()? else {
        return illegal();
    };
    let (method, value) = match replace(this, a) {
        Ok(_) => ("resolve", Value::Object(this)),
        Err(error) => {
            let Some(reason) = error.strip_prefix("NotAllowedError: ") else {
                return Err(error);
            };
            (
                "reject",
                Value::Object(dom(|dom| dom.exception("NotAllowedError", reason))),
            )
        }
    };
    let Value::Held(settle) = host.property(made, method, '*')? else {
        return illegal();
    };
    host.call(settle, Value::Undefined, &[value])?;
    host.property(made, "promise", '*')
}

fn replace(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        if !dom.styles.constructed.contains_key(&this) {
            return Err("NotAllowedError: Only a constructed sheet can be replaced.".into());
        }
        let text = strip_css_comments(a[0].text());
        let mut rules = Vec::new();
        for item in items(&text, false) {
            if !matches!(item, Item::At(name, _, _) if name.eq_ignore_ascii_case("import")) {
                rules.extend(dom.read_rule(&item, this)?);
            }
        }
        for old in dom.rules_in(this)? {
            dom.rule_mut(old)?.container = None;
        }
        dom.set_rules(this, rules)?;
        Ok(Value::Undefined)
    })
}

fn insert(this: u32, a: &[Value]) -> Answer {
    let at = if a[1] == Value::Undefined {
        0.0
    } else {
        a[1].number()
    };
    dom(|dom| dom.insert_rule(this, a[0].text(), at as usize))?;
    Ok(Value::Number(at))
}
fn delete(this: u32, a: &[Value]) -> Answer {
    dom(|dom| dom.delete_rule(this, a[0].number() as usize))?;
    Ok(Value::Undefined)
}
fn list(this: u32) -> Answer {
    dom(|dom| {
        dom.rules_in(this)?;
        Ok(Value::Object(dom.live(this, What::Rules)))
    })
}
fn read(this: u32, read: impl FnOnce(&Rule) -> Value) -> Answer {
    dom(|dom| dom.rule(this).map(read))
}
fn style(this: u32) -> Answer {
    dom(|dom| {
        if let Some(style) = dom.rule(this)?.style {
            return Ok(Value::Object(style));
        }
        let style = dom.add(Object::Style(this));
        dom.rule_mut(this)?.style = Some(style);
        Ok(Value::Object(style))
    })
}
fn media(this: u32) -> Answer {
    dom(|dom| {
        if let Some(media) = dom.rule(this)?.media {
            return Ok(Value::Object(media));
        }
        let media = dom.add(Object::Media(this));
        dom.rule_mut(this)?.media = Some(media);
        Ok(Value::Object(media))
    })
}
fn set_selectors(this: u32, given: &str) -> Answer {
    dom(|dom| {
        match selector::parse(given) {
            // A browser ignores a selector that is wrong.
            Err(error) if error.starts_with("SyntaxError") => return Ok(Value::Undefined),
            Err(error) => return Err(error),
            Ok(_) => {}
        }
        dom.set_head(this, selectors(given))?;
        Ok(Value::Undefined)
    })
}
fn parent(this: u32, is_rule: bool) -> Answer {
    dom(|dom| {
        let mut at = dom.rule(this)?.container;
        while let Some(id) = at {
            let Ok(rule) = dom.rule(id) else {
                return Ok(if is_rule {
                    Value::Null
                } else {
                    Value::Object(id)
                });
            };
            if is_rule {
                return Ok(Value::Object(id));
            }
            at = rule.container;
        }
        Ok(Value::Null)
    })
}

const HAS_STYLE: &str = "CSSStyleRule|CSSKeyframeRule|CSSNestedDeclarations";
#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("CSSStyleSheet|CSSGroupingRule|CSSKeyframesRule", "cssRules", "", Get, |this, _| list(this)),
    Member("CSSStyleSheet", "", "D", New, construct),
    Member("CSSStyleSheet", "replaceSync", "s", Call, replace),
    Member("CSSStyleSheet", "replace", "s", Call, replace_promise),
    Member("CSSStyleSheet", "rules", "", Get, |this, _| list(this)),
    Member("CSSStyleSheet", "ownerRule", "", Get, |_, _| Ok(Value::Null)),
    Member("CSSStyleSheet|CSSGroupingRule", "insertRule", "sU", Call, insert),
    Member("CSSStyleSheet|CSSGroupingRule", "deleteRule", "u", Call, delete),
    Member("CSSRule", "cssText", "", Get, |this, _| dom(|dom| dom.rule_text(this).map(Value::from))),
    // The standard has the setter do nothing.
    Member("CSSRule", "cssText", "s", Set, |_, _| Ok(Value::Undefined)),
    Member("CSSRule", "type", "", Get, |this, _| read(this, |rule| Value::Number(rule.kind.number.into()))),
    Member("CSSRule", "parentRule", "", Get, |this, _| parent(this, true)),
    Member("CSSRule", "parentStyleSheet", "", Get, |this, _| parent(this, false)),
    Member("CSSStyleRule", "selectorText", "", Get, |this, _| read(this, |rule| rule.head.as_str().into())),
    Member("CSSStyleRule", "selectorText", "s", Set, |this, a| set_selectors(this, a[0].text())),
    Member(HAS_STYLE, "style", "", Get, |this, _| style(this)),
    Member("CSSKeyframeRule", "keyText", "", Get, |this, _| read(this, |rule| rule.head.as_str().into())),
    Member("CSSConditionRule", "conditionText", "", Get, |this, _| read(this, |rule| rule.head.as_str().into())),
    Member("CSSLayerBlockRule|CSSKeyframesRule", "name", "", Get, |this, _| read(this, |rule| rule.head.trim_matches(['"', '\'']).into())),
    Member("CSSMediaRule", "media", "", Get, |this, _| media(this)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_are_written_like_in_a_browser() {
        for (given, written) in [
            ("a>b , .c  d+e~f", "a > b, .c d + e ~ f"),
            ("a:before,b::after", "a::before, b::after"),
            (
                "[a=b][c='d' i] [ e ~= \"f g\" ]",
                "[a=\"b\"][c=\"d\" i] [e~=\"f g\"]",
            ),
            (
                ":is( a,b>c ):nth-child( 2n+1 )",
                ":is(a, b > c):nth-child(2n+1)",
            ),
            ("> a", "> a"),
            (".w-1\\/2:hover", ".w-1\\/2:hover"),
            (".a\\,b,.\\+c", ".a\\,b, .\\+c"),
        ] {
            assert_eq!(selectors(given), written, "{given}");
        }
    }
}
