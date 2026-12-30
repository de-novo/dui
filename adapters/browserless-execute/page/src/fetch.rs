//! `fetch` of the page. The page can see the order of promises, so each step takes as many turns as an
//! `async` function does. A step that may never come keeps its values on the page's own heap.
mod response;

use crate::{
    Output, field, fixed, get, host,
    interface::{self, type_error},
    network::{
        absolute_url,
        declared::{Declared, kind_of, resources},
        facts::{Asked, Body, Facts, Graphql, Read, graphql, option},
        record::{self, record},
        rules::{Entry, Inline, Known},
        stored::{self, Stored},
    },
    object,
    text::text,
};
use js_sys::{Function, JsString, Object, Promise, Reflect};
pub use response::{of_file, of_written};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "data-urls")]
extern "C" {
    /// Null when the address is not valid.
    #[wasm_bindgen(js_name = default, catch)]
    fn parse_data_url(url: &JsString) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/replay-requests.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = observingReplay)]
    static OBSERVING: JsValue;
}
#[wasm_bindgen(raw_module = "../network/scheduled-connections.mts")]
extern "C" {
    #[wasm_bindgen(js_name = scheduledAnswer, catch)]
    fn scheduled(url: &JsString, signal: &JsValue, answer: &JsValue) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/update-requests.mts")]
extern "C" {
    /// Null when the request does not follow from a message of the server.
    #[wasm_bindgen(js_name = updateAnswer, catch)]
    fn update(
        url: &JsString,
        facts: &Object,
        headers: &JsValue,
        redirects: u32,
    ) -> Result<Option<Promise>, JsValue>;
}

thread_local! {
    static INLINE: RefCell<Inline> = RefCell::default();
    static KNOWN: Function = interface::step(|state, facts| {
        let [resolve, reject, url, input, init, signal] = interface::state(&state);
        let asked = Asked { url: url.unchecked_into(), input, init };
        let run = || Facts::from_object(&facts);
        match run() {
            Ok(facts) => Call { resolve, reject, asked, signal }.answer(&facts),
            Err(error) => interface::settle(&resolve, &reject, Err(error)),
        }
    });
    static ANSWERED: Function = interface::step(|state, response| {
        let [resolve, reject, signal] = interface::state(&state);
        interface::settle(&resolve, &reject, refuse_aborted(&signal).map(|()| response))
    });
    static REDIRECTED: Function = interface::step(|state, response| {
        let [resolve, reject] = interface::state(&state);
        let done = interface::define(&response, &fixed("redirected"), &true.into(), &[]);
        interface::settle(&resolve, &reject, done.map(|()| response))
    });
}

pub fn install() -> Output<()> {
    host::define("fetch", &interface::step(fetch))
}
/// Whether a replay watches the requests, and so wants the status of each answer.
pub fn observing() -> bool {
    OBSERVING.with(JsValue::is_truthy)
}
fn kind() -> JsValue {
    fixed("fetch")
}
/// A page may show the message of a network error. This is the text of the reference browser; the
/// reason is in the record.
fn network_error() -> JsValue {
    type_error("Failed to fetch")
}
fn refuse_aborted(signal: &JsValue) -> Output<()> {
    if !signal.is_undefined() && get(signal, "aborted")?.is_truthy() {
        return Err(get(signal, "reason")?);
    }
    Ok(())
}
/// The signal of the options replaces the one of the `Request`, also when it is null.
fn signal_of(input: &JsValue, init: &JsValue) -> Output {
    let own = field(init, "signal")?;
    let signal = if own.is_undefined() {
        field(input, "signal")?
    } else {
        own
    };
    Ok(if signal.is_null() {
        JsValue::UNDEFINED
    } else {
        signal
    })
}

fn fetch(input: JsValue, init: JsValue) -> Output {
    let promise = Promise::new(&mut |resolve, reject| {
        if let Err(error) = begin(&input, &init, resolve.into(), reject.clone().into()) {
            // Only a used up stack makes this fail, and then the page gets no answer at all.
            let _ = reject.call1(&JsValue::UNDEFINED, &error);
        }
    });
    Ok(promise.into())
}
fn begin(input: &JsValue, init: &JsValue, resolve: JsValue, reject: JsValue) -> Output<()> {
    let written = match input.dyn_ref::<JsString>() {
        Some(text) => text.clone(),
        None => {
            let url = field(input, "url")?;
            text(if url.is_null_or_undefined() {
                input
            } else {
                &url
            })?
        }
    };
    let refused = |reason: &'static str| {
        type_error(fixed(reason).unchecked_ref::<JsString>().concat(&written))
    };
    let url = absolute_url(&written)?;
    if url.is_falsy() {
        return Err(refused("Failed to parse URL from "));
    }
    if record::has_credentials(&kind(), &url)? {
        return Err(refused(
            "Request cannot be constructed from a URL that includes credentials: ",
        ));
    }
    let signal = signal_of(input, init)?;
    refuse_aborted(&signal)?;
    let asked = Asked {
        url,
        input: input.clone(),
        init: init.clone(),
    };
    match asked.read()? {
        Read::Known(facts) => {
            let call = Call {
                resolve,
                reject,
                asked,
                signal,
            };
            interface::microtask(move || call.answer(&facts).map(drop));
        }
        Read::Reading(text) => {
            let facts = asked.after(&text);
            let Asked { url, input, init } = asked;
            let state = [resolve, reject.clone(), url.into(), input, init, signal];
            let known = KNOWN.with(|step| interface::bound(step, state));
            interface::then(&facts, &known, &reject)?;
        }
    }
    Ok(())
}

/// A call whose facts are known.
struct Call {
    resolve: JsValue,
    reject: JsValue,
    asked: Asked,
    signal: JsValue,
}
impl Call {
    fn answer(self, facts: &Facts) -> Output {
        let Self {
            resolve,
            reject,
            asked,
            signal,
        } = self;
        let request = Request {
            url: asked.url.clone(),
            asked,
            signal: signal.clone(),
            redirects: 0,
        };
        match refuse_aborted(&signal).and_then(|()| request.answer(facts)) {
            Ok(response) => {
                // One turn, also for a response that is there already.
                let response = Promise::resolve(&response);
                let state = [resolve, reject.clone(), signal];
                let answered = ANSWERED.with(|step| interface::bound(step, state));
                interface::then(&response, &answered, &reject)?;
                // The engine would chain onto a promise that this step returns.
                Ok(JsValue::UNDEFINED)
            }
            Err(error) => interface::settle(&resolve, &reject, Err(error)),
        }
    }
}

struct Request {
    url: JsString,
    asked: Asked,
    signal: JsValue,
    redirects: u32,
}
impl Request {
    /// The response, or the promise of one.
    fn answer(self, facts: &Facts) -> Output {
        let url = &self.url;
        // Only the binding of the File API can read a blob. It answers before this.
        if url.starts_with("blob:", 0) {
            let fields = [
                ("source", fixed("blob")),
                ("reason", fixed("blob URL unavailable")),
            ];
            record::failed(&record(&kind(), &fixed("blob:"), &fields)?)?;
            return Err(network_error());
        }
        if url.starts_with("data:", 0) {
            return self.inline(facts);
        }
        let declared = Declared::find(url, Some(facts))?;
        match declared.known {
            Known::Written => return self.written(facts, &declared),
            Known::Failed(source) => {
                let failure = record(&kind(), url, &[("source", fixed(source))])?;
                record::failed(&failure)?;
                return Err(network_error());
            }
            Known::Held => {
                let reason = fixed("the state holds the written answer back");
                let entry = record::waits(&kind(), url, facts, &reason)?;
                return self.waits(&entry);
            }
            Known::Missing => {
                let asked = object(&[
                    ("method", facts.method.clone().into()),
                    ("hasBody", facts.body.into()),
                ])?;
                let headers = option(&self.asked.input, &self.asked.init, "headers")?;
                if let Some(answer) = update(url, &asked, &headers, self.redirects)? {
                    let facts = facts.clone();
                    let follow = interface::once(move |answer| {
                        // The page would see a direct error one turn too early.
                        let next = self.updated(facts, &answer);
                        Ok(next.unwrap_or_else(|error| Promise::reject(&error)).into())
                    });
                    return interface::then(&answer, &follow, &JsValue::UNDEFINED);
                }
            }
            Known::Unknown => {}
        }
        match stored::find(&kind(), url, facts)? {
            Stored::File(content) => of_file(&content),
            Stored::Recording(content) => response::of_recording(&content, url),
            Stored::Opaque => response::opaque(),
            Stored::NetworkError => Err(network_error()),
            Stored::Waiting(entry) => self.waits(&entry),
        }
    }
    fn waits(&self, entry: &JsValue) -> Output {
        record::until_answer(entry, &self.signal).map(Into::into)
    }

    fn written(&self, facts: &Facts, declared: &Declared) -> Output {
        let head = crate::network::facts::is(&facts.method, "HEAD");
        let response = of_written(&declared.entry, &self.url, Some(&facts.mode), head)?;
        let mut fields = vec![
            ("source", fixed("declared")),
            ("provenance", declared.provenance()?),
        ];
        if observing() {
            fields.push(("status", get(&response, "status")?));
        }
        let note = record(&kind(), &self.url, &fields)?;
        let answer = interface::once(move |_| {
            record::answered(&note)?;
            Ok(response)
        });
        scheduled(&self.url, &self.signal, &answer)
    }

    /// A server that announced a change has answered.
    fn updated(self, mut facts: Facts, answer: &JsValue) -> Output<Promise> {
        let fields = [
            ("source", fixed("local-server")),
            ("status", get(answer, "status")?),
        ];
        record::answered(&record(&kind(), &self.url, &fields)?)?;
        let next = get(answer, "location")?;
        let Some(next) = next.dyn_ref::<JsString>() else {
            let url = get(answer, "url")?;
            return response::with_url(answer.clone(), &url, &fixed("basic"))
                .map(|response| Promise::resolve(&response));
        };
        // The request is still the same GET without a body. Only the address can change its query.
        facts.graphql = graphql(facts.is_get(), next, &Body::Absent).unwrap_or(Graphql::Absent);
        let input = object(&[
            ("headers", get(answer, "headers")?),
            ("signal", self.signal.clone()),
        ])?;
        let followed = Self {
            url: next.clone(),
            asked: Asked {
                url: next.clone(),
                input: input.into(),
                init: JsValue::UNDEFINED,
            },
            signal: self.signal,
            redirects: self.redirects + 1,
        };
        let response = Promise::resolve(&followed.answer(&facts)?);
        Ok(Promise::new(&mut |resolve, reject| {
            let state = [resolve.into(), reject.clone().into()];
            let redirected = REDIRECTED.with(|step| interface::bound(step, state));
            interface::then_or_reject(&response, &redirected, &reject, &reject);
        }))
    }

    /// The bytes travel in the address itself. The record never gets them, and nobody else either.
    fn inline(&self, facts: &Facts) -> Output {
        let noted = |fields: &[(&'static str, JsValue)]| {
            let mut all = vec![("source", fixed("inline"))];
            all.extend_from_slice(fields);
            record(&kind(), &fixed("data:"), &all)
        };
        let fails = |reason: &'static str| {
            record::failed(&noted(&[("reason", fixed(reason))])?)?;
            Err(network_error())
        };
        let waits = |reason: &'static str| {
            let entry = noted(&[("reason", fixed(reason))])?;
            record::pending(&entry)?;
            self.waits(&entry)
        };
        let Asked { input, init, .. } = &self.asked;
        let plain = facts.is_get() && !facts.body && option(input, init, "integrity")?.is_falsy();
        // An address is ASCII, so its length is its number of bytes.
        let length = self.url.length();
        if let Some(reason) = INLINE.with_borrow_mut(|inline| inline.refusal(plain, length)) {
            return waits(reason);
        }
        let resources = resources()?;
        let exact = if Object::has_own(resources.unchecked_ref::<Object>(), &self.url) {
            Reflect::get(&resources, &self.url)?
        } else {
            JsValue::UNDEFINED
        };
        match kind_of(&exact) {
            Entry::Written => {
                let response = of_written(&exact, &self.url, None, false)?;
                let fields = [
                    ("url", fixed("data:")),
                    ("type", kind()),
                    ("source", fixed("declared")),
                    ("provenance", fixed("mock")),
                ];
                record::answered(&object(&fields)?)?;
                return Ok(response);
            }
            Entry::Failed => return fails("declared inline resource failure"),
            Entry::Unknown => return waits("declared inline resource unknown"),
            Entry::Missing | Entry::Other => {}
        }
        let data = parse_data_url(&self.url)?;
        if data.is_falsy() {
            return fails("invalid data URL");
        }
        let (body, content_type) = (get(&data, "body")?, text(&get(&data, "mimeType")?)?);
        let response = response::of_inline(&body, content_type.into(), &self.url)?;
        record::answered(&noted(&[("bytes", get(&body, "byteLength")?)])?)?;
        Ok(response)
    }
}
