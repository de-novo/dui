//! A web document: its tree, its events and the APIs that a page calls on it.
//!
//! The library has no I/O, clock or randomness. A JavaScript engine runs the page and reaches the
//! document through [`Host`](value::Host). An API that is not built fails with its name.
mod address;
pub mod api;
mod events;
mod nodes;
pub mod report;
mod selector;
mod style;
mod tasks;
pub mod value;
#[cfg(target_arch = "wasm32")]
mod wasm;

use address::Address;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
};
use value::{Answer, Host, Value};

/// The window and the document have fixed handles.
pub const WINDOW: u32 = 0;
pub const DOCUMENT: u32 = 1;
const LOCATION: u32 = 2;
const HISTORY: u32 = 3;
const SESSION: u32 = 4;
const PERFORMANCE: u32 = 5;
const NAVIGATOR: u32 = 6;

/// One object that the page can hold.
enum Object {
    Window,
    Document(Vec<u32>),
    Location,
    History,
    Session,
    Performance,
    Element(nodes::Element),
    Text(nodes::Text),
    Navigator,
    Fragment(Vec<u32>),
    /// The `style` of an element.
    Style(u32),
    /// The computed style of an element.
    Computed(u32),
    /// The `classList` of an element.
    Classes(u32),
    /// The elements with a tag name below a node, always as they are now.
    Collection(u32, &'static str),
    Media(bool),
    Css,
    /// A box whose layout is not known. Each number is NaN, as in the document worker.
    Box,
    /// It never reports a size, because no layout is known.
    Observer,
    /// The `relList` of a link.
    Relations,
    Event(events::Event),
    Channel([u32; 2]),
    Port(u32),
}

#[derive(Default)]
struct Dom {
    objects: Vec<Object>,
    listeners: BTreeMap<u32, Vec<events::Listener>>,
    address: Address,
    /// The width of the page.
    width: f64,
    /// The page's history state, a value that the host keeps.
    state: Option<Value>,
    session: BTreeMap<String, String>,
    tasks: VecDeque<tasks::Task>,
    timers: Vec<tasks::Timer>,
    last_timer: u32,
    /// Milliseconds since the page started. Only timers move it.
    now: f64,
    /// The animation rules of the linked sheets, by address.
    sheets: BTreeMap<String, style::Animations>,
    event: Option<u32>,
    places: Vec<nodes::Place>,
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
fn host<T>(run: impl FnOnce(&dyn Host) -> T) -> Result<T, String> {
    HOST.get().map(run).ok_or_else(|| "no host".to_owned())
}

/// The error of every API that is not built.
fn missing<T>(name: &str) -> Result<T, String> {
    Err(format!("the Rust DOM has no {name}"))
}

/// The place of an object's interface in `api::INTERFACES`.
pub fn interface_of(id: u32) -> u32 {
    dom(|dom| api::position(dom.interface(id)))
}

impl Dom {
    fn add(&mut self, object: Object) -> u32 {
        self.objects.push(object);
        self.objects.len() as u32 - 1
    }
    fn interface(&self, id: u32) -> &'static str {
        match self.objects.get(id as usize) {
            None | Some(Object::Window) => "Window",
            Some(Object::Document(_)) => "HTMLDocument",
            Some(Object::Location) => "Location",
            Some(Object::History) => "History",
            Some(Object::Session) => "Storage",
            Some(Object::Performance) => "Performance",
            Some(Object::Element(element)) => element.interface,
            Some(Object::Text(_)) => "Text",
            Some(Object::Navigator) => "Navigator",
            Some(Object::Fragment(_)) => "DocumentFragment",
            Some(Object::Style(_)) => "CSSStyleDeclaration",
            Some(Object::Computed(_)) => "CSSStyleDeclaration",
            Some(Object::Classes(_)) => "DOMTokenList",
            Some(Object::Collection(..)) => "HTMLCollection",
            Some(Object::Css) => "CSS",
            Some(Object::Media(_)) => "MediaQueryList",
            Some(Object::Box) => "DOMRect",
            Some(Object::Observer) => "ResizeObserver",
            Some(Object::Relations) => "DOMTokenList",
            Some(Object::Event(event)) => event.interface,
            Some(Object::Channel(_)) => "MessageChannel",
            Some(Object::Port(_)) => "MessagePort",
        }
    }
}

/// Starts the page from its built document. Answers the addresses of its module scripts.
pub fn open(html: &str, address: &str, width: f64) -> Answer {
    let address = Address::parse(address, None)?;
    dom(|dom| {
        *dom = Dom {
            address,
            width,
            objects: vec![
                Object::Window,
                Object::Document(Vec::new()),
                Object::Location,
                Object::History,
                Object::Session,
                Object::Performance,
                Object::Navigator,
            ],
            ..Dom::default()
        };
        dom.parse(html).map(Value::Text)
    })
}

/// One entry of the session storage that the selected state declares.
pub fn seed(key: &str, value: &str) -> Answer {
    dom(|dom| dom.session.insert(key.to_owned(), value.to_owned()));
    Ok(Value::Undefined)
}

/// Runs the next task or timer. True while there was one.
pub fn task() -> Answer {
    tasks::next()
}
/// Milliseconds since the page started.
pub fn now() -> f64 {
    dom(|dom| dom.now)
}

/// `element.click()` on the element at an address of element positions from the root down.
pub fn click(address: &str) -> Answer {
    let target = dom(|dom| dom.at(address))?;
    events::click(target)?;
    Ok(Value::Undefined)
}

#[cfg(test)]
mod tests;
