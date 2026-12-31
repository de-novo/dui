//! What the selected state writes down for an address: an answer with its body, status and headers as
//! a server would send them, or that the request fails or is not known.
use super::{
    facts::{Facts, is},
    record,
    rules::{Entity, Entry, Known, Mode, default_content_type, entity, known},
    served,
};
use crate::{Output, field, fixed, get, text::text};
use js_sys::{Array, JsString, Object, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "../host/artifacts.mjs")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = state)]
    static STATE: JsValue;
}
#[wasm_bindgen]
extern "C" {
    type Headers;
    #[wasm_bindgen(constructor)]
    fn new() -> Headers;
    #[wasm_bindgen(method, catch)]
    fn append(this: &Headers, name: &JsValue, value: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method)]
    fn has(this: &Headers, name: &str) -> bool;
    #[wasm_bindgen(method, catch)]
    fn set(this: &Headers, name: &JsValue, value: &JsValue) -> Result<(), JsValue>;

    type TextEncoder;
    #[wasm_bindgen(constructor)]
    fn new() -> TextEncoder;
    #[wasm_bindgen(method)]
    fn encode(this: &TextEncoder, text: &JsString) -> Uint8Array;

    /// Undefined for a value that JSON has no text for.
    #[wasm_bindgen(js_namespace = JSON, catch)]
    fn stringify(value: &JsValue) -> Result<JsValue, JsValue>;
}

thread_local!(static MODE: Mode = read_mode().unwrap_or(Mode::Answered));
fn read_mode() -> Output<Mode> {
    let environment = STATE.with(|state| field(state, "environment"))?;
    let mode = field(&environment, "requests")?;
    Ok(if is(&mode, "waiting") {
        Mode::Waiting
    } else if is(&mode, "failed") {
        Mode::Failed
    } else {
        Mode::Answered
    })
}
pub fn prepare() {
    STATE.with(|_| ());
}
/// The state lets every request fail that only a backend can answer.
pub fn requests_fail() -> bool {
    MODE.with(|mode| *mode == Mode::Failed)
}

/// Whether the host has proven that the build needs no server of its own.
pub fn is_static_build() -> Output<bool> {
    Ok(STATE.with(|state| get(state, "_duiStaticFiles"))? == true)
}

/// The answers of the state, by address.
pub fn resources() -> Output {
    STATE.with(|state| {
        let own = field(&field(state, "environment")?, "resources")?;
        let all = if own.is_null_or_undefined() {
            field(state, "resources")?
        } else {
            own
        };
        Ok(if all.is_null_or_undefined() {
            Object::new().into()
        } else {
            all
        })
    })
}

pub fn is_written(entry: &JsValue) -> bool {
    let has = |key| Reflect::has(entry, &fixed(key)).unwrap_or(false);
    entry.is_object() && (has("body") || has("status"))
}
pub fn kind_of(entry: &JsValue) -> Entry {
    if entry.is_undefined() {
        Entry::Missing
    } else if is(entry, "failed") {
        Entry::Failed
    } else if is(entry, "unknown") {
        Entry::Unknown
    } else if is_written(entry) {
        Entry::Written
    } else {
        Entry::Other
    }
}

pub struct Declared {
    pub known: Known,
    /// The written answer.
    pub entry: JsValue,
}
impl Declared {
    /// A request of a script comes with its facts.
    pub fn find(url: &JsString, facts: Option<&Facts>) -> Output<Self> {
        let entry = served::answer(url, facts)?;
        let known = known(facts.is_some(), MODE.with(|mode| *mode), kind_of(&entry));
        Ok(Self { known, entry })
    }
    /// Whether the state lets the request of an element, a font or a module fail. It is recorded then.
    pub fn fails(kind: &JsValue, url: &JsString) -> Output<bool> {
        let Known::Failed(source) = Self::find(url, None)?.known else {
            return Ok(false);
        };
        let fields = [
            ("source", fixed(source)),
            ("reason", fixed("declared-failure")),
        ];
        record::failed(&record::record(kind, url, &fields)?)?;
        Ok(true)
    }
    pub fn provenance(&self) -> Output {
        let named = get(&self.entry, "provenance")?;
        Ok(if named.is_string() {
            named
        } else {
            fixed("mock")
        })
    }
}

/// What the page receives. An answer without a body differs from one with an empty body.
pub struct Parts {
    pub status: JsValue,
    pub status_text: JsValue,
    pub headers: JsValue,
    pub body: Option<Uint8Array>,
}
impl Parts {
    pub fn length(&self) -> f64 {
        self.body.as_ref().map_or(0.0, |body| body.length().into())
    }
}
/// The parts of a written answer. A HEAD request gets its headers alone.
pub fn parts(written: &JsValue, head: bool) -> Output<Parts> {
    let or = |name, other: JsValue| {
        let value = get(written, name)?;
        Ok::<_, JsValue>(if value.is_null_or_undefined() {
            other
        } else {
            value
        })
    };
    let status = or("status", 200.into())?;
    let body = get(written, "body")?;
    let source = if body.is_string() {
        body
    } else {
        stringify(&body)?
    };
    let source = source.dyn_ref::<JsString>();
    let entity = entity(status.as_f64(), source.is_some(), head);
    Ok(Parts {
        headers: headers(written, entity)?.into(),
        body: source
            .filter(|_| entity == Entity::Sent)
            .map(|source| TextEncoder::new().encode(source)),
        status_text: or("statusText", fixed(""))?,
        status,
    })
}
fn headers(written: &JsValue, entity: Entity) -> Output<Headers> {
    let headers = Headers::new();
    let listed = get(written, "headers")?;
    if !listed.is_null_or_undefined() {
        for entry in Object::entries(listed.unchecked_ref()) {
            let entry: Array = entry.unchecked_into();
            let (name, value) = (entry.get(0), entry.get(1));
            if Array::is_array(&value) {
                for one in value.unchecked_into::<Array>() {
                    headers.append(&name, &one)?;
                }
            } else {
                headers.append(&name, &value)?;
            }
        }
    }
    if !headers.has("content-type") {
        let named = get(written, "contentType")?;
        let named = if named.is_null_or_undefined() {
            None
        } else {
            text(&named)?.as_string()
        };
        if let Some(value) = default_content_type(entity, named.as_deref()) {
            headers.set(&fixed("content-type"), &value.into())?;
        }
    }
    Ok(headers)
}
