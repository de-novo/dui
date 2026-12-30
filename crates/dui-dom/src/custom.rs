//! Elements with a class of the page (HTML standard, "custom elements").
//!
//! A change of the tree or of an attribute only notes what the page has to hear. [`reacting`]
//! tells it once the change is complete and nothing of the document is borrowed.
use super::members::{Kind::*, Member};
use super::tree::{Element, HTML};
use super::value::{Answer, THROWN, Value};
use super::{DOCUMENT, Dom, ELEMENTS, dom, free::Names, host, illegal};
use std::collections::{BTreeMap, VecDeque};

/// These names belong to SVG and MathML.
const RESERVED: [&str; 8] = [
    "annotation-xml",
    "color-profile",
    "font-face",
    "font-face-format",
    "font-face-name",
    "font-face-src",
    "font-face-uri",
    "missing-glyph",
];

/// What an element has of a class of the page.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing. A definition can still come.
    #[default]
    Plain,
    /// Its constructor runs now or did not work.
    Failed,
    /// The place of its definition.
    Custom(usize),
}

struct Definition {
    name: String,
    /// The class and its callbacks are values of the page.
    class: u32,
    connected: Option<u32>,
    disconnected: Option<u32>,
    changed: Option<u32>,
    observed: Vec<String>,
    /// The elements that are upgraded now. One is taken when its constructor asks for it.
    upgraded: Vec<Option<u32>>,
}
enum Reaction {
    Upgrade(usize),
    Call(u32, Vec<Value>),
}
#[derive(Default)]
pub struct Registry {
    definitions: Vec<Definition>,
    /// Who waits for a definition: its name, a promise and what resolves it.
    waiting: Vec<(String, u32, u32)>,
    /// The elements that have to hear something, in the order in which they were noted.
    queue: Vec<u32>,
    reactions: BTreeMap<u32, VecDeque<Reaction>>,
}

impl Registry {
    pub fn names(&self, names: &mut Names) {
        let Self {
            definitions,
            waiting,
            queue,
            reactions,
        } = self;
        for definition in definitions {
            let Definition {
                class,
                connected,
                disconnected,
                changed,
                upgraded,
                name: _,
                observed: _,
            } = definition;
            names.held.push(*class);
            let callbacks = [connected, disconnected, changed];
            names.held.extend(callbacks.into_iter().flatten());
            names.objects.extend(upgraded.iter().flatten());
        }
        for (_, promise, resolve) in waiting {
            names.held.extend([promise, resolve]);
        }
        names.objects.extend(queue);
        for reaction in reactions.values().flatten() {
            if let Reaction::Call(function, arguments) = reaction {
                names.held.push(*function);
                arguments.iter().for_each(|value| names.value(value));
            }
        }
    }
    fn note(&mut self, id: u32, reaction: Reaction) {
        self.queue.push(id);
        self.reactions.entry(id).or_default().push_back(reaction);
    }
    fn next(&mut self, id: u32) -> Option<Reaction> {
        let own = self.reactions.get_mut(&id)?;
        let next = own.pop_front();
        if next.is_none() {
            self.reactions.remove(&id);
        }
        next
    }
}

impl Dom {
    /// The definition for an HTML element that the page makes in this document.
    fn definition(&self, name: &str, owner: u32) -> Option<usize> {
        // Only the document of the window has definitions.
        let mut all = self.custom.definitions.iter();
        all.position(|own| owner == DOCUMENT && own.name == name)
    }
    fn undefined(&self, id: u32) -> Option<usize> {
        let element = self.element(id).ok()?;
        if element.custom != State::Plain || !element.is_html() {
            return None;
        }
        self.definition(&element.name, self.node(id).ok()?.owner)
    }
    fn defined(&self, id: u32) -> Option<&Definition> {
        match self.element(id).ok()?.custom {
            State::Custom(at) => self.custom.definitions.get(at),
            State::Plain | State::Failed => None,
        }
    }
    /// Notes that an element becomes one of the page, if there is a definition for it.
    pub fn upgrade(&mut self, id: u32) {
        if let Some(at) = self.undefined(id) {
            self.custom.note(id, Reaction::Upgrade(at));
        }
    }
    /// Notes what the elements of an inserted tree have to hear.
    pub fn tell_connected(&mut self, node: u32) {
        if self.custom.definitions.is_empty() || !self.is_connected(node) {
            return;
        }
        for id in self.with_below(node) {
            match self.defined(id).map(|own| own.connected) {
                Some(Some(function)) => self.custom.note(id, Reaction::Call(function, Vec::new())),
                Some(None) => {}
                None => self.upgrade(id),
            }
        }
    }
    /// Notes the same for a tree that is about to be removed.
    pub fn tell_disconnected(&mut self, node: u32) {
        if self.custom.definitions.is_empty() || !self.is_connected(node) {
            return;
        }
        for id in self.with_below(node) {
            if let Some(function) = self.defined(id).and_then(|own| own.disconnected) {
                self.custom.note(id, Reaction::Call(function, Vec::new()));
            }
        }
    }
    fn with_below(&self, node: u32) -> Vec<u32> {
        std::iter::once(node)
            .chain(self.below(node))
            .filter(|id| self.is_element(*id))
            .collect()
    }
    /// Notes the change of an attribute that the class of the element observes.
    pub fn tell_changed(
        &mut self,
        id: u32,
        name: &str,
        namespace: Option<&str>,
        old: Option<&str>,
    ) {
        let Some(own) = self.defined(id) else {
            return;
        };
        let Some(function) = own.changed.filter(|_| own.observes(name)) else {
            return;
        };
        let new = self.element(id).ok().and_then(|element| {
            let mut all = element.attributes.iter();
            let own = all.find(|a| a.local() == name && a.namespace.as_deref() == namespace);
            own.map(|own| own.value.clone())
        });
        let arguments = change(name, old.map(str::to_owned), new, namespace);
        self.custom.note(id, Reaction::Call(function, arguments));
    }
    fn set_custom(&mut self, id: u32, state: State) -> Answer<()> {
        self.element_mut(id)?.custom = state;
        Ok(())
    }
}
impl Definition {
    fn observes(&self, name: &str) -> bool {
        self.observed.iter().any(|own| own == name)
    }
}
/// The arguments of `attributeChangedCallback`.
fn change(
    name: &str,
    old: Option<String>,
    new: Option<String>,
    namespace: Option<&str>,
) -> Vec<Value> {
    vec![
        name.into(),
        old.into(),
        new.into(),
        namespace.map(str::to_owned).into(),
    ]
}

/// Runs a change that the page asked for, and then what its elements have to hear of it. A change
/// inside of that tells its own elements before it returns.
pub fn reacting(run: impl FnOnce() -> Answer) -> Answer {
    let start = dom(|dom| dom.custom.queue.len());
    let answer = run();
    // The host keeps only what the page threw last, and a callback can throw too. No member changes
    // the tree itself and then gives on what the page threw, so nothing can wait here.
    debug_assert!(
        answer.as_ref().err().is_none_or(|error| error != THROWN)
            || dom(|dom| dom.custom.queue.len()) == start,
        "a reaction can replace what the page threw"
    );
    let mut at = start;
    while let Some(id) = dom(|dom| dom.custom.queue.get(at).copied()) {
        at += 1;
        while let Some(reaction) = dom(|dom| dom.custom.next(id)) {
            let ran = match reaction {
                Reaction::Upgrade(definition) => upgrade(id, definition),
                Reaction::Call(function, arguments) => host()?
                    .call(function, Value::Object(id), &arguments)
                    .map(drop),
            };
            match ran {
                Err(error) if error == THROWN => host()?.report(),
                other => other?,
            }
        }
    }
    if at > start {
        dom(|dom| dom.custom.queue.truncate(start));
    }
    answer
}
/// Gives an element that is there already the class of the page.
fn upgrade(id: u32, at: usize) -> Answer<()> {
    let class = dom(|dom| {
        // The same element can wait twice.
        if dom.element(id)?.custom != State::Plain {
            return Ok(None);
        }
        dom.set_custom(id, State::Failed)?;
        // After its constructor it hears of what it had before.
        let own = &dom.custom.definitions[at];
        let mut later = VecDeque::new();
        for attribute in &dom.element(id)?.attributes {
            let name = attribute.local();
            if let Some(function) = own.changed.filter(|_| own.observes(name)) {
                let new = Some(attribute.value.clone());
                let arguments = change(name, None, new, attribute.namespace.as_deref());
                later.push_back(Reaction::Call(function, arguments));
            }
        }
        if let Some(function) = own.connected.filter(|_| dom.is_connected(id)) {
            later.push_back(Reaction::Call(function, Vec::new()));
        }
        dom.custom.reactions.insert(id, later);
        let own = &mut dom.custom.definitions[at];
        own.upgraded.push(Some(id));
        Ok::<_, String>(Some(own.class))
    })?;
    let Some(class) = class else {
        return Ok(());
    };
    let made = host()?.construct(class);
    dom(|dom| dom.custom.definitions[at].upgraded.pop());
    let made = match made {
        Ok(Value::Object(made)) if made == id => Ok(()),
        Ok(_) => wrong("TypeError", "The constructor gave another object."),
        Err(error) => Err(error),
    };
    dom(|dom| {
        if made.is_ok() {
            dom.set_custom(id, State::Custom(at))?;
        } else {
            dom.custom.reactions.remove(&id);
        }
        made
    })
}
/// An exception that the page only sees in a report.
fn wrong<T>(name: &str, message: &str) -> Answer<T> {
    let error = dom(|dom| dom.exception(name, message));
    host()?.throw(&Value::Object(error));
    Err(THROWN.into())
}
/// `createElement` with the name of a definition. None if there is none.
pub fn make(name: &str, owner: u32) -> Answer<Option<u32>> {
    let class = dom(|dom| {
        let at = dom.definition(name, owner)?;
        Some(dom.custom.definitions[at].class)
    });
    let Some(class) = class else {
        return Ok(None);
    };
    match host()?.construct(class).and_then(|made| check(&made, name)) {
        Err(error) if error == THROWN => {
            host()?.report();
            // The page gets an element without its class.
            dom(|dom| {
                let mut element = Element::new(HTML, None, name);
                element.interface = "HTMLUnknownElement";
                element.custom = State::Failed;
                Ok(Some(dom.make_element(element, owner)))
            })
        }
        other => other.map(Some),
    }
}
/// What a constructor may not do to an element that `createElement` makes.
fn check(made: &Value, name: &str) -> Answer<u32> {
    let id = made.object().filter(|id| dom(|dom| dom.is_element(*id)));
    let Some(id) = id else {
        return wrong("TypeError", "The constructor gave no element.");
    };
    let fault = dom(|dom| {
        let element = dom.element(id)?;
        Ok::<_, String>(if !element.attributes.is_empty() {
            Some("attributes")
        } else if dom.first(id).is_some() {
            Some("children")
        } else if dom.parent(id).is_some() {
            Some("a parent")
        } else if !element.is(name) {
            Some("another name")
        } else {
            None
        })
    })?;
    match fault {
        Some(what) => wrong(
            "NotSupportedError",
            &format!("The new element must not have {what}."),
        ),
        None => Ok(id),
    }
}

/// The constructor of `HTMLElement`, which the class of the page calls with `super()`.
fn construct(a: &[Value]) -> Answer {
    dom(|dom| {
        let own = |own: &Definition| a[0] == Value::Held(own.class);
        let Some(at) = dom.custom.definitions.iter().position(own) else {
            return Err("TypeError: Illegal constructor".into());
        };
        let own = &mut dom.custom.definitions[at];
        match own.upgraded.last_mut() {
            Some(waiting) => waiting
                .take()
                .map(Value::Object)
                .ok_or_else(|| "TypeError: This instance is already constructed".to_owned()),
            None => {
                let mut element = Element::new(HTML, None, &own.name);
                element.custom = State::Custom(at);
                Ok(Value::Object(dom.make_element(element, DOCUMENT)))
            }
        }
    })
}
fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.contains('-')
        && !name.contains(|c: char| {
            c.is_ascii_uppercase() || c.is_ascii_whitespace() || "/>\0".contains(c)
        })
        && !RESERVED.contains(&name)
}
fn is_free(name: &str, class: u32) -> Answer<()> {
    let taken = dom(|dom| {
        let mut all = dom.custom.definitions.iter();
        all.any(|own| own.name == name || own.class == class)
    });
    if taken {
        return Err("NotSupportedError: The name or the class has a definition already.".into());
    }
    Ok(())
}
fn define(a: &[Value]) -> Answer {
    let (name, Value::Held(class)) = (a[0].text(), &a[1]) else {
        return Err("TypeError: The class of an element is a function.".into());
    };
    if !is_name(name) {
        return Err(format!(
            "SyntaxError: '{name}' is not a valid name of a custom element."
        ));
    }
    is_free(name, *class)?;
    let host = host()?;
    if let Value::Held(options) = a[2]
        && host.property(options, "extends", 'S')? != Value::Undefined
    {
        // Left out as in Safari. No app that was read asks for it.
        return Err("NotSupportedError: A class for a built-in element is not supported.".into());
    }
    let Value::Held(prototype) = host.property(*class, "prototype", '*')? else {
        return Err("TypeError: The prototype of the class is no object.".into());
    };
    let callback = |name| {
        let value = host.property(prototype, name, 'F')?;
        Ok::<_, String>(if let Value::Held(function) = value {
            Some(function)
        } else {
            None
        })
    };
    let connected = callback("connectedCallback")?;
    let disconnected = callback("disconnectedCallback")?;
    let changed = callback("attributeChangedCallback")?;
    let mut observed = Vec::new();
    if changed.is_some()
        && let Value::Texts(all) = host.property(*class, "observedAttributes", 'L')?
    {
        observed = all;
    }
    // Reading them ran code of the page.
    is_free(name, *class)?;
    dom(|dom| {
        dom.custom.definitions.push(Definition {
            name: name.to_owned(),
            class: *class,
            connected,
            disconnected,
            changed,
            observed,
            upgraded: Vec::new(),
        });
        for id in dom.with_below(DOCUMENT) {
            dom.upgrade(id);
        }
    });
    let own = |own: &mut (String, u32, u32)| own.0 == name;
    let waiting: Vec<_> = dom(|dom| dom.custom.waiting.extract_if(.., own).collect());
    for (_, _, resolve) in waiting {
        host.call(resolve, Value::Undefined, &[a[1].clone()])?;
    }
    Ok(Value::Undefined)
}
fn when_defined(a: &[Value]) -> Answer {
    let name = a[0].text();
    let waiting = dom(|dom| {
        let mut all = dom.custom.waiting.iter();
        all.find(|own| own.0 == name).map(|own| own.1)
    });
    if let Some(promise) = waiting {
        return Ok(Value::Held(promise));
    }
    let host = host()?;
    let Value::Held(made) = host.promise()? else {
        return illegal();
    };
    let part = |name| {
        let Value::Held(part) = host.property(made, name, '*')? else {
            return illegal();
        };
        Ok(part)
    };
    let promise = part("promise")?;
    let class = get(a)?;
    if !is_name(name) {
        let error = dom(|dom| dom.exception("SyntaxError", "This is no name of an element."));
        host.call(part("reject")?, Value::Undefined, &[Value::Object(error)])?;
    } else if class != Value::Undefined {
        host.call(part("resolve")?, Value::Undefined, &[class])?;
    } else {
        let resolve = part("resolve")?;
        dom(|dom| {
            let own = (name.to_owned(), promise, resolve);
            dom.custom.waiting.push(own);
        });
    }
    Ok(Value::Held(promise))
}
fn get(a: &[Value]) -> Answer {
    dom(|dom| {
        let mut all = dom.custom.definitions.iter();
        let own = all.find(|own| own.name == a[0].text());
        Ok(own.map_or(Value::Undefined, |own| Value::Held(own.class)))
    })
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Window", "customElements", "", Get, |_, _| Ok(Value::Object(ELEMENTS))),
    Member("CustomElementRegistry", "define", "sfD", Call, |_, a| define(a)),
    Member("CustomElementRegistry", "get", "s", Call, |_, a| get(a)),
    Member("CustomElementRegistry", "whenDefined", "s", Call, |_, a| when_defined(a)),
    Member("HTMLElement", "", "T", New, |_, a| construct(a)),
];
