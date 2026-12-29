//! Browser-side observations, compiled once for the product and its reference.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod controls;
mod dom;
mod events;
mod resources;
mod values;

use js_sys::{Array, Function, Object, Reflect};
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::*;

fn get(target: &JsValue, key: &str) -> Result<JsValue, JsValue> {
    Reflect::get(target, &key.into())
}

fn set(target: &JsValue, key: &str, value: &JsValue) -> Result<(), JsValue> {
    if !Reflect::set(target, &key.into(), value)? {
        return Err(js_sys::TypeError::new("write rejected").into());
    }
    Ok(())
}

fn missing<T>(key: &str, value: &JsValue) -> Result<T, JsValue> {
    let missing = Object::new();
    set(&missing, "unavailable", &key.into())?;
    set(&missing, "value", value)?;
    Err(missing.into())
}

fn object(key: &str, value: JsValue) -> Result<JsValue, JsValue> {
    if !value.is_object() {
        return missing(key, &value);
    }
    Ok(value)
}

fn element(document: &JsValue, name: &str) -> Result<JsValue, JsValue> {
    object(
        "Document.createElement",
        call(document, "createElement", &[name.into()])?,
    )
}

fn binding(target: &JsValue, key: &str) -> Result<Function, JsValue> {
    let value = get(target, key)?;
    if !value.is_function() {
        return missing(key, &value);
    }
    Ok(value.unchecked_into())
}

fn call(target: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f = binding(target, method)?;
    Reflect::apply(&f, target, &args.iter().collect::<Array>())
}

fn construct(name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f = binding(&js_sys::global(), name)?;
    Reflect::construct(&f, &args.iter().collect::<Array>())
}

fn json_value(x: &JsValue) -> Result<Value, JsValue> {
    observed(x, 0)
}

// JSON.stringify erases undefined array entries, holes and nonfinite numbers.
// Read the actual JS primitive before any Web IDL conversion can coerce it.
fn observed(x: &JsValue, depth: u8) -> Result<Value, JsValue> {
    if x.is_undefined() {
        return Ok(json!({"jsType":"undefined"}));
    }
    if x.is_null() {
        return Ok(Value::Null);
    }
    if let Some(b) = x.as_bool() {
        return Ok(Value::Bool(b));
    }
    if let Some(s) = x.as_string() {
        return Ok(Value::String(s));
    }
    if let Some(n) = x.as_f64() {
        if !n.is_finite() || (n == 0.0 && n.is_sign_negative()) {
            return Ok(json!({"jsType":"number","value":n.to_string()}));
        }
        if n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0 {
            return Ok(json!(n as i64));
        }
        return Ok(json!(n));
    }
    // The fixture only returns bounded, shallow arrays. A cyclic value or a
    // different kind of object must not collapse into a successful comparison.
    if depth < 8 && Array::is_array(x) {
        let length = get(x, "length")?.as_f64().ok_or("missing array length")? as u32;
        if length > 256 {
            return Err("unexpected observation length".into());
        }
        let mut values = Vec::new();
        for i in 0..length {
            let key = JsValue::from(i);
            values.push(if Reflect::has(x, &key)? {
                observed(&Reflect::get(x, &key)?, depth + 1)?
            } else {
                json!({"jsType":"hole"})
            });
        }
        return Ok(Value::Array(values));
    }
    Err("unrepresentable observation".into())
}

// A failed prerequisite is still an observation. Never traverse a malformed
// object, inspect its properties or request its string representation.
fn unavailable_value(value: &JsValue) -> Value {
    if (value.is_null_or_undefined()
        || value.is_string()
        || value.as_bool().is_some()
        || value.as_f64().is_some())
        && let Ok(primitive) = json_value(value)
    {
        return primitive;
    }
    json!({"jsType": value.js_typeof().as_string()})
}

fn unavailable_with_value(api: &str, raw: &JsValue) -> Result<Value, JsValue> {
    Ok(json!({"unavailable": api, "value": unavailable_value(raw)}))
}

fn record(cases: &mut Map<String, Value>, id: &str, result: Result<Value, JsValue>) {
    let observed = result.unwrap_or_else(|e| {
        if let Ok(missing) = get(&e, "unavailable")
            && let Some(method) = missing.as_string()
        {
            let mut gap = json!({"unavailable":method});
            if Reflect::has(&e, &"value".into()) == Ok(true)
                && let Ok(value) = get(&e, "value")
            {
                gap["value"] = unavailable_value(&value);
            }
            return gap;
        }
        if !e.is_object() {
            return json!({"exception":null, "value":unavailable_value(&e)});
        }
        let name = get(&e, "name").ok().and_then(|v| v.as_string());
        json!({"exception":name})
    });
    assert!(
        cases.insert(id.into(), observed).is_none(),
        "duplicate observation"
    );
}

// Never call an operation just because its name was found in the inventory.
fn descriptor(global: &JsValue, receiver: &str, place: &str, name: &str) -> Result<char, JsValue> {
    let mut target = global.clone();
    match place {
        "global" => {}
        "instance" => {
            target = match receiver {
                "Document" => get(global, "document")?,
                "Location" => get(global, "location")?,
                "Navigator" => get(global, "navigator")?,
                "Event" => construct("Event", &["probe".into()])?,
                _ => return Ok('E'),
            }
        }
        "static" | "prototype" => {
            for key in receiver.split('.') {
                if target.is_null() || target.is_undefined() {
                    return Ok('R');
                }
                target = get(&target, key)?;
            }
            if place == "prototype" {
                if target.is_null() || target.is_undefined() {
                    return Ok('R');
                }
                target = get(&target, "prototype")?;
            }
        }
        _ => return Ok('E'),
    }
    if target.is_null() || target.is_undefined() {
        return Ok('R');
    }
    let key = match name {
        "@@iterator" => js_sys::Symbol::iterator().into(),
        "@@asyncIterator" => js_sys::Symbol::async_iterator().into(),
        _ => JsValue::from_str(name),
    };
    let d = Reflect::get_own_property_descriptor(target.unchecked_ref::<Object>(), &key)?;
    if d.is_undefined() {
        return Ok('M');
    }
    if Reflect::has(&d, &"value".into())? {
        return Ok(if get(&d, "value")?.is_function() {
            'F'
        } else {
            'D'
        });
    }
    Ok(
        match (get(&d, "get")?.is_function(), get(&d, "set")?.is_function()) {
            (true, true) => 'B',
            (true, false) => 'G',
            (false, true) => 'S',
            (false, false) => 'E',
        },
    )
}

// Synchronous entry keeps the report independent of the async facilities
// being measured. Each completed stage supersedes the previous snapshot.
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let global = js_sys::global();
    let document = get(&global, "document")?;
    let bindings = call(&document, "getElementById", &["bindings".into()])?;
    let source = get(&bindings, "textContent")?
        .as_string()
        .ok_or("missing observations")?;
    let probes: Vec<[String; 3]> =
        serde_json::from_str(&source).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let exposure: String = probes
        .iter()
        .map(|[receiver, place, name]| descriptor(&global, receiver, place, name).unwrap_or('E'))
        .collect();
    let mut cases = Map::new();
    values::run(&mut cases);
    dom::run(&mut cases);
    controls::run(&mut cases);
    resources::run(&mut cases);
    events::run(cases, move |cases| emit(&document, &exposure, cases))
}

fn emit(document: &JsValue, exposure: &str, cases: &Map<String, Value>) -> Result<(), JsValue> {
    let global = js_sys::global();
    let data = json!({
        "width":get(&global,"innerWidth")?.as_f64().map(|v|v as u32),
        "height":get(&global,"innerHeight")?.as_f64().map(|v|v as u32),
        "language":get(&get(&global,"navigator")?,"language")?.as_string(),
        "secure":get(&global,"isSecureContext")?.as_bool(),
        "origin":get(&get(&global,"location")?,"origin")?.as_string(),
        "exposure":exposure,"behavior":cases
    })
    .to_string();
    // Browser captures normalize whitespace and cap a node at 120 characters.
    // Emit numbered, ASCII-only fragments so the verifier can reject a gap.
    let mut ascii = String::new();
    for unit in data.encode_utf16() {
        if (33..=126).contains(&unit) {
            ascii.push(unit as u8 as char)
        } else {
            ascii.push_str(&format!("\\u{unit:04x}"))
        }
    }
    let body = get(document, "body")?;
    set(&body, "textContent", &JsValue::NULL)?;
    for (i, bytes) in ascii.as_bytes().chunks(96).enumerate() {
        let part = element(document, "div")?;
        let chunk = std::str::from_utf8(bytes).map_err(|_| "invalid chunk")?;
        set(&part, "textContent", &format!("DUI_{i:05}_{chunk}").into())?;
        call(&body, "appendChild", &[part])?;
    }
    Ok(())
}
