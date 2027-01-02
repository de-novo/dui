//! XMLHttpRequest, as the standard describes it (https://xhr.spec.whatwg.org/), over the answers of
//! the selected state and the build. A request that nothing answers stays in flight.
mod answer;
#[cfg(feature = "dom")]
mod blob;
mod body;
mod rules;
mod state;

use crate::{
    Output, call, construct, function, get,
    handlers::handler_attributes,
    host,
    interface::{self, Call, Interface, exception, fire, fire_progress, type_error},
    network::{declared::Parts, record, served::absolute_url},
    text::{encoded_length, number_or_zero, text, units, unsigned},
};
use answer::Answer;
use js_sys::{Array, JsString, Uint8Array};
use rules::{DONE, HEADERS_RECEIVED, Kind, LOADING, OPENED, UNSENT};
use state::{Request, Requests};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::prelude::*;

const EVENTS: [&str; 7] = [
    "loadstart",
    "progress",
    "abort",
    "error",
    "load",
    "timeout",
    "loadend",
];
const STATES: [(&str, u32); 5] = [
    ("UNSENT", UNSENT),
    ("OPENED", OPENED),
    ("HEADERS_RECEIVED", HEADERS_RECEIVED),
    ("LOADING", LOADING),
    ("DONE", DONE),
];

fn invalid_state(message: &str) -> JsValue {
    exception("InvalidStateError", &message.into())
}
fn invalid_access(message: &str) -> JsValue {
    exception("InvalidAccessError", &message.into())
}

pub fn install() -> Output<()> {
    #[cfg(feature = "dom")]
    blob::watch()?;
    let window = host::window();
    let events = function(&window, "EventTarget")?;
    let target = Interface::new("XMLHttpRequestEventTarget", &events, &events, |_| Ok(()))?;
    handler_attributes(&target, &EVENTS)?;

    let creating = Rc::new(Cell::new(false));
    let allowed = creating.clone();
    let upload = Interface::new("XMLHttpRequestUpload", &target.class, &events, move |_| {
        if allowed.get() {
            Ok(())
        } else {
            Err(type_error("Illegal constructor"))
        }
    })?;

    let uploads = upload.class.clone();
    let requests = Rc::new(Requests::new(move || {
        creating.set(true);
        let upload = construct(&uploads, &[]);
        creating.set(false);
        upload
    }));
    let known = requests.clone();
    let request = Interface::new("XMLHttpRequest", &target.class, &events, move |object| {
        known.add(object);
        Ok(())
    })?;
    members(&request, &requests)?;
    handler_attributes(&request, &["readystatechange"])?;
    for (name, value) in STATES {
        request.constant(name, value)?;
    }
    for (name, interface) in [
        ("XMLHttpRequestEventTarget", target),
        ("XMLHttpRequestUpload", upload),
        ("XMLHttpRequest", request),
    ] {
        host::define(name, &interface.class)?;
    }
    Ok(())
}

/// One request while the page calls it.
struct Handle {
    this: JsValue,
    state: Rc<Request>,
    requests: Rc<Requests>,
}

fn members(request: &Interface, requests: &Rc<Requests>) -> Output<()> {
    let on = |run: fn(&Handle, &Call) -> Output| {
        let requests = requests.clone();
        move |page: Call| {
            let state = requests
                .find(&page.this)
                .ok_or_else(|| type_error("Illegal invocation"))?;
            let handle = Handle {
                this: page.this.clone(),
                state,
                requests: requests.clone(),
            };
            run(&handle, &page)
        }
    };
    request.method("open", 2, on(Handle::open))?;
    request.method("setRequestHeader", 2, on(Handle::set_request_header))?;
    request.method("send", 0, on(Handle::send))?;
    request.method("abort", 0, on(Handle::abort))?;
    request.method("getResponseHeader", 1, on(Handle::response_header))?;
    request.method("getAllResponseHeaders", 0, on(Handle::response_headers))?;
    request.method("overrideMimeType", 1, on(Handle::override_mime_type))?;
    request.getter("readyState", on(|it, _| Ok(it.state.state.get().into())))?;
    request.getter("upload", on(|it, _| it.requests.upload(&it.this)))?;
    request.getter(
        "status",
        on(|it, _| Ok(it.parts(|parts| parts.status.clone(), 0.into()))),
    )?;
    request.getter(
        "statusText",
        on(|it, _| Ok(it.parts(|parts| parts.status_text.clone(), "".into()))),
    )?;
    request.getter("responseURL", on(|it, _| Ok(it.response_url())))?;
    request.getter("responseText", on(Handle::response_text))?;
    request.getter("response", on(Handle::response))?;
    request.getter("responseXML", on(Handle::response_xml))?;
    request.attribute(
        "timeout",
        on(|it, _| Ok(it.state.timeout.get().into())),
        on(Handle::set_timeout),
    )?;
    request.attribute(
        "withCredentials",
        on(|it, _| Ok(it.state.credentials.get().into())),
        on(Handle::set_credentials),
    )?;
    request.attribute(
        "responseType",
        on(|it, _| Ok(it.state.kind.get().name().into())),
        on(Handle::set_response_type),
    )
}

const DONE_WITH_IT: Output = Ok(JsValue::UNDEFINED);

impl Handle {
    fn fire_upload(&self, name: &'static str, loaded: f64, total: f64) -> Output<()> {
        match self.requests.known_upload(&self.this) {
            Some(upload) => fire_progress(&upload, name, loaded, total),
            None => Ok(()),
        }
    }
    fn parts(&self, read: impl FnOnce(&Parts) -> JsValue, none: JsValue) -> JsValue {
        match self.state.received.borrow().as_ref() {
            Some(received) => read(&received.parts),
            None => none,
        }
    }
    fn response_url(&self) -> JsValue {
        match self.state.received.borrow().as_ref() {
            Some(received) => received.url.clone(),
            None => "".into(),
        }
    }

    // The limit never passes: an answer arrives at once, and without one the page is shown waiting.
    fn set_timeout(&self, page: &Call) -> Output {
        if self.state.synchronous() {
            return Err(invalid_access("A synchronous request has no timeout."));
        }
        self.state.timeout.set(unsigned(&page.arg(0))?);
        DONE_WITH_IT
    }
    fn set_credentials(&self, page: &Call) -> Output {
        if !rules::credentials_allowed(self.state.state.get(), self.state.sent.get()) {
            return Err(invalid_state("The request is already sent."));
        }
        self.state.credentials.set(page.arg(0).is_truthy());
        DONE_WITH_IT
    }

    fn open(&self, page: &Call) -> Output {
        let method = checked_method(&page.arg(0))?;
        let url = text(&page.arg(1))?;
        let absolute = absolute_url(&url)?;
        if absolute.is_falsy() {
            let message = JsString::from("\"")
                .concat(&url)
                .concat(&"\" is no address".into());
            return Err(exception("SyntaxError", &message));
        }
        let asynchronous = page.arg(2).is_undefined() || page.arg(2).is_truthy();
        let state = &self.state;
        if !rules::open_allowed(asynchronous, state.timeout.get(), state.kind.get()) {
            return Err(invalid_access(
                "A synchronous request has no timeout and no response type.",
            ));
        }
        #[cfg(feature = "dom")]
        let blob = blob::acquire(&absolute)?;
        self.stop_waiting()?;
        #[cfg(feature = "dom")]
        state.blob.replace(blob);
        state.open(method, absolute, !asynchronous);
        self.requests.forget_object(&self.this);
        if state.state.get() != OPENED {
            self.enter(OPENED)?;
        }
        DONE_WITH_IT
    }

    fn set_request_header(&self, page: &Call) -> Output {
        self.check_unsent()?;
        let (name, value) = (text(&page.arg(0))?, text(&page.arg(1))?);
        match rules::header(&units(&name), &units(&value)) {
            rules::Header::Invalid => {
                let message = JsString::from("The header \"")
                    .concat(&name)
                    .concat(&"\" is not valid.".into());
                return Err(exception("SyntaxError", &message));
            }
            // The browser sets that header itself and ignores the page.
            rules::Header::Reserved => {}
            rules::Header::Author => {
                self.state.author_headers.set(true);
                #[cfg(feature = "dom")]
                if self.state.blob.borrow().is_some()
                    && rules::matches_ascii(&units(&name), "range")
                {
                    // Multiple fields combine to a list, never a single byte range.
                    let mut range = self.state.range.borrow_mut();
                    *range = Some(if range.is_some() {
                        String::new()
                    } else {
                        String::from(value)
                            .trim_matches([' ', '\t', '\r', '\n'])
                            .to_owned()
                    });
                }
            }
        }
        DONE_WITH_IT
    }

    fn send(&self, page: &Call) -> Output {
        let opening = self.check_unsent()?;
        let Some((method, url)) = self.state.address.borrow().clone() else {
            return DONE_WITH_IT;
        };
        let body = page.arg(0);
        let bodiless = method == "GET" || method == "HEAD" || body.is_undefined();
        let body = if bodiless { JsValue::NULL } else { body };
        self.state.sent.set(true);
        let answer = || {
            let facts = answer::facts(&method, &url, &self.state, &body)?;
            answer::find(
                &url,
                &facts,
                #[cfg(feature = "dom")]
                &self.state,
            )
        };
        if self.state.synchronous() {
            let Answer::Received(received) = answer()? else {
                self.fail(None)?;
                return Err(exception(
                    "NetworkError",
                    &"A network error occurred.".into(),
                ));
            };
            self.state.received.replace(Some(received));
            self.finish(opening)?;
            return DONE_WITH_IT;
        }
        let uploaded = if body.is_null() {
            None
        } else {
            Some(body_length(&body)?)
        };
        self.state.uploaded.set(uploaded);
        fire_progress(&self.this, "loadstart", 0.0, 0.0)?;
        if let Some(bytes) = self.state.uploaded.get() {
            self.fire_upload("loadstart", 0.0, bytes)?;
        }
        // A handler of these events may have aborted the request, or opened another one.
        if !self.state.is_sending(opening) {
            return DONE_WITH_IT;
        }
        let received = match answer()? {
            Answer::Waiting(entry) => {
                self.state.waiting.replace(Some(entry));
                return DONE_WITH_IT;
            }
            Answer::Received(received) => Some(received),
            Answer::NetworkError => None,
        };
        let later = Handle {
            this: self.this.clone(),
            state: self.state.clone(),
            requests: self.requests.clone(),
        };
        interface::microtask(move || {
            if !later.state.is_sending(opening) {
                return Ok(());
            }
            match received {
                Some(received) => later.receive(received, opening),
                None => later.fail(Some("error")),
            }
        });
        DONE_WITH_IT
    }

    fn abort(&self, _: &Call) -> Output {
        self.stop_waiting()?;
        if rules::abort_fires(self.state.state.get(), self.state.sent.get()) {
            self.fail(Some("abort"))?;
        }
        if self.state.state.get() == DONE {
            self.state.state.set(UNSENT);
            self.forget_response();
        }
        DONE_WITH_IT
    }

    fn header(&self, name: &JsValue) -> JsValue {
        let headers = self.parts(|parts| parts.headers.clone(), JsValue::NULL);
        if headers.is_null() {
            return JsValue::NULL;
        }
        call(&headers, "get", std::slice::from_ref(name)).unwrap_or(JsValue::NULL)
    }
    fn response_header(&self, page: &Call) -> Output {
        Ok(text(&page.arg(0)).map_or(JsValue::NULL, |name| self.header(&name)))
    }
    fn response_headers(&self, _: &Call) -> Output {
        let headers = self.parts(|parts| parts.headers.clone(), Array::new().into());
        let lines = Array::from(&headers).into_iter().map(|entry| {
            let entry: Array = entry.unchecked_into();
            let part = |index| entry.get(index).as_string().unwrap_or_default();
            format!("{}: {}\r\n", part(0), part(1))
        });
        Ok(lines.collect::<String>().into())
    }
    fn override_mime_type(&self, page: &Call) -> Output {
        self.check_mutation(false)?;
        let name = text(&page.arg(0))?;
        let known = body::parse_mime(&name)?.is_some();
        let name = if known {
            name
        } else {
            "application/octet-stream".into()
        };
        self.state.forced_type.replace(Some(name));
        DONE_WITH_IT
    }

    fn set_response_type(&self, page: &Call) -> Output {
        self.check_mutation(self.state.synchronous())?;
        if let Some(kind) = Kind::named(&units(&text(&page.arg(0))?)) {
            self.state.kind.set(kind);
        }
        DONE_WITH_IT
    }
    fn response_text(&self, _: &Call) -> Output {
        if !self.state.kind.get().is_text() {
            return Err(invalid_state("The response is not text."));
        }
        self.decoded()
    }
    fn response(&self, _: &Call) -> Output {
        let kind = self.state.kind.get();
        if kind.is_text() {
            self.decoded()
        } else {
            self.object_of(kind)
        }
    }
    fn response_xml(&self, _: &Call) -> Output {
        let kind = self.state.kind.get();
        if !matches!(kind, Kind::Unset | Kind::Document) {
            return Err(invalid_state("The response is not a document."));
        }
        if kind == Kind::Unset && self.mime()?.is_html() {
            return Ok(JsValue::NULL);
        }
        self.object_of(Kind::Document)
    }

    fn check_mutation(&self, synchronous: bool) -> Output<()> {
        if self.state.state.get() >= LOADING {
            Err(invalid_state("The response has already arrived."))
        } else if synchronous {
            Err(invalid_access(
                "A synchronous request has no response type.",
            ))
        } else {
            Ok(())
        }
    }
    fn mime(&self) -> Output<body::Mime> {
        body::final_mime(
            self.header(&"content-type".into()).dyn_ref(),
            self.state.forced_type.borrow().as_ref(),
        )
    }
    fn bytes(&self) -> Option<Uint8Array> {
        self.state.received.borrow().as_ref()?.parts.body.clone()
    }
    fn decoded(&self) -> Output {
        match self.bytes() {
            Some(bytes) if self.state.state.get() >= LOADING => {
                body::decode(&bytes, &self.mime()?).map(Into::into)
            }
            _ => Ok("".into()),
        }
    }
    /// The page reads the same object each time.
    fn object_of(&self, kind: Kind) -> Output {
        if self.state.state.get() != DONE || self.state.received.borrow().is_none() {
            return Ok(JsValue::NULL);
        }
        if let Some(object) = self.requests.object(&self.this) {
            return Ok(object);
        }
        let object = body::response_object(kind, self.bytes(), &self.mime()?)?;
        self.requests.keep_object(&self.this, &object);
        Ok(object)
    }

    fn check_unsent(&self) -> Output<u32> {
        if rules::unsent(self.state.state.get(), self.state.sent.get()) {
            Ok(self.state.opening.get())
        } else {
            Err(invalid_state(
                "The request must be opened and not sent yet.",
            ))
        }
    }
    fn forget_response(&self) {
        self.state.received.replace(None);
        self.requests.forget_object(&self.this);
    }
    fn enter(&self, state: u32) -> Output<()> {
        self.state.state.set(state);
        fire(&self.this, "readystatechange")
    }
    fn stop_waiting(&self) -> Output<()> {
        match self.state.waiting.take() {
            Some(entry) => record::abort(&entry).map(drop),
            None => Ok(()),
        }
    }

    fn receive(&self, received: answer::Received, opening: u32) -> Output<()> {
        if let Some(bytes) = self.state.uploaded.take() {
            for name in ["progress", "load", "loadend"] {
                self.fire_upload(name, bytes, bytes)?;
            }
        }
        let filled = received.parts.length() > 0.0;
        self.state.received.replace(Some(received));
        self.enter(HEADERS_RECEIVED)?;
        if !self.state.is_at(opening, HEADERS_RECEIVED) {
            return Ok(());
        }
        if filled {
            self.enter(LOADING)?;
        }
        if self.state.opening.get() != opening || !rules::receiving(self.state.state.get()) {
            return Ok(());
        }
        self.finish(opening)
    }
    fn finish(&self, opening: u32) -> Output<()> {
        let loaded = self
            .state
            .received
            .borrow()
            .as_ref()
            .map_or(0.0, |it| it.parts.length());
        let total = number_or_zero(&self.header(&"content-length".into()));
        if !self.state.synchronous() {
            fire_progress(&self.this, "progress", loaded, total)?;
        }
        if !self.state.is_sending(opening) {
            return Ok(());
        }
        self.state.sent.set(false);
        self.enter(DONE)?;
        if !self.state.is_at(opening, DONE) {
            return Ok(());
        }
        fire_progress(&self.this, "load", loaded, total)?;
        fire_progress(&self.this, "loadend", loaded, total)
    }
    /// The request error steps. A synchronous request fires no event.
    fn fail(&self, event: Option<&'static str>) -> Output<()> {
        self.state.sent.set(false);
        self.forget_response();
        let Some(event) = event else {
            self.state.state.set(DONE);
            return Ok(());
        };
        self.enter(DONE)?;
        if self.state.uploaded.take().is_some() {
            self.fire_upload(event, 0.0, 0.0)?;
            self.fire_upload("loadend", 0.0, 0.0)?;
        }
        fire_progress(&self.this, event, 0.0, 0.0)?;
        fire_progress(&self.this, "loadend", 0.0, 0.0)
    }
}

/// The method of a request, in capitals when it is one of the common methods.
fn checked_method(value: &JsValue) -> Output<JsString> {
    let method = text(value)?;
    match rules::method(&units(&method)) {
        rules::Method::Invalid => {
            let message = JsString::from("\"")
                .concat(&method)
                .concat(&"\" is no method".into());
            Err(exception("SyntaxError", &message))
        }
        rules::Method::Forbidden => {
            let message = JsString::from("The method ")
                .concat(&method.to_upper_case())
                .concat(&" is not allowed.".into());
            Err(exception("SecurityError", &message))
        }
        rules::Method::Common => Ok(method.to_upper_case()),
        rules::Method::Other => Ok(method),
    }
}

fn body_length(body: &JsValue) -> Output<f64> {
    if let Some(text) = body.dyn_ref::<JsString>() {
        return Ok(encoded_length(text) as f64);
    }
    if !body.is_object() && !body.is_function() {
        return Ok(0.0);
    }
    let mut length = get(body, "byteLength")?;
    if length.is_null_or_undefined() {
        length = get(body, "size")?;
    }
    Ok(number_or_zero(&length))
}
