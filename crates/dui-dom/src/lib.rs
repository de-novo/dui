//! A web document: its tree, its events and the APIs that a page calls on it.
//!
//! The library has no I/O, clock or randomness. A JavaScript engine runs the page and reaches the
//! document through [`Host`](value::Host). An API that is not built fails with its name.
pub mod abort;
mod address;
mod attributes;
mod blob;
#[cfg(any(target_arch = "wasm32", test))]
mod blob_script;
mod computed;
mod controls;
mod cookies;
mod css;
mod custom;
mod document;
pub mod events;
pub mod focus;
pub mod fonts;
mod forms;
mod frames;
pub mod free;
pub mod lists;
mod markup;
pub mod media;
pub mod members;
mod nodes;
pub mod observers;
mod popover;
mod reader;
mod reflect;
mod revoked;
pub use revoked::RevokedUrls;
mod rules;
mod selection;
mod selector;
mod shadow;
mod sheet;
mod storage;
mod style;
mod tree;
pub mod value;
mod walker;
#[cfg(target_arch = "wasm32")]
mod wasm;
pub mod window;

use address::Address;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
};
use tree::{Kind, Node};
use value::{Answer, Host, Value};

/// These objects have fixed handles.
pub const WINDOW: u32 = 0;
pub const DOCUMENT: u32 = 1;
/// How many objects are there from the start. They never end.
const FIXED: u32 = 11;
const LOCATION: u32 = 2;
const HISTORY: u32 = 3;
const SESSION: u32 = 4;
const LOCAL: u32 = 5;
const PERFORMANCE: u32 = 6;
const NAVIGATOR: u32 = 7;
const SCREEN: u32 = 8;
/// `customElements`.
const ELEMENTS: u32 = 9;
const SELECTION: u32 = 10;

/// One object that the page can hold.
enum Object {
    Node(Node),
    Attribute(attributes::Node),
    Event(events::Event),
    Observer(observers::Observer),
    Record(observers::Record),
    List(lists::List),
    Signal(abort::Signal),
    Controller(u32),
    Validity(u32),
    Range(selection::TextRange),
    Rect([f64; 4]),
    FormData(forms::Entries),
    Blob(blob::Blob),
    Reader(reader::Reader),
    Walker(walker::Walker),
    Exception {
        name: String,
        message: String,
    },
    Storage(Vec<(String, String)>),
    Internals(custom::Internals),
    /// The inline style of an element or the style of a rule.
    Style(u32),
    /// The computed style of an element or of its pseudo-element.
    Computed(computed::Styled),
    Sheet(u32),
    Rule(rules::Rule),
    /// The media queries of the sheet of an element or of a rule.
    Media(u32),
    Implementation(u32),
    /// An object with no state of its own, by its interface.
    Plain(&'static str),
}

#[derive(Default)]
struct Dom {
    objects: free::Objects,
    listeners: BTreeMap<u32, Vec<events::Listener>>,
    /// How many listeners there were.
    listener: u64,
    /// The elements inside their own `click()`.
    clicked: BTreeSet<u32>,
    address: Address,
    cookies: Vec<cookies::Cookie>,
    history: window::History,
    observers: observers::Agent,
    custom: custom::Registry,
    /// Whether there was an element that says when it loaded, an `<iframe>` or a `<style>`.
    has_loads: bool,
    /// Whether an element got a shadow tree.
    has_shadows: bool,
    slots: shadow::Slots,
    /// Changes with each write to the tree or to an attribute.
    version: u64,
    /// How many of these changes only wrote a text.
    texts: u64,
    /// What a script found by a name of the window, and when.
    found: Option<(u64, String, Value)>,
    /// Each text that was the `id` or the `name` of an element. Not all of them still are.
    called: BTreeSet<String>,
    /// The lists that stay the same object, by their node and what they hold.
    lists: BTreeMap<(u32, lists::What), u32>,
    /// The `DOMImplementation` of each document that a page asked for.
    views: BTreeMap<u32, frames::Frame>,
    implementations: BTreeMap<u32, u32>,
    /// The element with the focus, unless that is the body.
    focused: Option<u32>,
    /// The dialog that `showModal` opened. The worker has that method, for one dialog of a page.
    modal: Option<u32>,
    /// The version of the document when the element with the focus was looked at.
    checked: u64,
    /// A change may hide the current focus target at the next frame.
    focus_style_changed: bool,
    /// The event that the page handles now.
    event: Option<u32>,
    delivery: Option<events::Delivery>,
    tasks: Vec<Option<window::Task>>,
    popovers: popover::Popovers,
    /// Every `NodeIterator`.
    iterators: Vec<u32>,
    /// Every `Range`. They follow each change of the tree.
    ranges: Vec<u32>,
    selected: Option<selection::Selected>,
    /// How many objects there were when a collection began.
    parting: Option<u32>,
    name: String,
    width: f64,
    height: f64,
    styles: computed::Styles,
}

thread_local! {
    static DOM: RefCell<Dom> = RefCell::new(Dom::default());
    static HOST: Cell<Option<&'static dyn Host>> = const { Cell::new(None) };
}

/// Borrows the document. Never call the page inside.
fn dom<T>(run: impl FnOnce(&mut Dom) -> T) -> T {
    DOM.with_borrow_mut(run)
}

pub fn use_host(host: &'static dyn Host) {
    HOST.set(Some(host));
}
fn host() -> Answer<&'static dyn Host> {
    HOST.get().ok_or_else(|| "no host".to_owned())
}

/// The error of every API that is not built.
fn missing<T>(name: &str) -> Answer<T> {
    Err(format!("the Rust DOM has no {name}"))
}
fn illegal<T>() -> Answer<T> {
    Err("TypeError: Illegal invocation".into())
}

/// Where the parser found an element, in bytes: where its start tag starts and ends and where its
/// raw text ends, or the whole element if its content is no raw text. Nothing if the page made it or the document has no tag for it.
pub fn place(id: u32) -> Answer {
    let place = dom(|dom| dom.element(id).ok().and_then(|element| element.place));
    Ok(place.map_or(Value::Null, |place| {
        Value::Texts(place.iter().map(usize::to_string).collect())
    }))
}

/// The place of an object's interface in the list of interfaces.
pub fn interface_of(id: u32) -> u32 {
    members::position(dom(|dom| dom.interface(id)))
}

impl Dom {
    fn add(&mut self, object: Object) -> u32 {
        self.objects.push(object)
    }
    fn object(&self, id: u32) -> Option<&Object> {
        self.objects.get(id as usize)
    }
    fn interface(&self, id: u32) -> &'static str {
        match self.object(id) {
            None => "Window",
            Some(Object::Node(node)) => match &node.kind {
                Kind::Document(_) => "Document",
                Kind::Doctype(_) => "DocumentType",
                Kind::Element(element) => element.interface,
                Kind::Text(_) => "Text",
                Kind::Comment(_) => "Comment",
                Kind::Fragment => "DocumentFragment",
                Kind::Shadow(_) => "ShadowRoot",
            },
            Some(Object::Attribute(_)) => "Attr",
            Some(Object::Event(event)) => event.interface,
            Some(Object::Observer(_)) => "MutationObserver",
            Some(Object::Record(_)) => "MutationRecord",
            Some(Object::List(list)) => list.interface(),
            Some(Object::Signal(_)) => "AbortSignal",
            Some(Object::Validity(_)) => "ValidityState",
            Some(Object::Range(_)) => "Range",
            Some(Object::Rect(_)) => "DOMRect",
            Some(Object::FormData(_)) => "FormData",
            Some(Object::Blob(blob)) => blob.interface(),
            Some(Object::Reader(_)) => "FileReader",
            Some(Object::Controller(_)) => "AbortController",
            Some(Object::Walker(walker)) => walker.interface,
            Some(Object::Exception { .. }) => "DOMException",
            Some(Object::Storage(_)) => "Storage",
            Some(Object::Internals(_)) => "ElementInternals",
            Some(Object::Style(_) | Object::Computed(_)) => "CSSStyleProperties",
            Some(Object::Sheet(_)) => "CSSStyleSheet",
            Some(Object::Rule(rule)) => rule.interface(),
            Some(Object::Media(_)) => "MediaList",
            Some(Object::Implementation(_)) => "DOMImplementation",
            Some(Object::Plain(interface)) => interface,
        }
    }
}

/// Starts the scope of a `Worker`, which has no document. Only the first of the fixed objects is
/// there for a script: the scope itself. The others keep their numbers, so that no object gets one.
pub fn open_worker() -> Answer {
    let fixed: Vec<_> = (0..FIXED).map(|_| Object::Plain("Window")).collect();
    dom(|dom| {
        *dom = Dom {
            objects: fixed.into(),
            ..Dom::default()
        }
    });
    Ok(Value::Undefined)
}

/// Starts the page from its built document.
pub fn open(html: &str, address: &str, width: f64, height: f64) -> Answer {
    let address = Address::parse(address, "")?;
    dom(|dom| {
        let plain = |interface| Object::Plain(interface);
        *dom = Dom {
            address,
            width,
            height,
            objects: vec![
                plain("Window"),
                Object::Node(Node::new(
                    Kind::Document(tree::Document::default()),
                    DOCUMENT,
                )),
                plain("Location"),
                plain("History"),
                Object::Storage(Vec::new()),
                Object::Storage(Vec::new()),
                plain("Performance"),
                plain("Navigator"),
                plain("Screen"),
                plain("CustomElementRegistry"),
                plain("Selection"),
            ]
            .into(),
            ..Dom::default()
        };
        dom.parse(DOCUMENT, html)?;
        dom.styles.initial_links = dom
            .elements_below(DOCUMENT)
            .filter(|&id| dom.is(id, "link"))
            .collect();
        Ok(Value::Undefined)
    })
}

#[cfg(test)]
mod tests;
