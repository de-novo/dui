//! What is known about each request. A `RefCell` here is never borrowed while the page runs.
use super::{answer::Received, rules::Kind};
use js_sys::{Array, FinalizationRegistry, JsString, WeakMap};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};
use wasm_bindgen::prelude::*;

#[derive(Default)]
pub struct Request {
    pub state: Cell<u32>,
    /// Counts `open`. Work of an earlier opening stops when it finds another number.
    pub opening: Cell<u32>,
    pub method: RefCell<JsString>,
    pub url: RefCell<JsString>,
    pub is_synchronous: Cell<bool>,
    pub author_headers: Cell<bool>,
    pub sent: Cell<bool>,
    pub waiting: RefCell<Option<JsValue>>,
    pub uploaded: Cell<Option<f64>>,
    /// Empty for a network error too.
    pub received: RefCell<Option<Received>>,
    pub forced_type: RefCell<Option<JsString>>,
    pub kind: Cell<Kind>,
    pub timeout: Cell<u32>,
    pub credentials: Cell<bool>,
}
impl Request {
    pub fn open(&self, method: JsString, url: JsString, synchronous: bool) {
        self.opening.set(self.opening.get() + 1);
        self.method.replace(method);
        self.url.replace(url);
        self.is_synchronous.set(synchronous);
        self.author_headers.set(false);
        self.sent.set(false);
        self.uploaded.set(None);
        self.received.replace(None);
    }
    pub fn address(&self) -> (JsString, JsString) {
        (self.method.borrow().clone(), self.url.borrow().clone())
    }
    pub fn synchronous(&self) -> bool {
        self.is_synchronous.get()
    }
    pub fn is_sending(&self, opening: u32) -> bool {
        self.opening.get() == opening && self.sent.get()
    }
    pub fn is_at(&self, opening: u32, state: u32) -> bool {
        self.opening.get() == opening && self.state.get() == state
    }
}

const NUMBER: u32 = 0;
const UPLOAD: u32 = 1;
const OBJECT: u32 = 2;

/// The requests of the page. The upload and the response object can refer to their request, so the
/// page's own heap keeps them: in the entry of the request in `entries`.
pub struct Requests {
    entries: WeakMap,
    known: Rc<RefCell<BTreeMap<u32, Rc<Request>>>>,
    next: Cell<u32>,
    collected: FinalizationRegistry,
}
impl Requests {
    pub fn new() -> Self {
        let known = Rc::new(RefCell::new(BTreeMap::new()));
        let kept: Rc<RefCell<BTreeMap<u32, Rc<Request>>>> = known.clone();
        let forget = Closure::<dyn Fn(u32)>::new(move |number| {
            let gone = kept.borrow_mut().remove(&number);
            drop(gone);
        });
        Self {
            entries: WeakMap::new(),
            known,
            next: Cell::new(0),
            collected: FinalizationRegistry::new(forget.into_js_value().unchecked_ref()),
        }
    }
    pub fn add(&self, object: &JsValue, upload: &JsValue) {
        let number = self.next.get();
        self.next.set(number + 1);
        self.known.borrow_mut().insert(number, Rc::default());
        self.entries
            .set(object.unchecked_ref(), &Array::of2(&number.into(), upload));
        self.collected.register(object, &number.into());
    }
    fn entry(&self, object: &JsValue) -> Option<Array> {
        self.entries.get(object.unchecked_ref()).dyn_into().ok()
    }
    pub fn find(&self, object: &JsValue) -> Option<Rc<Request>> {
        let number = self.entry(object)?.get(NUMBER).as_f64()?;
        self.known.borrow().get(&(number as u32)).cloned()
    }
    pub fn upload(&self, object: &JsValue) -> JsValue {
        self.entry(object)
            .map_or(JsValue::UNDEFINED, |entry| entry.get(UPLOAD))
    }
    /// The response object. It can be null, which is remembered too.
    pub fn object(&self, object: &JsValue) -> Option<JsValue> {
        let entry = self.entry(object)?;
        (entry.length() > OBJECT).then(|| entry.get(OBJECT))
    }
    pub fn keep_object(&self, object: &JsValue, value: &JsValue) {
        if let Some(entry) = self.entry(object) {
            entry.set(OBJECT, value.clone());
        }
    }
    pub fn forget_object(&self, object: &JsValue) {
        if let Some(entry) = self.entry(object) {
            entry.set_length(OBJECT);
        }
    }
}
