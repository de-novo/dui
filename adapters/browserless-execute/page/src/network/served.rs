//! What stands at an address: a file of the build, an answer of the state, or a recorded copy. The
//! document asks while it is still being made, before it has a window.
use super::{
    declared::resources,
    facts::{Facts, Graphql},
    is_same,
    keys::{Parsed, select},
    path::relative_path,
};
use crate::{Output, field, get, text::text};
use js_sys::{Array, Function, JsString, Object, Reflect};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = URL)]
    pub type Address;
    #[wasm_bindgen(constructor, js_class = "URL", catch)]
    pub fn resolve(text: &JsValue, base: &JsValue) -> Result<Address, JsValue>;
    #[wasm_bindgen(method, getter)]
    fn protocol(this: &Address) -> String;
    #[wasm_bindgen(method, getter)]
    pub fn origin(this: &Address) -> JsString;
    #[wasm_bindgen(method, getter)]
    pub fn href(this: &Address) -> JsString;
    #[wasm_bindgen(method, getter)]
    fn pathname(this: &Address) -> JsString;
    #[wasm_bindgen(method, getter)]
    fn search(this: &Address) -> JsString;
    #[wasm_bindgen(method, setter)]
    fn set_hash(this: &Address, hash: &str);
}
#[wasm_bindgen(raw_module = "../host/options.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = baseUrl)]
    static BASE: JsValue;
    #[wasm_bindgen(thread_local_v2, js_name = root)]
    static ROOT: JsString;
}
#[wasm_bindgen(raw_module = "../host/artifacts.mjs")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = assetPrefix)]
    static MOUNT: JsValue;
    #[wasm_bindgen(thread_local_v2, js_name = remoteResources)]
    static RECORDED: Object;
    #[wasm_bindgen(js_name = mountedAsset, catch)]
    fn mounted_asset(url: &Address) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = insideRoot, catch)]
    fn inside_root(file: &JsString) -> Result<bool, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/served-origin.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = servedOrigin)]
    static SERVER: JsValue;
    #[wasm_bindgen(js_name = servedFile, catch)]
    fn served_file(url: &JsValue, destination: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = fetchServed, catch)]
    fn fetch_served(url: &JsValue, destination: &JsValue) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "node:fs")]
extern "C" {
    // Without `catch` the module would import it from Node itself, and `adapters/rust-dom` would have
    // to know that.
    #[wasm_bindgen(js_name = existsSync, catch)]
    fn exists(file: &JsString) -> Result<bool, JsValue>;
    #[wasm_bindgen(js_name = realpathSync, catch)]
    fn real_path(file: &JsString) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "node:path")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = sep)]
    static SEPARATOR: String;
    fn join(root: &JsString, folder: &str, file: &str) -> JsString;
}

thread_local! {
    static WINDOW: RefCell<JsValue> = const { RefCell::new(JsValue::UNDEFINED) };
    static ORIGIN: Option<JsString> = BASE
        .with(|base| Address::resolve(base, &JsValue::UNDEFINED))
        .ok()
        .map(|base| base.origin());
}
pub fn bind_window(window: JsValue) {
    WINDOW.set(window);
}
pub fn base_origin() -> JsValue {
    ORIGIN.with(|origin| origin.clone().map_or(JsValue::UNDEFINED, Into::into))
}
impl Address {
    pub fn is_http(&self) -> bool {
        matches!(self.protocol().as_str(), "http:" | "https:")
    }
}
/// Against the address of the document, whatever its base element says.
pub fn against_input(url: &JsValue) -> Output<Address> {
    BASE.with(|base| Address::resolve(url, base))
}

#[wasm_bindgen(raw_module = "../host/node-type.mts")]
extern "C" {
    #[wasm_bindgen(js_name = observedBase, catch)]
    fn base_uri(document: &JsValue) -> Result<JsValue, JsValue>;
}

pub fn document_base() -> Output {
    let document = WINDOW.with_borrow(|window| field(window, "document"))?;
    let base = base_uri(&document)?;
    Ok(if base.is_truthy() {
        base
    } else {
        BASE.with(JsValue::clone)
    })
}
/// Null when the text is no address.
pub fn absolute_url(url: &JsValue) -> Output<JsString> {
    let Ok(url) = text(url).and_then(|url| Address::resolve(&url, &document_base()?)) else {
        return Ok(JsValue::NULL.unchecked_into());
    };
    url.set_hash("");
    Ok(url.href())
}
pub fn executed_origin() -> JsValue {
    let own = || {
        let location = WINDOW.with_borrow(|window| get(window, "location"))?;
        let href = field(&location, "href")?;
        let base = BASE.with(JsValue::clone);
        let href = if href.is_null_or_undefined() {
            base
        } else {
            href
        };
        Address::resolve(&href, &JsValue::UNDEFINED).map(|url| url.origin().into())
    };
    own().unwrap_or_else(|_: JsValue| base_origin())
}
pub fn is_cross_origin(url: &JsValue) -> bool {
    Address::resolve(url, &JsValue::UNDEFINED)
        .is_ok_and(|url| !is_same(&url.origin(), &executed_origin()))
}

fn own(object: &Object, key: &JsValue) -> Output<Option<JsValue>> {
    Ok(if Object::has_own(object, key) {
        Some(Reflect::get(object, key)?)
    } else {
        None
    })
}
/// The recorded copy of a remote address. It has one key, without the fragment.
pub fn recorded(url: &JsValue) -> Output {
    let Ok(url) = against_input(url) else {
        return Ok(JsValue::UNDEFINED);
    };
    if url.protocol() == "blob:" {
        return Ok(JsValue::UNDEFINED);
    }
    url.set_hash("");
    let entry = RECORDED.with(|all| own(all, &url.href()))?;
    Ok(entry.unwrap_or(JsValue::UNDEFINED))
}

/// An answer that names a request belongs to requests with that method and that GraphQL document only.
fn belongs(entry: &JsValue, facts: Option<&Facts>) -> Output<bool> {
    if !entry.is_object() || Array::is_array(entry) {
        return Ok(true);
    }
    let request = get(entry, "request")?;
    if request.is_null_or_undefined() {
        return Ok(true);
    }
    let Some(facts) = facts.filter(|_| request.is_object()) else {
        return Ok(false);
    };
    if let Ok(method) = get(&request, "method")?.dyn_into::<JsString>()
        && method.to_upper_case() != facts.method.to_upper_case()
    {
        return Ok(false);
    }
    if !Object::has_own(request.unchecked_ref::<Object>(), &"graphql".into()) {
        return Ok(true);
    }
    let Graphql::Query(asked) = &facts.graphql else {
        return Ok(false);
    };
    let expected = get(&request, "graphql")?;
    let query = field(&expected, "query")?;
    let operation = |of: &JsValue| {
        let name = field(of, "operationName")?;
        Ok::<_, JsValue>(if name.is_undefined() {
            JsValue::NULL
        } else {
            name
        })
    };
    Ok(query.is_string()
        && query == field(asked, "query")?
        && operation(&expected)? == operation(asked)?)
}
/// The answer that the state has for an address. Undefined when it has none, or more than one.
pub fn answer(url: &JsValue, facts: Option<&Facts>) -> Output {
    let all: Object = resources()?.unchecked_into();
    let parsed = against_input(url).ok();
    let part = |read: fn(&Address) -> JsString| parsed.as_ref().map(read);
    // Only the names of the keys go through the rule: an inline picture has megabytes of address.
    let protocol = parsed.as_ref().map(Address::protocol).unwrap_or_default();
    let names = parsed.as_ref().map(|url| Parsed {
        protocol: &protocol,
        href: "address",
        pathname: "path",
        search: if url.search().length() == 0 { "" } else { "?" },
        same_origin: is_same(&url.origin(), &executed_origin()),
    });
    let mut failed = None;
    let picked = select("text", names, |name| {
        let key = match name {
            "address" => part(Address::href),
            "path" => part(Address::pathname),
            "path?" => part(|url| url.pathname().concat(&url.search())),
            _ => text(url).ok(),
        };
        let candidates = || {
            let Some(entry) = key
                .filter(|key| key.length() > 0)
                .map_or(Ok(None), |key| own(&all, &key))?
            else {
                return Ok(Vec::new());
            };
            let list = if Array::is_array(&entry) {
                entry.unchecked_into()
            } else {
                Array::of1(&entry)
            };
            let mut matching = Vec::new();
            for entry in list {
                if belongs(&entry, facts)? {
                    matching.push(entry);
                }
            }
            Ok(matching)
        };
        candidates().unwrap_or_else(|error: JsValue| {
            failed = Some(error);
            Vec::new()
        })
    });
    failed.map_or(Ok(picked.unwrap_or(JsValue::UNDEFINED)), Err)
}

#[derive(Debug, PartialEq, Eq)]
enum Place {
    Nowhere,
    Mounted,
    Server,
    /// Below the root alone, or also in its folder `dist`.
    Root {
        dist: bool,
    },
}
fn place(blob: bool, mounted: bool, same_origin: bool, server: bool, exact: bool) -> Place {
    if blob {
        Place::Nowhere
    } else if mounted {
        Place::Mounted
    } else if !same_origin {
        Place::Nowhere
    } else if server {
        Place::Server
    } else {
        Place::Root { dist: !exact }
    }
}
/// How a file of a running server is asked for.
pub enum Server<'a> {
    /// What it answered before is enough.
    Known,
    Again,
    By(&'a Function),
}
/// The file of the build at an address, or null.
pub fn file(url: &JsValue, exact: bool, destination: &JsValue, server: Server) -> Output {
    let Ok(url) = Address::resolve(url, &document_base()?) else {
        return Ok(JsValue::NULL);
    };
    let place = place(
        url.protocol() == "blob:",
        MOUNT.with(JsValue::is_truthy),
        is_same(&url.origin(), &base_origin()),
        SERVER.with(JsValue::is_truthy),
        exact,
    );
    let dist = match place {
        Place::Nowhere => return Ok(JsValue::NULL),
        Place::Mounted => return mounted_asset(&url),
        Place::Server => {
            url.set_hash("");
            let destination = if destination.is_null_or_undefined() {
                &"empty".into()
            } else {
                destination
            };
            let href = url.href().into();
            let served = match server {
                Server::Known => served_file(&href, destination),
                Server::Again => fetch_served(&href, destination),
                Server::By(ask) => ask.call2(&JsValue::UNDEFINED, &href, destination),
            }?;
            let file = field(&served, "file")?;
            return Ok(if file.is_undefined() {
                JsValue::NULL
            } else {
                file
            });
        }
        Place::Root { dist } => dist,
    };
    let pathname = String::from(url.pathname());
    let Some(relative) = relative_path(&pathname) else {
        return Ok(JsValue::NULL);
    };
    for folder in ["", "dist"].iter().take(if dist { 2 } else { 1 }) {
        let file = ROOT.with(|root| join(root, folder, &relative));
        let is_folder = SEPARATOR.with(|end| file.ends_with(end, file.length() as i32));
        if inside_root(&file)? && !is_folder && exists(&file)? {
            return real_path(&file);
        }
    }
    Ok(JsValue::NULL)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_blob_or_other_origin_never_reaches_the_server() {
        assert_eq!(place(true, true, true, true, false), Place::Nowhere);
        assert_eq!(place(false, false, false, true, false), Place::Nowhere);
        assert_eq!(place(false, false, true, true, false), Place::Server);
    }
    #[test]
    fn a_mounted_folder_has_no_second_place() {
        assert_eq!(place(false, true, false, true, false), Place::Mounted);
        assert_eq!(
            place(false, false, true, false, true),
            Place::Root { dist: false }
        );
        assert_eq!(
            place(false, false, true, false, false),
            Place::Root { dist: true }
        );
    }
}
