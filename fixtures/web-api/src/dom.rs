//! Detached DOM operations that distinguish real behavior from API exposure.
use crate::{call, construct, get, json_value, record, set};
use js_sys::{Array, Object, Reflect};
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Document, HtmlCanvasElement};

type Observation = Result<Value, JsValue>;

pub fn run(cases: &mut Map<String, Value>) {
    let mut observe = |id: &str, api: &str, test: fn(&Document) -> Observation| {
        let result = get(&js_sys::global(), api).and_then(|binding| {
            if binding.is_undefined() {
                return Ok(json!({"unavailable": api}));
            }
            let document = get(&js_sys::global(), "document")?;
            test(document.unchecked_ref())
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

fn toggle_force(document: &Document) -> Observation {
    let el = document.create_element("div")?;
    el.set_class_name("a a b");
    let tokens = el.class_list();
    let forced = tokens.toggle_with_force("a", true)?;
    let before = el.class_name();
    let removed = tokens.toggle_with_force("a", false)?;
    let remaining = json_value(&Array::from(&tokens))?;
    Ok(json!([forced, before, removed, el.class_name(), remaining]))
}

fn invalid_atomic(document: &Document) -> Observation {
    let tokens = document.create_element("div")?.class_list();
    tokens.add_1("original")?;
    let added = tokens.add_2("first", "two words");
    let remaining = json_value(&Array::from(&tokens))?;
    match added {
        Ok(()) => Ok(remaining),
        Err(error) => Ok(json!({
            "exception": get(&error, "name")?.as_string(),
            "remaining": remaining
        })),
    }
}

fn inert_reflection(document: &Document) -> Observation {
    let el = document.create_element("div")?;
    if !Reflect::has(&el, &"inert".into())? {
        return Ok(json!({"unavailable": "HTMLElement.inert"}));
    }
    // A setter-only fallback returns undefined. Preserve it as a null array
    // entry instead of coercing it to false through a typed boolean getter.
    let initial = get(&el, "inert")?;
    el.set_attribute("inert", "false")?;
    let reflected = get(&el, "inert")?;
    set(&el, "inert", &JsValue::FALSE)?;
    let removed = !el.has_attribute("inert");
    set(&el, "inert", &JsValue::TRUE)?;
    let attribute = call(&el, "getAttribute", &["inert".into()])?;
    json_value(&Array::of4(
        &initial,
        &reflected,
        &removed.into(),
        &attribute,
    ))
}

fn invalid_margin(_: &Document) -> Observation {
    let callback = Closure::<dyn FnMut()>::new(|| {});
    let options = Object::new();
    set(&options, "rootMargin", &"1em".into())?;
    let observer = construct(
        "IntersectionObserver",
        &[callback.as_ref().clone(), options.into()],
    )?;
    let margin = get(&observer, "rootMargin");
    call(&observer, "disconnect", &[])?;
    Ok(json!({"rootMargin": margin?.as_string()}))
}

fn path_contains(document: &Document) -> Observation {
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.unchecked_into();
    let Some(context) = canvas.get_context("2d")? else {
        return Ok(json!({"unavailable": "CanvasRenderingContext2D"}));
    };
    if !get(&context, "isPointInPath")?.is_function() {
        return Ok(json!({"unavailable": "CanvasRenderingContext2D.isPointInPath"}));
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

fn live_offsets(document: &Document) -> Observation {
    let text = document.create_text_node("abcdef");
    let range = document.create_range()?;
    range.set_start(&text, 2)?;
    range.set_end(&text, 5)?;
    text.replace_data(1, 3, "Z")?;
    let selected = call(&range, "toString", &[])?.as_string();
    Ok(json!([
        text.data(),
        range.start_offset()?,
        range.end_offset()?,
        selected
    ]))
}

fn invalid_offset(document: &Document) -> Observation {
    let range = document.create_range()?;
    range.set_start(&document.create_text_node("abc"), 4)?;
    Ok(json!(range.start_offset()?))
}
