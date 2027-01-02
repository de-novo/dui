//! What is known about each request. A `RefCell` here is never borrowed while the page runs.
use super::{answer::Received, rules::Kind};
use crate::Output;
use js_sys::{FinalizationRegistry, JsString, WeakMap};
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
    /// The method and the address of the last `open`.
    pub address: RefCell<Option<(JsString, JsString)>>,
    pub is_synchronous: Cell<bool>,
    pub author_headers: Cell<bool>,
    #[cfg(feature = "dom")]
    pub blob: RefCell<Option<JsValue>>,
    #[cfg(feature = "dom")]
    pub range: RefCell<Option<String>>,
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
        self.address.replace(Some((method, url)));
        self.is_synchronous.set(synchronous);
        self.author_headers.set(false);
        #[cfg(feature = "dom")]
        self.range.take();
        self.sent.set(false);
        self.uploaded.set(None);
        self.received.replace(None);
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

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = WeakMap, typescript_type = "WeakMap<object, number>")]
    type Numbers;
    #[wasm_bindgen(constructor, js_class = "WeakMap")]
    fn new() -> Numbers;
    /// Not a number for an object that has none. As a number the answer crosses at once.
    #[wasm_bindgen(method, js_name = get)]
    fn find(this: &Numbers, object: &JsValue) -> f64;
    #[wasm_bindgen(method, js_name = set)]
    fn keep(this: &Numbers, object: &JsValue, number: f64);
}

/// The requests of the page. The upload and the response object can refer to their request, so the
/// page's own heap keeps them, by their request.
pub struct Requests {
    numbers: Numbers,
    uploads: WeakMap,
    objects: WeakMap,
    known: Rc<RefCell<BTreeMap<u32, Rc<Request>>>>,
    next: Cell<u32>,
    collected: FinalizationRegistry,
    new_upload: Box<dyn Fn() -> Output>,
}
impl Requests {
    pub fn new(new_upload: impl Fn() -> Output + 'static) -> Self {
        let known = Rc::new(RefCell::new(BTreeMap::new()));
        let kept: Rc<RefCell<BTreeMap<u32, Rc<Request>>>> = known.clone();
        let forget = Closure::<dyn Fn(u32)>::new(move |number| {
            let gone = kept.borrow_mut().remove(&number);
            drop(gone);
        });
        Self {
            numbers: Numbers::new(),
            uploads: WeakMap::new(),
            objects: WeakMap::new(),
            known,
            next: Cell::new(0),
            collected: FinalizationRegistry::new(forget.into_js_value().unchecked_ref()),
            new_upload: Box::new(new_upload),
        }
    }
    pub fn add(&self, object: &JsValue) {
        let number = self.next.get();
        self.next.set(number + 1);
        self.known.borrow_mut().insert(number, Rc::default());
        self.numbers.keep(object, number.into());
        self.collected.register(object, &number.into());
    }
    pub fn find(&self, object: &JsValue) -> Option<Rc<Request>> {
        let number = self.numbers.find(object);
        if number.is_nan() {
            return None;
        }
        self.known.borrow().get(&(number as u32)).cloned()
    }
    /// The upload object, once the page has asked for it. Nothing listens to it before that.
    pub fn known_upload(&self, object: &JsValue) -> Option<JsValue> {
        let upload = self.uploads.get(object.unchecked_ref());
        (!upload.is_undefined()).then_some(upload)
    }
    pub fn upload(&self, object: &JsValue) -> Output {
        if let Some(upload) = self.known_upload(object) {
            return Ok(upload);
        }
        let upload = (self.new_upload)()?;
        self.uploads.set(object.unchecked_ref(), &upload);
        Ok(upload)
    }
    /// The response object. It can be null, which is remembered too.
    pub fn object(&self, object: &JsValue) -> Option<JsValue> {
        let value = self.objects.get(object.unchecked_ref());
        (!value.is_undefined()).then_some(value)
    }
    pub fn keep_object(&self, object: &JsValue, value: &JsValue) {
        self.objects.set(object.unchecked_ref(), value);
    }
    pub fn forget_object(&self, object: &JsValue) {
        self.objects.delete(object.unchecked_ref());
    }
}
