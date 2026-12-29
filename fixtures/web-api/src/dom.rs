//! Detached DOM operations that distinguish real behavior from API exposure.
use crate::{
    call, construct, element, get, json_value, object, record, set, unavailable_with_value,
};
use js_sys::{Array, Object, Reflect};
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsValue, closure::Closure};

type Observation = Result<Value, JsValue>;

pub fn run(cases: &mut Map<String, Value>) {
    let global = js_sys::global();
    let mut observe = |id: &str, api: &str, test: fn(&JsValue) -> Observation| {
        let result = get(&global, api).and_then(|binding| {
            if !binding.is_function() {
                return unavailable_with_value(api, &binding);
            }
            test(&get(&global, "document")?)
        });
        record(cases, id, result);
    };
    observe("tokens.toggle-force", "DOMTokenList", toggle_force);
    observe("tokens.invalid-atomic", "DOMTokenList", invalid_atomic);
    observe("html.inert-reflection", "HTMLElement", inert_reflection);
    observe(
        "intersection.invalid-root-margin",
        "IntersectionObserver",
        invalid_margin,
    );
    observe("canvas.path-contains", "HTMLCanvasElement", path_contains);
    observe("range.live-offsets", "Range", live_offsets);
    observe("range.invalid-offset", "Range", invalid_offset);
}

// Reading an implementation's iterator can itself throw.
fn token_array(tokens: &JsValue) -> Result<JsValue, JsValue> {
    let array = get(&js_sys::global(), "Array")?;
    call(&array, "from", std::slice::from_ref(tokens))
}

fn toggle_force(document: &JsValue) -> Observation {
    let el = element(document, "div")?;
    set(&el, "className", &"a a b".into())?;
    let tokens = get(&el, "classList")?;
    let forced = call(&tokens, "toggle", &["a".into(), JsValue::TRUE])?;
    let before = get(&el, "className")?;
    let removed = call(&tokens, "toggle", &["a".into(), JsValue::FALSE])?;
    json_value(&Array::of5(
        &forced,
        &before,
        &removed,
        &get(&el, "className")?,
        &token_array(&tokens)?,
    ))
}

fn invalid_atomic(document: &JsValue) -> Observation {
    let el = element(document, "div")?;
    let tokens = get(&el, "classList")?;
    call(&tokens, "add", &["original".into()])?;
    let added = call(&tokens, "add", &["first".into(), "two words".into()]);
    let remaining = json_value(&token_array(&tokens)?)?;
    match added {
        Ok(_) => Ok(remaining),
        Err(error) if !error.is_object() || !get(&error, "unavailable")?.is_undefined() => {
            Err(error)
        }
        Err(error) => Ok(json!({
            "exception": json_value(&get(&error, "name")?)?,
            "remaining": remaining
        })),
    }
}

fn inert_reflection(document: &JsValue) -> Observation {
    let el = element(document, "div")?;
    if !Reflect::has(&el, &"inert".into())? {
        return Ok(json!({"unavailable": "HTMLElement.inert"}));
    }
    let initial = get(&el, "inert")?;
    call(&el, "setAttribute", &["inert".into(), "false".into()])?;
    let reflected = get(&el, "inert")?;
    set(&el, "inert", &JsValue::FALSE)?;
    let present = call(&el, "hasAttribute", &["inert".into()])?;
    set(&el, "inert", &JsValue::TRUE)?;
    let attribute = call(&el, "getAttribute", &["inert".into()])?;
    json_value(&Array::of4(&initial, &reflected, &present, &attribute))
}

fn invalid_margin(_: &JsValue) -> Observation {
    let callback = Closure::<dyn FnMut()>::new(|| {});
    let options = Object::new();
    set(&options, "rootMargin", &"1em".into())?;
    let observer = construct(
        "IntersectionObserver",
        &[callback.as_ref().clone(), options.into()],
    )?;
    let margin = get(&observer, "rootMargin");
    call(&observer, "disconnect", &[])?;
    Ok(json!({"rootMargin": json_value(&margin?)?}))
}

fn path_contains(document: &JsValue) -> Observation {
    let canvas = element(document, "canvas")?;
    let context = call(&canvas, "getContext", &["2d".into()])?;
    if !context.is_object() {
        return unavailable_with_value("CanvasRenderingContext2D", &context);
    }
    call(&context, "beginPath", &[])?;
    call(
        &context,
        "rect",
        &[5.into(), 5.into(), 20.into(), 20.into()],
    )?;
    let inside = call(&context, "isPointInPath", &[10.into(), 10.into()])?;
    let outside = call(&context, "isPointInPath", &[30.into(), 30.into()])?;
    json_value(&Array::of2(&inside, &outside))
}

fn live_offsets(document: &JsValue) -> Observation {
    let text = object(
        "Document.createTextNode",
        call(document, "createTextNode", &["abcdef".into()])?,
    )?;
    let range = object("Document.createRange", call(document, "createRange", &[])?)?;
    call(&range, "setStart", &[text.clone(), 2.into()])?;
    call(&range, "setEnd", &[text.clone(), 5.into()])?;
    call(&text, "replaceData", &[1.into(), 3.into(), "Z".into()])?;
    json_value(&Array::of4(
        &get(&text, "data")?,
        &get(&range, "startOffset")?,
        &get(&range, "endOffset")?,
        &call(&range, "toString", &[])?,
    ))
}

fn invalid_offset(document: &JsValue) -> Observation {
    let range = object("Document.createRange", call(document, "createRange", &[])?)?;
    let text = object(
        "Document.createTextNode",
        call(document, "createTextNode", &["abc".into()])?,
    )?;
    call(&range, "setStart", &[text, 4.into()])?;
    json_value(&get(&range, "startOffset")?)
}
