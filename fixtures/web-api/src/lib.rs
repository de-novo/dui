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

fn call(target: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f: Function = get(target, method)?.dyn_into()?;
    Reflect::apply(&f, target, &args.iter().collect::<Array>())
}

fn construct(name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f: Function = get(&js_sys::global(), name)?.dyn_into()?;
    Reflect::construct(&f, &args.iter().collect::<Array>())
}

fn json_value(x: &JsValue) -> Result<Value, JsValue> {
    if x.is_undefined() {
        return Ok(Value::Null);
    }
    let text = js_sys::JSON::stringify(x)?
        .as_string()
        .ok_or("no JSON value")?;
    serde_json::from_str(&text).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn record(cases: &mut Map<String, Value>, id: &str, result: Result<Value, JsValue>) {
    let observed = result.unwrap_or_else(|e| {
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

#[wasm_bindgen(start)]
pub async fn start() -> Result<(), JsValue> {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .ok_or("missing document")?;
    let source = document
        .get_element_by_id("bindings")
        .and_then(|n| n.text_content())
        .ok_or("missing observations")?;
    let probes: Vec<[String; 3]> =
        serde_json::from_str(&source).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let global = js_sys::global();
    let exposure: String = probes
        .iter()
        .map(|[receiver, place, name]| descriptor(&global, receiver, place, name).unwrap_or('E'))
        .collect();
    let mut cases = Map::new();
    values::run(&mut cases);
    dom::run(&mut cases);
    events::run(&mut cases).await;
    controls::run(&mut cases);
    resources::run(&mut cases);
    let data = json!({
        "width":get(&global,"innerWidth")?.as_f64().map(|v|v as u32),
        "height":get(&global,"innerHeight")?.as_f64().map(|v|v as u32),
        "language":get(&get(&global,"navigator")?,"language")?.as_string(),
        "secure":get(&global,"isSecureContext")?.as_bool(),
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
    let body = document.body().ok_or("missing body")?;
    body.set_text_content(None);
    for (i, bytes) in ascii.as_bytes().chunks(96).enumerate() {
        let part = document.create_element("div")?;
        let chunk = std::str::from_utf8(bytes).map_err(|_| "invalid chunk")?;
        part.set_text_content(Some(&format!("DUI_{i:05}_{chunk}")));
        body.append_child(&part)?;
    }
    Ok(())
}
