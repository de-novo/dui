//! The facts of a request that decide whether a recorded answer may be used.
use super::{
    is_same,
    rules::{self, BODY_LIMIT, Part, QUERY_FIELDS, Query, Replay},
    served,
};
use crate::{
    Output, call, field, fixed, get, interface, object,
    text::{decode_utf8, text},
};
use js_sys::{Array, ArrayBuffer, Function, JsString, Object, Promise, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = URL)]
    pub type Url;
    #[wasm_bindgen(constructor, js_class = "URL", catch)]
    pub fn new(text: &JsString) -> Result<Url, JsValue>;
    #[wasm_bindgen(method, getter)]
    fn protocol(this: &Url) -> JsString;
    #[wasm_bindgen(method, getter)]
    pub fn origin(this: &Url) -> JsString;
    #[wasm_bindgen(method, getter)]
    pub fn username(this: &Url) -> JsString;
    #[wasm_bindgen(method, getter)]
    pub fn password(this: &Url) -> JsString;
    #[wasm_bindgen(method, getter, js_name = searchParams)]
    fn parameters(this: &Url) -> Parameters;
    type Parameters;
    #[wasm_bindgen(method)]
    fn has(this: &Parameters, name: &str) -> bool;
    #[wasm_bindgen(method, js_name = get)]
    fn find(this: &Parameters, name: &str) -> JsValue;
    #[wasm_bindgen(method, js_name = getAll)]
    fn all(this: &Parameters, name: &str) -> Array;

    type Headers;
    #[wasm_bindgen(constructor, catch)]
    fn new(list: &JsValue) -> Result<Headers, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn keys(this: &Headers) -> Result<js_sys::Iterator, JsValue>;
}

/// Whether a value of the page is this text.
pub fn is(value: &JsValue, text: &'static str) -> bool {
    *value == fixed(text)
}

#[derive(Clone)]
pub enum Graphql {
    Absent,
    Query(JsValue),
    /// Why the query of the request is not known.
    Unknown(JsValue),
}
impl Graphql {
    pub fn fields(&self) -> Option<(&'static str, JsValue)> {
        match self {
            Self::Absent => None,
            Self::Query(query) => Some(("graphql", query.clone())),
            Self::Unknown(reason) => Some(("graphqlBody", reason.clone())),
        }
    }
}
#[derive(Clone)]
pub struct Facts {
    pub method: JsString,
    pub mode: JsString,
    pub credentials: JsString,
    pub author_headers: bool,
    pub body: bool,
    /// The page itself asked for credentials.
    pub explicit: bool,
    pub graphql: Graphql,
}
impl Facts {
    pub fn is_get(&self) -> bool {
        is(&self.method, "GET")
    }
    pub fn fields(&self) -> [(&'static str, JsValue); 6] {
        [
            ("method", self.method.clone().into()),
            ("mode", self.mode.clone().into()),
            ("credentials", self.credentials.clone().into()),
            ("hasAuthorHeaders", self.author_headers.into()),
            ("hasBody", self.body.into()),
            ("explicitCredentials", self.explicit.into()),
        ]
    }
    pub fn object(&self) -> Output<Object> {
        let mut fields = self.fields().to_vec();
        fields.extend(self.graphql.fields());
        object(&fields)
    }
    /// The facts that a file of the host states.
    pub fn from_object(facts: &JsValue) -> Output<Self> {
        let (query, unknown) = (get(facts, "graphql")?, get(facts, "graphqlBody")?);
        Ok(Self {
            method: get(facts, "method")?.unchecked_into(),
            mode: get(facts, "mode")?.unchecked_into(),
            credentials: get(facts, "credentials")?.unchecked_into(),
            author_headers: get(facts, "hasAuthorHeaders")?.is_truthy(),
            body: get(facts, "hasBody")?.is_truthy(),
            explicit: get(facts, "explicitCredentials")? != JsValue::FALSE,
            graphql: if query.is_truthy() {
                Graphql::Query(query)
            } else if unknown.is_truthy() {
                Graphql::Unknown(unknown)
            } else {
                Graphql::Absent
            },
        })
    }

    /// Why no file answers the request, wherever it goes.
    pub fn refusal(&self) -> Option<&'static str> {
        self.replay(true, false, false).refusal()
    }
    /// Why no recorded answer may be used for the request.
    pub fn refusal_at(&self, url: &JsString) -> Output<Option<&'static str>> {
        let Ok(url) = Url::new(url) else {
            return Ok(Some("the request URL is invalid"));
        };
        let protocol = url.protocol();
        let http = is(&protocol, "http:") || is(&protocol, "https:");
        let same_origin = is_same(&url.origin(), &served::executed_origin());
        let credentials = self.explicit && is(&self.credentials, "include");
        Ok(self.replay(http, same_origin, credentials).refusal())
    }
    fn replay(&self, http: bool, same_origin: bool, credentials: bool) -> Replay {
        Replay {
            http,
            get: self.is_get(),
            body: self.body,
            author_headers: self.author_headers,
            same_origin,
            credentials,
        }
    }
}

/// What is known about the body of a request.
pub enum Body {
    Absent,
    Text(JsString),
    Unsupported,
    OverLimit,
}
pub fn read_body(body: &JsValue) -> Output<Body> {
    if body.is_null_or_undefined() {
        return Ok(Body::Absent);
    }
    if let Some(text) = body.dyn_ref::<JsString>() {
        // A unit takes three bytes at most. Only a long text has to be counted.
        let fits = text.length() <= BODY_LIMIT / 3
            || text.length() <= BODY_LIMIT
                && crate::text::encoded_length(text) <= BODY_LIMIT as usize;
        return Ok(if fits {
            Body::Text(text.clone())
        } else {
            Body::OverLimit
        });
    }
    // The page can hand over a short view of a larger buffer.
    let view = ArrayBuffer::is_view(body);
    if !view && !body.is_instance_of::<ArrayBuffer>() {
        return Ok(Body::Unsupported);
    }
    let length = get(body, "byteLength")?.as_f64().unwrap_or(0.0);
    if length > f64::from(BODY_LIMIT) {
        return Ok(Body::OverLimit);
    }
    // No view can be made of a buffer that was transferred. It reads as empty.
    if length == 0.0 {
        return Ok(Body::Text("".into()));
    }
    let bytes = if view {
        let start = get(body, "byteOffset")?.as_f64().unwrap_or(0.0);
        let buffer = get(body, "buffer")?;
        Uint8Array::new_with_byte_offset_and_length(&buffer, start as u32, length as u32)
    } else {
        Uint8Array::new(body)
    };
    Ok(Body::Text(decode_utf8(&bytes)?))
}

fn is_plain(value: &JsValue) -> bool {
    value.is_object() && !Array::is_array(value)
}
fn parameter(text: &JsValue) -> Part {
    match text.dyn_ref::<JsString>() {
        Some(text) if text.length() > 0 => match parse(text) {
            Ok(value) if is_plain(&value) => Part::Fine,
            Ok(_) => Part::NotObject,
            Err(_) => Part::NotJson,
        },
        _ => Part::Fine,
    }
}
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = JSON, catch)]
    fn parse(text: &JsString) -> Result<JsValue, JsValue>;
}
fn query(error: Option<&'static str>, query: JsValue, operation: JsValue) -> Output<Graphql> {
    if let Some(error) = error {
        return Ok(Graphql::Unknown(fixed(error)));
    }
    let query = object(&[("query", query), ("operationName", operation)])?;
    Ok(Graphql::Query(query.into()))
}

/// The GraphQL query of a request: in the address of a GET, in the body of any other.
pub fn graphql(get: bool, url: &JsString, body: &Body) -> Output<Graphql> {
    if get { in_address(url) } else { in_body(body) }
}
fn in_address(url: &JsString) -> Output<Graphql> {
    if !url.includes("?", 0) {
        return Ok(Graphql::Absent);
    }
    let Ok(url) = Url::new(url) else {
        return Ok(Graphql::Absent);
    };
    let fields = url.parameters();
    if !fields.has("query") {
        return Ok(Graphql::Absent);
    }
    let twice = QUERY_FIELDS
        .iter()
        .position(|name| fields.all(name).length() > 1);
    if let Some(index) = twice {
        return Ok(Graphql::Unknown(fixed(rules::duplicate_field(index))));
    }
    let facts = Query {
        object: true,
        present: true,
        text: true,
        operation: true,
        variables: parameter(&fields.find("variables")),
        extensions: parameter(&fields.find("extensions")),
    };
    let mut operation = fields.find("operationName");
    if operation.is_falsy() {
        operation = JsValue::NULL;
    }
    query(facts.error(), fields.find("query"), operation)
}
fn in_body(body: &Body) -> Output<Graphql> {
    let unknown = |reason| Ok(Graphql::Unknown(fixed(reason)));
    let text = match body {
        Body::Absent => return Ok(Graphql::Absent),
        Body::Unsupported => return unknown("unsupported-body"),
        Body::OverLimit => return unknown("body-over-limit"),
        Body::Text(text) => text,
    };
    let Ok(parsed) = parse(text) else {
        return unknown("invalid-json");
    };
    if !is_plain(&parsed) {
        return unknown("not-an-object");
    }
    let has = |key| Object::has_own(parsed.unchecked_ref::<Object>(), &fixed(key));
    let own = |key| {
        if has(key) {
            get(&parsed, key)
        } else {
            Ok(JsValue::UNDEFINED)
        }
    };
    let part = |value: JsValue| {
        if value.is_null_or_undefined() || is_plain(&value) {
            Part::Fine
        } else {
            Part::NotObject
        }
    };
    let (asked, mut operation) = (own("query")?, own("operationName")?);
    if operation.is_undefined() {
        operation = JsValue::NULL;
    }
    let facts = Query {
        object: true,
        present: has("query"),
        text: asked.is_string(),
        operation: operation.is_null() || operation.is_string(),
        variables: part(own("variables")?),
        extensions: part(own("extensions")?),
    };
    query(facts.error(), asked, operation)
}

/// Only the presence of author headers matters. A list that cannot be read is no proof that there
/// are none. The headers of the page's `Request` count only when its options name no list.
fn author_headers(input: &JsValue, init: &JsValue) -> bool {
    let list = |owner: &JsValue| -> Output<Option<bool>> {
        let list = field(owner, "headers")?;
        if list.is_null_or_undefined() {
            return Ok(list.is_null().then_some(false));
        }
        let first = Headers::new(&list)?.keys()?.next()?;
        Ok(Some(!first.done()))
    };
    list(init)
        .and_then(|own| own.map_or_else(|| list(input), |own| Ok(Some(own))))
        .map_or(true, |present| present == Some(true))
}

/// `init?.name ?? input?.name`
pub fn option(input: &JsValue, init: &JsValue, name: &'static str) -> Output {
    let own = field(init, name)?;
    if own.is_null_or_undefined() {
        field(input, name)
    } else {
        Ok(own)
    }
}

/// A `fetch` call of the page: its arguments and the address they name.
#[derive(Clone)]
pub struct Asked {
    pub url: JsString,
    pub input: JsValue,
    pub init: JsValue,
}
pub enum Read {
    Known(Facts),
    /// The text of the body of a `Request`.
    Reading(Promise),
}
impl Asked {
    pub fn read(&self) -> Output<Read> {
        let own = (self.init.is_object() || self.init.is_function())
            && Object::has_own(self.init.unchecked_ref::<Object>(), &fixed("body"));
        let body = field(if own { &self.init } else { &self.input }, "body")?;
        let known = read_body(&body)?;
        // An option without a body replaces the one of the `Request` as a text does.
        if !own
            && matches!(known, Body::Unsupported)
            && field(&self.input, "clone")?.is_function()
            // A body that was read already, or fails, stays unknown.
            && let Ok(text) = call(&self.input, "clone", &[]).and_then(|copy| call(&copy, "text", &[]))
        {
            return Ok(Read::Reading(Promise::resolve(&text)));
        }
        self.facts(!body.is_null_or_undefined(), &known)
            .map(Read::Known)
    }
    fn facts(&self, body: bool, known: &Body) -> Output<Facts> {
        let named = |name, other| {
            let value = option(&self.input, &self.init, name)?;
            if value.is_null_or_undefined() {
                Ok(fixed(other).unchecked_into())
            } else {
                text(&value)
            }
        };
        let method = named("method", "GET")?.to_upper_case();
        let mode = named("mode", "cors")?;
        let credentials = named("credentials", "same-origin")?;
        Ok(Facts {
            author_headers: author_headers(&self.input, &self.init),
            body,
            explicit: is(&credentials, "include"),
            graphql: graphql(is(&method, "GET"), &self.url, known)?,
            method,
            mode,
            credentials,
        })
    }

    /// The facts once the text is read. The page's own heap keeps what they need: a body may never end.
    pub fn after(&self, text: &Promise) -> Promise {
        Promise::new(&mut |resolve, reject| {
            let state = || {
                let asked = [
                    self.url.clone().into(),
                    self.input.clone(),
                    self.init.clone(),
                ];
                let [url, input, init] = asked;
                [
                    resolve.clone().into(),
                    reject.clone().into(),
                    url,
                    input,
                    init,
                ]
            };
            let read = READ.with(|step| interface::bound(step, state()));
            let unread = UNREAD.with(|step| interface::bound(step, state()));
            interface::then_or_reject(text, &read, &unread, &reject);
        })
    }
}
thread_local! {
    static READ: Function = interface::step(|state, text| finish(&state, &read_body(&text)));
    static UNREAD: Function = interface::step(|state, _error| finish(&state, &Ok(Body::Unsupported)));
}
fn finish(state: &JsValue, body: &Output<Body>) -> Output {
    let [resolve, reject, url, input, init] = interface::state(state);
    let url = url.unchecked_into();
    let facts = body
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|body| Asked { url, input, init }.facts(true, body)?.object());
    interface::settle(&resolve, &reject, facts.map(Into::into))
}
