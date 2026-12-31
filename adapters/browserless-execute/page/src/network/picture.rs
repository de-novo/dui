//! What a picture of the page gets: an `img`, or an `image` or `use` of an SVG. All of them share this
//! order of answers and one record.
use super::{
    declared::Declared,
    facts::{Facts, Graphql, is},
    missing,
    record::{self, record},
    rules::{Known, element_request},
    served::{self, Server},
    stored::{content_type, parse_data_url, read_artifact},
};
use crate::{Output, call, fixed, get, object, text::text};
use js_sys::{Array, JsString, Object, RegExp, Uint8Array, WeakMap};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "../remote-rules.mjs")]
extern "C" {
    #[wasm_bindgen(js_name = imageResponseDecision, catch)]
    fn decide(remote: &JsValue, url: &JsString, asked: &Object) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = Buffer, js_name = from)]
    fn from_base64(digits: &JsString, encoding: &str) -> Uint8Array;
}

thread_local! {
    /// What the record has already. A page can show one picture a thousand times.
    static NOTED: RefCell<BTreeSet<String>> = RefCell::default();
    /// The requests that wait, each with the number of elements that wait for it.
    static WAITING: RefCell<BTreeMap<String, (Object, usize)>> = RefCell::default();
    static OWNERS: WeakMap = WeakMap::new();
}

type Fields = [(&'static str, JsValue)];
fn key(parts: &[&JsValue]) -> String {
    let texts = parts
        .iter()
        .map(|part| part.as_string().unwrap_or_default());
    texts.collect::<Vec<_>>().join("\0")
}

/// The element asks for something else now, or for nothing. A request that nobody waits for leaves
/// the record.
pub fn release(element: &Object) {
    let owned = OWNERS.with(|owners| {
        let owned = owners.get(element);
        owners.delete(element);
        owned
    });
    let Some(key) = owned.as_string() else {
        return;
    };
    let gone = WAITING.with_borrow_mut(|waiting| {
        let (_, owners) = waiting.get_mut(&key)?;
        *owners -= 1;
        (*owners == 0).then(|| waiting.remove(&key)).flatten()
    });
    if let Some((entry, _)) = gone {
        record::forget(&entry);
    }
}

/// The facts of a request that an element makes.
fn facts_of(element: &JsValue) -> Output<Facts> {
    let attribute = call(element, "getAttribute", &[fixed("crossorigin")])?.as_string();
    let (mode, credentials, explicit) = element_request(attribute.as_deref());
    Ok(Facts {
        method: fixed("GET").unchecked_into(),
        mode: fixed(mode).unchecked_into(),
        credentials: fixed(credentials).unchecked_into(),
        author_headers: false,
        body: false,
        explicit,
        graphql: Graphql::Absent,
    })
}
fn fields_of(kind: &JsValue, facts: &Facts) -> Vec<(&'static str, JsValue)> {
    vec![
        ("initiator", kind.clone()),
        ("method", facts.method.clone().into()),
        ("mode", facts.mode.clone().into()),
        ("credentials", facts.credentials.clone().into()),
        ("headers", Array::new().into()),
        ("hasBody", facts.body.into()),
        ("explicitCredentials", facts.explicit.into()),
    ]
}

struct Picture<'a> {
    element: &'a Object,
    kind: &'a JsValue,
}
impl Picture<'_> {
    fn note(&self, failed: bool, url: &JsValue, source: &'static str, more: &Fields) -> Output<()> {
        let key = key(&[&failed.to_string().into(), url, self.kind, &fixed(source)]);
        if !NOTED.with_borrow_mut(|noted| noted.insert(key)) {
            return Ok(());
        }
        let mut fields = vec![("source", fixed(source))];
        fields.extend_from_slice(more);
        let entry = record(self.kind, url, &fields)?;
        if failed {
            record::failed(&entry)
        } else {
            record::answered(&entry)
        }
    }
    fn fails(
        &self,
        url: &JsValue,
        source: &'static str,
        reason: JsValue,
        more: &Fields,
    ) -> Output<Object> {
        let mut fields = more.to_vec();
        fields.push(("reason", reason.clone()));
        self.note(true, url, source, &fields)?;
        object(&[("failed", true.into()), ("reason", reason)])
    }
    /// Elements that wait for the same answer share one entry.
    fn waits(
        &self,
        url: &JsValue,
        source: &'static str,
        reason: JsValue,
        more: &Fields,
    ) -> Output<Object> {
        let modes = more
            .iter()
            .filter(|(name, _)| matches!(*name, "mode" | "credentials"));
        let mut parts = vec![url, self.kind, &reason];
        parts.extend(modes.map(|(_, value)| value));
        let key = [source, &key(&parts)].join("\0");
        let known = WAITING.with_borrow_mut(|waiting| {
            let known = waiting.get_mut(&key);
            known.map(|(_, owners)| *owners += 1).is_some()
        });
        if !known {
            let mut fields = vec![("source", fixed(source))];
            fields.extend_from_slice(more);
            fields.push(("reason", reason.clone()));
            let entry = record(self.kind, url, &fields)?;
            record::pending(&entry)?;
            WAITING.with_borrow_mut(|waiting| waiting.insert(key.clone(), (entry, 1)));
        }
        OWNERS.with(|owners| owners.set(self.element, &key.into()));
        object(&[("waits", true.into()), ("reason", reason)])
    }
}

/// The size of a picture whose bytes nobody has stays unknown.
fn unseen() -> Output<Object> {
    object(&[("loaded", true.into()), ("dimensions", JsValue::NULL)])
}
fn read(bytes: Uint8Array, content_type: JsValue) -> Output<Object> {
    object(&[("bytes", bytes.into()), ("contentType", content_type)])
}

/// The bytes that a `data:` address holds and their type. The host decodes base64, because the
/// general reader copies an address of megabytes several times.
fn written_bytes(url: &JsString) -> Output<Option<(Uint8Array, JsString)>> {
    let general = |url: &JsString| {
        let data = parse_data_url(url)?;
        if data.is_falsy() {
            return Ok::<_, JsValue>(None);
        }
        let content_type = text(&get(&data, "mimeType")?)?;
        Ok(Some((get(&data, "body")?.unchecked_into(), content_type)))
    };
    let Ok(comma) = u32::try_from(url.index_of(",", 0)) else {
        return Ok(None);
    };
    let head = url.slice(0, comma + 1);
    let end = u32::try_from(url.index_of("#", 0)).unwrap_or(url.length());
    let body = url.slice(comma + 1, end);
    let is_base64 = String::from(&head)
        .trim_end_matches([',', ' '])
        .to_ascii_lowercase()
        .ends_with("base64");
    if !is_base64 || body.includes("%", 0) {
        return general(url);
    }
    let Some((_, content_type)) = general(&head)? else {
        return Ok(None);
    };
    let body = body.replace_by_pattern(&RegExp::new("[\\t\\n\\f\\r ]+", "g"), "");
    let digits = body.replace_by_pattern(&RegExp::new("={1,2}$", ""), "");
    let padded = digits.length() == body.length() || body.length() % 4 == 0;
    let valid =
        padded && digits.length() % 4 != 1 && digits.search(&RegExp::new("[^A-Za-z0-9+/]", "")) < 0;
    Ok(valid.then(|| (from_base64(&digits, "base64"), content_type)))
}

/// Finds what stands at `url` and records it: `bytes` with their `contentType`, `loaded` without
/// bytes, `failed`, or `waits`.
pub fn find(element: &Object, kind: &JsValue, url: &JsString) -> Output<Object> {
    release(element);
    let url = &url.trim();
    let picture = Picture { element, kind };
    let scheme = String::from(url.slice(0, 5)).to_ascii_lowercase();
    if scheme == "blob:" {
        let reason = fixed("blob URL unavailable for images");
        return picture.waits(url, "unavailable", reason, &[]);
    }
    let declared = Declared::find(url, None)?;
    match declared.known {
        Known::Failed(source) => {
            return picture.fails(url, source, fixed("declared-failure"), &[]);
        }
        Known::Written => {
            let provenance = ("provenance", declared.provenance()?);
            picture.note(false, url, "declared", &[provenance])?;
            return unseen();
        }
        Known::Missing | Known::Held | Known::Unknown => {}
    }
    if scheme == "data:" {
        // The record gets the start of the address, never the picture itself.
        let start = url.slice(0, 128).into();
        let Some((bytes, content_type)) = written_bytes(url)? else {
            return picture.fails(&start, "data-url", fixed("invalid data URL"), &[]);
        };
        picture.note(false, &start, "data-url", &[])?;
        return read(bytes, content_type.into());
    }
    let file = served::file(url, false, &fixed("image"), Server::Known)?;
    if file.is_truthy() {
        let named = ("file", file.clone());
        let Ok(bytes) = read_artifact(&file) else {
            let reason = fixed("local-file-unreadable");
            return picture.fails(url, "local-file", reason, &[named]);
        };
        picture.note(false, url, "local-file", &[named])?;
        return object(&[
            ("bytes", bytes.into()),
            ("contentType", content_type(&file)?),
            ("file", file),
        ]);
    }
    if is(&declared.entry, "loaded") {
        picture.note(false, url, "declared", &[])?;
        return unseen();
    }
    picture.elsewhere(url, declared.known == Known::Unknown)
}

impl Picture<'_> {
    /// Neither the state nor a file answers.
    fn elsewhere(&self, url: &JsString, unknown: bool) -> Output<Object> {
        let facts = facts_of(self.element)?;
        let fields = fields_of(self.kind, &facts);
        let source = if unknown {
            "declared-unknown"
        } else {
            "unavailable"
        };
        let absolute = served::absolute_url(url)?;
        if absolute.is_null() {
            return self.waits(url, source, fixed("the request URL is invalid"), &fields);
        }
        let refusal = facts.refusal_at(&absolute)?;
        if refusal.is_none() {
            let remote = served::recorded(&absolute)?;
            if remote.is_truthy() {
                return self.recorded(&absolute, &remote, &facts, &fields);
            }
        }
        if !unknown {
            match missing::file(url, &absolute)? {
                Some((true, why)) => return self.fails(&absolute, source, fixed(why), &fields),
                Some((false, why)) => return self.waits(&absolute, source, fixed(why), &fields),
                None => {}
            }
        }
        let reason = refusal.unwrap_or(if unknown {
            "declared resource availability is unknown"
        } else {
            "no recorded remote response"
        });
        self.waits(&absolute, source, fixed(reason), &fields)
    }

    fn recorded(
        &self,
        url: &JsString,
        remote: &JsValue,
        facts: &Facts,
        fields: &Fields,
    ) -> Output<Object> {
        let asked = object(&[
            ("initiator", self.kind.clone()),
            ("mode", facts.mode.clone().into()),
            ("credentialsMode", facts.credentials.clone().into()),
            ("origin", served::executed_origin()),
        ])?;
        let decision = decide(remote, url, &asked)?;
        let (outcome, reason) = (get(&decision, "outcome")?, get(&decision, "reason")?);
        let copy = [
            ("sha256", get(remote, "sha256")?),
            ("finalUrl", get(remote, "finalUrl")?),
        ];
        let source = "remote-resource";
        if is(&outcome, "accepted") {
            self.note(false, url, source, &copy)?;
            let bytes = get(&decision, "bytes")?.unchecked_into();
            read(bytes, get(&decision, "contentType")?)
        } else if is(&outcome, "refused") {
            self.fails(url, source, reason, &copy)
        } else {
            self.waits(url, source, reason, fields)
        }
    }
}
