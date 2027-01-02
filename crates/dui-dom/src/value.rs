//! Values that cross between JavaScript and the DOM.
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    /// A handle of an object of this DOM.
    Object(u32),
    /// A JavaScript value that the host keeps.
    Held(u32),
    /// A new array of the page with objects of this DOM.
    Objects(Vec<u32>),
    /// A new array of the page with texts.
    Texts(Vec<String>),
    /// Bytes, which the page gets as an array of its own.
    Bytes(Rc<[u8]>),
}

/// An error starts with the name of its class, as `NotFoundError: …`, or it is [`THROWN`].
pub type Answer<T = Value> = Result<T, String>;
/// A script of the page threw. The host keeps what it threw.
pub const THROWN: &str = "thrown";

/// What the DOM needs from the JavaScript side. No DOM state may be borrowed during a call: the
/// page can come back in.
pub trait Host {
    /// Compile inline event source in the document realm.
    fn compile_handler(&self, source: &str) -> Answer;
    /// Calls a function or an object that listens. Without `this`, the object is a node filter.
    fn call(&self, function: u32, this: Value, arguments: &[Value]) -> Answer;
    /// Makes an object with a class of the page.
    fn construct(&self, class: u32) -> Answer;
    /// A new promise of the page as an object with `promise`, `resolve` and `reject`.
    fn promise(&self) -> Answer;
    /// Reads a member of a JavaScript object and converts it, as `members::convert` describes.
    fn property(&self, object: u32, name: &str, kind: char) -> Answer;
    /// Options that are yes or no, read in this order. `None` for one that is not given.
    fn flags(&self, object: u32, names: &[&str]) -> Answer<Vec<Option<bool>>>;
    /// Reports what the page threw last, as a browser reports an exception of a listener.
    fn report(&self);
    /// Calls `observers::notify` with this value after the script that runs now.
    fn microtask(&self, own: bool);
    /// Goes to another address or loads this one again, which can come back to `window::navigate`.
    fn leave(&self, address: &str, replace: bool) -> Answer<()>;
    fn reload(&self) -> Answer<()>;
    /// Moves in the history, which can come back to `window::traverse`.
    fn traverse(&self, delta: i32) -> Answer<()>;
    /// Calls `window::run` with this number in a task of its own, after some milliseconds.
    fn queue(&self, task: usize, delay: f64);
    /// Keeps a value that the page gets as an exception. The answer then is [`THROWN`].
    fn throw(&self, value: &Value);
    /// Says that a browser would leave the page or show something here, which nothing does.
    fn not_implemented(&self, what: &str);
    /// The element with the focus cannot have it any more. Calls `focus::fix` in a later task.
    fn lose_focus(&self);
    /// Milliseconds since the page started.
    fn now(&self) -> f64;
    /// How far the page is scrolled, to the right for 0 and down for 1.
    fn scroll(&self, axis: u32) -> f64;
    /// The date of the page in milliseconds since 1970.
    fn date(&self) -> f64;
    /// Does what a click on this element does. It can come back to `events::activate`.
    fn activate(&self, element: u32, event: u32) -> Answer<()>;
    /// Test one nonempty value against the HTML pattern in the host engine.
    fn matches_pattern(&self, pattern: &str, text: &str) -> bool;
    /// An `ArrayBuffer` of the page.
    fn buffer(&self, bytes: Rc<[u8]>) -> Answer;
    /// Decode with one label. Only an unsupported label returns None.
    fn decode(&self, bytes: &[u8], label: &str) -> Answer<Option<Value>>;
    /// A measured CSS box dimension, or None after a recorded unresolved read.
    fn used_size(&self, element: u32, name: &str, border_box: bool) -> Answer<Option<f64>>;
    /// Whether the list of keywords in this attribute knows this one.
    fn supports(&self, element: u32, attribute: &str, keyword: &str) -> Answer;
    /// The parts of an address, in the order of `address::PARTS`. None if it is no address.
    /// `change` names a part and its new text.
    fn address(&self, text: &str, base: &str, change: Option<(&str, &str)>) -> Option<Vec<String>>;
}

impl Value {
    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::Undefined
            | Self::Null
            | Self::Bool(_)
            | Self::Number(_)
            | Self::Object(_)
            | Self::Held(_)
            | Self::Objects(_)
            | Self::Texts(_)
            | Self::Bytes(_) => "",
        }
    }
    pub fn number(&self) -> f64 {
        if let Self::Number(value) = self {
            *value
        } else {
            0.0
        }
    }
    /// The object of an argument that can also be null.
    pub fn object(&self) -> Option<u32> {
        if let Self::Object(id) = self {
            Some(*id)
        } else {
            None
        }
    }
    pub fn is_true(&self) -> bool {
        *self == Self::Bool(true)
    }
}
impl From<Option<u32>> for Value {
    fn from(id: Option<u32>) -> Self {
        id.map_or(Self::Null, Self::Object)
    }
}
impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}
impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}
impl From<Option<String>> for Value {
    fn from(text: Option<String>) -> Self {
        text.map_or(Self::Null, Self::Text)
    }
}
impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}
impl From<usize> for Value {
    fn from(value: usize) -> Self {
        Self::Number(value as f64)
    }
}
