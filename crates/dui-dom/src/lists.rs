//! The lists of a document: live ones, fixed ones, token lists and the `data-` attributes.
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, free::Names, host, illegal, style, tree::HTML};

/// What a list holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    Fixed,
    ChildNodes,
    Children,
    /// Elements with a qualified name.
    Tag(String),
    /// Elements with a namespace and a local name. `*` is any.
    Named(String, String),
    Classes(Vec<String>),
    Name(String),
    /// Elements of a document or a form that have one of these names, and an attribute.
    Html(&'static [&'static str], &'static str),
    Files,
    Options,
    Selected,
    Controls,
    /// The controls of a form or a field set that have this name.
    Group(String),
    Rows,
    Cells,
    Bodies,
    Attributes,
    /// The tokens of the attribute with this name.
    Tokens(&'static str),
    Data,
    Sheets,
    /// The rules of a sheet or of a rule.
    Rules,
}
pub struct List {
    node: u32,
    what: What,
    items: Vec<u32>,
    /// The version of the document that `items` belong to.
    version: Option<u64>,
}
impl List {
    pub fn names(&self, names: &mut Names) {
        let Self {
            node,
            what,
            items,
            version: _,
        } = self;
        // A FileList can be assigned to another field. It never queries the original node.
        if *what != What::Files {
            names.objects.push(*node);
        }
        // A live list finds its items again.
        if *what == What::Fixed {
            names.objects.extend(items);
        }
    }
    pub fn interface(&self) -> &'static str {
        match self.what {
            What::Fixed | What::ChildNodes | What::Name(_) => "NodeList",
            What::Attributes => "NamedNodeMap",
            What::Tokens(_) => "DOMTokenList",
            What::Data => "DOMStringMap",
            What::Sheets => "StyleSheetList",
            What::Rules => "CSSRuleList",
            What::Files => "FileList",
            What::Options => "HTMLOptionsCollection",
            What::Controls => "HTMLFormControlsCollection",
            What::Group(_) => "RadioNodeList",
            What::Children
            | What::Tag(_)
            | What::Named(..)
            | What::Classes(_)
            | What::Html(..)
            | What::Selected
            | What::Rows
            | What::Cells
            | What::Bodies => "HTMLCollection",
        }
    }
}

fn class_list(text: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for class in text.split_ascii_whitespace() {
        if !all.iter().any(|known| known == class) {
            all.push(class.to_owned());
        }
    }
    all
}
/// `data-some-name` as `someName`.
fn data_name(attribute: &str) -> Option<String> {
    let name = attribute.strip_prefix("data-")?;
    if name.contains(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    let mut out = String::new();
    let mut rest = name.chars().peekable();
    while let Some(c) = rest.next() {
        match rest.peek() {
            Some(next) if c == '-' && next.is_ascii_lowercase() => {
                out.push(next.to_ascii_uppercase());
                rest.next();
            }
            _ => out.push(c),
        }
    }
    Some(out)
}
fn data_attribute(name: &str) -> String {
    let mut out = String::from("data-");
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

impl Dom {
    /// A new list that never changes.
    pub fn nodes(&mut self, items: Vec<u32>) -> u32 {
        self.add(Object::List(List {
            node: 0,
            what: What::Fixed,
            items,
            version: None,
        }))
    }
    /// The live list of a node. The page gets the same one each time.
    pub fn live(&mut self, node: u32, what: What) -> u32 {
        let key = (node, what);
        if let Some(list) = self.lists.get(&key) {
            return *list;
        }
        let list = self.add(Object::List(List {
            node,
            what: key.1.clone(),
            items: Vec::new(),
            version: None,
        }));
        self.lists.insert(key, list);
        list
    }
    /// The list whose indexes and names an object of the page has: its own, the controls of a form
    /// or the options of a select.
    fn listed(&mut self, id: u32) -> u32 {
        if self.is(id, "form") {
            self.live(id, What::Controls)
        } else if self.is(id, "select") {
            self.live(id, What::Options)
        } else {
            id
        }
    }
    fn list(&self, id: u32) -> Answer<&List> {
        match self.object(id) {
            Some(Object::List(list)) => Ok(list),
            _ => illegal(),
        }
    }
    pub fn list_node(&self, id: u32) -> Answer<u32> {
        Ok(self.list(id)?.node)
    }
    /// The objects of a list, as they are now.
    pub fn items(&mut self, id: u32) -> Answer<&[u32]> {
        let version = self.version;
        let List {
            node,
            what,
            version: known,
            ..
        } = self.list(id)?;
        if *what != What::Fixed && *known != Some(version) {
            let (node, what) = (*node, what.clone());
            let found = self.found(node, &what)?;
            if let Some(Object::List(list)) = self.objects.get_mut(id as usize) {
                (list.items, list.version) = (found, Some(version));
            }
        }
        Ok(&self.list(id)?.items)
    }
    fn found(&mut self, node: u32, what: &What) -> Answer<Vec<u32>> {
        let below = |found: &dyn Fn(&super::tree::Element, u32) -> bool| {
            let all = self.elements_below(node);
            all.filter(|id| self.element(*id).is_ok_and(|e| found(e, *id)))
                .collect::<Vec<_>>()
        };
        Ok(match what {
            What::Fixed | What::Files | What::Tokens(_) | What::Data => Vec::new(),
            What::ChildNodes => self.children(node).collect(),
            What::Children => self.elements(node).collect(),
            What::Tag(name) if name == "*" => self.elements_below(node).collect(),
            What::Tag(name) => {
                let lower = name.to_ascii_lowercase();
                below(&|e, _| {
                    let wanted = if e.is_html() { &lower } else { name };
                    match &e.prefix {
                        Some(prefix) => format!("{prefix}:{}", e.name) == *wanted,
                        None => e.name == *wanted,
                    }
                })
            }
            What::Named(namespace, name) => below(&|e, _| {
                (namespace == "*" || e.namespace == *namespace) && (name == "*" || e.name == *name)
            }),
            What::Classes(classes) => below(&|e, _| {
                let own = e.attributes.iter().find(|a| a.name == "class");
                let own = own.map_or("", |a| a.value.as_str());
                !classes.is_empty()
                    && classes
                        .iter()
                        .all(|class| own.split_ascii_whitespace().any(|c| c == class))
            }),
            What::Name(name) => below(&|e, id| {
                e.is_html()
                    && self
                        .attribute(id, "name")
                        .is_ok_and(|own| own == Some(name))
            }),
            What::Html(names, attribute) => below(&|e, id| {
                e.is_html()
                    && names.contains(&e.name.as_str())
                    && (attribute.is_empty() || self.has(id, attribute))
            }),
            What::Options => self.options(node),
            What::Selected => {
                let all = self.options(node);
                all.into_iter().filter(|id| self.is_selected(*id)).collect()
            }
            What::Controls => self.controls(node),
            What::Group(name) => {
                let mut all = self.controls(node);
                all.retain(|id| self.has_name(*id, name));
                all
            }
            What::Rows => {
                let of = |section: &str| {
                    let sections = self.elements(node).filter(|id| self.is(*id, section));
                    sections
                        .flat_map(|id| self.elements(id))
                        .collect::<Vec<_>>()
                };
                let mut rows = of("thead");
                for id in self.elements(node) {
                    if self.is(id, "tbody") {
                        rows.extend(self.elements(id));
                    } else {
                        rows.push(id);
                    }
                }
                rows.extend(of("tfoot"));
                rows.retain(|id| self.is(*id, "tr"));
                rows
            }
            What::Cells => {
                let cell = |id: &u32| self.is(*id, "td") || self.is(*id, "th");
                self.elements(node).filter(cell).collect()
            }
            What::Bodies => self
                .elements(node)
                .filter(|id| self.is(*id, "tbody"))
                .collect(),
            What::Attributes => {
                let count = self.element(node)?.attributes.len();
                let nodes = (0..count).map(|at| self.attribute_node(node, at));
                nodes.filter_map(Result::transpose).collect::<Answer<_>>()?
            }
            What::Rules => self.rules_in(node)?,
            What::Sheets => {
                let owners: Vec<_> = self.elements_below(node).collect();
                let sheets = owners.into_iter().map(|id| self.sheet(id));
                sheets
                    .filter_map(Result::transpose)
                    .collect::<Answer<_>>()?
            }
        })
    }
    fn tokens(&self, id: u32) -> Answer<(u32, &'static str, Vec<String>)> {
        let list = self.list(id)?;
        let What::Tokens(attribute) = list.what else {
            return illegal();
        };
        let text = self.attribute(list.node, attribute)?.unwrap_or_default();
        Ok((list.node, attribute, class_list(text)))
    }
    fn set_tokens(&mut self, id: u32, tokens: &[String]) -> Answer<()> {
        let (node, attribute, _) = self.tokens(id)?;
        if tokens.is_empty() && !self.has(node, attribute) {
            return Ok(());
        }
        self.set_attribute(node, attribute, tokens.join(" "))
    }
    /// The names that an object of the page has beside its members, without its indexes.
    fn names(&mut self, id: u32) -> Answer<Vec<String>> {
        if let Some(Object::Storage(entries)) = self.object(id) {
            return Ok(entries.iter().map(|(key, _)| key.clone()).collect());
        }
        let id = self.listed(id);
        let list = self.list(id)?;
        let node = list.node;
        Ok(match list.what {
            What::Data => {
                let all = self.element(node)?.attributes.iter();
                all.filter_map(|a| data_name(&a.name)).collect()
            }
            What::Attributes => {
                let all = self.element(node)?.attributes.iter();
                all.map(|a| a.name.clone()).collect()
            }
            What::Fixed
            | What::Files
            | What::ChildNodes
            | What::Name(_)
            | What::Group(_)
            | What::Tokens(_)
            | What::Sheets
            | What::Rules => Vec::new(),
            _ => {
                let mut names: Vec<String> = Vec::new();
                for item in self.items(id)?.to_vec() {
                    for attribute in ["id", "name"] {
                        let name = self.attribute(item, attribute)?.unwrap_or_default();
                        if !name.is_empty() && !names.iter().any(|own| own == name) {
                            names.push(name.to_owned());
                        }
                    }
                }
                names
            }
        })
    }
}

pub fn length(id: u32) -> Answer<usize> {
    dom(|dom| {
        if let Some(Object::Storage(entries)) = dom.object(id) {
            return Ok(entries.len());
        }
        if matches!(dom.object(id), Some(Object::Computed(_))) {
            return super::missing("list of all computed properties");
        }
        if let Some(Object::Style(element)) = dom.object(id) {
            let element = *element;
            return Ok(style::names(&dom.declarations(element)?).len());
        }
        if let Some(queries) = dom.queries(id) {
            return Ok(queries?.len());
        }
        let id = dom.listed(id);
        match dom.list(id)?.what {
            What::Tokens(_) => Ok(dom.tokens(id)?.2.len()),
            _ => Ok(dom.items(id)?.len()),
        }
    })
}
pub fn items(id: u32) -> Answer {
    dom(|dom| Ok(Value::Objects(dom.items(id)?.to_vec())))
}
pub fn at(id: u32, index: usize) -> Answer {
    dom(|dom| {
        let text =
            |text: Option<&String>| text.map_or(Value::Undefined, |text| text.as_str().into());
        if matches!(dom.object(id), Some(Object::Computed(_))) {
            return super::missing("list of all computed properties");
        }
        if let Some(Object::Style(element)) = dom.object(id) {
            let element = *element;
            return Ok(text(style::names(&dom.declarations(element)?).get(index)));
        }
        if matches!(dom.object(id), Some(Object::Storage(_))) {
            return Ok(Value::Undefined);
        }
        if let Some(queries) = dom.queries(id) {
            return Ok(text(queries?.get(index)));
        }
        let id = dom.listed(id);
        match dom.list(id)?.what {
            What::Tokens(_) => Ok(text(dom.tokens(id)?.2.get(index))),
            _ => Ok(dom
                .items(id)?
                .get(index)
                .map_or(Value::Undefined, |id| Value::Object(*id))),
        }
    })
}
/// A property that an object has beside its members, by its name.
pub fn named(id: u32, name: &str) -> Answer {
    dom(|dom| {
        if id == super::WINDOW || dom.views.get(&id).is_some_and(|frame| frame.window == id) {
            if let Ok(index) = name.parse::<u32>()
                && index != u32::MAX
                && index.to_string() == name
            {
                let value = dom.indexed_frame(id, index as usize)?;
                if value != Value::Undefined {
                    return Ok(value);
                }
            }
            if id == super::WINDOW {
                return dom.global_named(name);
            }
            return Ok(Value::Undefined);
        }
        if let Some(Object::Storage(entries)) = dom.object(id) {
            let own = entries.iter().find(|(key, _)| key == name);
            return Ok(own.map_or(Value::Undefined, |(_, value)| value.as_str().into()));
        }
        let id = dom.listed(id);
        let Ok(list) = dom.list(id) else {
            return Ok(Value::Undefined);
        };
        let node = list.node;
        match list.what {
            What::Data => {
                let value = dom.attribute(node, &data_attribute(name))?;
                Ok(value.map_or(Value::Undefined, Value::from))
            }
            What::Attributes => {
                let all = &dom.element(node)?.attributes;
                let at = all.iter().position(|a| a.name == name);
                let own = at
                    .map(|at| dom.attribute_node(node, at))
                    .transpose()?
                    .flatten();
                Ok(own.map_or(Value::Undefined, Value::Object))
            }
            What::Fixed
            | What::Files
            | What::ChildNodes
            | What::Name(_)
            | What::Group(_)
            | What::Tokens(_)
            | What::Sheets
            | What::Rules => Ok(Value::Undefined),
            _ => Ok(match dom.item_named(id, name)? {
                Value::Null => Value::Undefined,
                found => found,
            }),
        }
    })
}
impl Dom {
    /// An element that a script finds by its name alone (HTML standard, section 7.2.2.3).
    fn global_named(&mut self, name: &str) -> Answer {
        // Most names are those of values that the page looks for in vain.
        if !self.called.contains(name) {
            return Ok(Value::Undefined);
        }
        // A library that writes styles asks for its element before each rule and writes a text
        // after it. That moves no element.
        let now = self.version - self.texts;
        if let Some((then, own, found)) = &self.found
            && *then == now
            && own == name
        {
            return Ok(found.clone());
        }
        let own = |id: u32, attribute| {
            self.attribute(id, attribute)
                .is_ok_and(|own| own == Some(name))
        };
        let mut all = self.elements_below(super::DOCUMENT).filter(|id| {
            let Ok(element) = self.element(*id) else {
                return false;
            };
            let has_name = ["embed", "form", "img", "object"].contains(&element.name.as_str());
            own(*id, "id") || element.is_html() && has_name && own(*id, "name")
        });
        let first = all.next();
        if first.is_some() && all.next().is_some() {
            return super::missing("collection of elements by a name of the window");
        }
        drop(all);
        let found = first.map_or(Value::Undefined, Value::Object);
        self.found = Some((now, name.to_owned(), found.clone()));
        Ok(found)
    }
    /// Whether an element goes by this name in a collection.
    fn has_name(&self, id: u32, name: &str) -> bool {
        let own = |attribute| self.attribute(id, attribute) == Ok(Some(name));
        own("id") || own("name") && self.element(id).is_ok_and(|e| e.namespace == HTML)
    }
    /// The element of a collection with this name, or the list of all controls that have it.
    pub fn item_named(&mut self, id: u32, name: &str) -> Answer {
        if name.is_empty() {
            return Ok(Value::Null);
        }
        let items = self.items(id)?.to_vec();
        let mut found = items.into_iter().filter(|id| self.has_name(*id, name));
        let (first, more) = (found.next(), found.next().is_some());
        let list = self.list(id)?;
        if more && list.what == What::Controls {
            let group = self.live(list.node, What::Group(name.to_owned()));
            return Ok(Value::Object(group));
        }
        Ok(first.into())
    }
    /// The radio buttons of a group.
    fn radios(&mut self, group: u32) -> Answer<Vec<u32>> {
        let mut all = self.items(group)?.to_vec();
        all.retain(|id| self.is(*id, "input") && self.input_type(*id) == "radio");
        Ok(all)
    }
}
/// `RadioNodeList.value`: the value of the radio button that is checked.
fn group_value(this: u32, _: &[Value]) -> Answer {
    dom(|dom| {
        let checked = dom.radios(this)?.into_iter().find(|id| dom.is_checked(*id));
        Ok(checked
            .map_or(Ok(String::new()), |id| dom.value_of(id))?
            .into())
    })
}
fn set_group_value(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let mut all = dom.radios(this)?.into_iter();
        if let Some(id) = all.find(|id| dom.value_of(*id).is_ok_and(|own| own == a[0].text())) {
            dom.check(id, true)?;
        }
        Ok(Value::Undefined)
    })
}
pub fn names(id: u32) -> Answer {
    dom(|dom| dom.names(id).map(Value::Texts))
}
/// Sets a property that is no member. False if the object has none of its own.
pub fn put(id: u32, name: &str, value: &str) -> Answer<bool> {
    dom(|dom| {
        if let Some(Object::Storage(_)) = dom.object(id) {
            dom.store(id, name, value)?;
            return Ok(true);
        }
        let Ok(List {
            node,
            what: What::Data,
            ..
        }) = dom.list(id)
        else {
            return Ok(false);
        };
        let node = *node;
        let wrong = |(at, _)| name[at + 1..].starts_with(|c: char| c.is_ascii_lowercase());
        if name.match_indices('-').any(wrong) {
            return Err(format!(
                "SyntaxError: '{name}' is not a valid property name."
            ));
        }
        dom.set_attribute(node, &data_attribute(name), value.to_owned())?;
        Ok(true)
    })
}
pub fn delete(id: u32, name: &str) -> Answer<bool> {
    dom(|dom| {
        if let Some(Object::Storage(entries)) = dom.objects.get_mut(id as usize) {
            entries.retain(|(key, _)| key != name);
            return Ok(true);
        }
        let Ok(List {
            node,
            what: What::Data,
            ..
        }) = dom.list(id)
        else {
            return Ok(false);
        };
        let node = *node;
        dom.remove_attribute(node, &data_attribute(name))?;
        Ok(true)
    })
}

fn token(text: &str) -> Answer<String> {
    if text.is_empty() {
        return Err("SyntaxError: The token must not be empty.".into());
    }
    if text.contains(|c: char| c.is_ascii_whitespace()) {
        return Err("InvalidCharacterError: The token must not contain a space.".into());
    }
    Ok(text.to_owned())
}
fn change(this: u32, arguments: &[Value], add: bool) -> Answer {
    let given: Vec<_> = arguments
        .iter()
        .map(|a| token(a.text()))
        .collect::<Answer<_>>()?;
    dom(|dom| {
        let mut all = dom.tokens(this)?.2;
        for token in given {
            if !add {
                all.retain(|own| *own != token);
            } else if !all.contains(&token) {
                all.push(token);
            }
        }
        dom.set_tokens(this, &all)?;
        Ok(Value::Undefined)
    })
}
fn toggle(this: u32, a: &[Value]) -> Answer {
    let token = token(a[0].text())?;
    dom(|dom| {
        let mut all = dom.tokens(this)?.2;
        let there = all.contains(&token);
        let wanted = match a[1] {
            Value::Bool(wanted) => wanted,
            _ => !there,
        };
        if wanted != there {
            if wanted {
                all.push(token);
            } else {
                all.retain(|own| *own != token);
            }
            dom.set_tokens(this, &all)?;
        }
        Ok(wanted.into())
    })
}
fn replace(this: u32, a: &[Value]) -> Answer {
    let (old, new) = (token(a[0].text())?, token(a[1].text())?);
    dom(|dom| {
        let mut all = dom.tokens(this)?.2;
        let Some(at) = all.iter().position(|own| *own == old) else {
            return Ok(false.into());
        };
        all[at].clone_from(&new);
        let mut seen = false;
        all.retain(|own| *own != new || !std::mem::replace(&mut seen, true));
        dom.set_tokens(this, &all)?;
        Ok(true.into())
    })
}
fn token_text(this: u32) -> Answer {
    dom(|dom| {
        let (node, attribute, _) = dom.tokens(this)?;
        Ok(dom.attribute(node, attribute)?.unwrap_or_default().into())
    })
}
fn supports(this: u32, a: &[Value]) -> Answer {
    let (element, attribute, _) = dom(|dom| dom.tokens(this))?;
    host()?.supports(element, attribute, &a[0].text().to_ascii_lowercase())
}
fn item(this: u32, a: &[Value]) -> Answer {
    let found = at(this, a[0].number() as usize)?;
    Ok(if found == Value::Undefined {
        Value::Null
    } else {
        found
    })
}
fn count(this: u32, _: &[Value]) -> Answer {
    length(this).map(Value::from)
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("FileList|NodeList|HTMLCollection|NamedNodeMap|DOMTokenList|StyleSheetList|CSSRuleList|MediaList|Storage|CSSStyleDeclaration", "length", "", Get, count),
    Member("FileList|NodeList|HTMLCollection|NamedNodeMap|DOMTokenList|StyleSheetList|CSSRuleList|MediaList", "item", "u", Call, item),
    Member("HTMLCollection|HTMLFormControlsCollection", "namedItem", "s", Call, |this, a| dom(|dom| dom.item_named(this, a[0].text()))),
    Member("RadioNodeList", "value", "", Get, group_value),
    Member("RadioNodeList", "value", "s", Set, set_group_value),
    Member("DOMTokenList", "add", "+s", Call, |this, a| change(this, a, true)),
    Member("DOMTokenList", "remove", "+s", Call, |this, a| change(this, a, false)),
    Member("DOMTokenList", "contains", "s", Call, |this, a| dom(|dom| Ok(dom.tokens(this)?.2.iter().any(|own| own == a[0].text()).into()))),
    Member("DOMTokenList", "toggle", "sB", Call, toggle),
    Member("DOMTokenList", "replace", "ss", Call, replace),
    Member("DOMTokenList", "supports", "s", Call, supports),
    Member("DOMTokenList", "value", "", Get, |this, _| token_text(this)),
    Member("DOMTokenList", "toString", "", Call, |this, _| token_text(this)),
    Member("DOMTokenList", "value", "s", Set, |this, a| dom(|dom| {
        let (node, attribute, _) = dom.tokens(this)?;
        dom.set_attribute(node, attribute, a[0].text().to_owned())?;
        Ok(Value::Undefined)
    })),
];
