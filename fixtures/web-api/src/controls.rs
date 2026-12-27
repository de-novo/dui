//! Independent observations on detached form controls and declaration blocks.
use crate::{call, construct, get, json_value, record, set};
use js_sys::{Array, Reflect};
use serde_json::{Map, Value, json};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsValue, closure::Closure};

type Observation = Result<Value, JsValue>;

pub fn run(cases: &mut Map<String, Value>) {
    let global = js_sys::global();
    let mut observe = |id: &str, api: &str, test: fn(&JsValue) -> Observation| {
        let result = get(&global, api).and_then(|binding| {
            if binding.is_undefined() || binding.is_null() {
                return Ok(json!({"unavailable": api, "value": json_value(&binding)?}));
            }
            test(&get(&global, "document")?)
        });
        record(cases, id, result);
    };
    observe("input.range-step", "HTMLInputElement", range_step);
    observe(
        "input.email-trailing-comma",
        "HTMLInputElement",
        email_trailing_comma,
    );
    observe("formdata.construct-event", "FormData", formdata_event);
    observe("html.hidden-until-found", "HTMLElement", hidden_until_found);
    observe(
        "cssom.empty-priority",
        "CSSStyleDeclaration",
        empty_priority,
    );
    observe("cssom.item-order", "CSSStyleDeclaration", item_order);
    observe("aria.labelledby-order", "Element", labelledby_order);
}

fn element(document: &JsValue, tag: &str) -> Result<JsValue, JsValue> {
    call(document, "createElement", &[tag.into()])
}

fn attribute(el: &JsValue, name: &str, value: &str) -> Result<(), JsValue> {
    call(el, "setAttribute", &[name.into(), value.into()])?;
    Ok(())
}

// A missing property and a present getter returning undefined are distinct.
fn input_state(input: &JsValue, property: &str, mismatch: &str) -> Observation {
    if !Reflect::has(input, &property.into())? {
        return Ok(json!({"unavailable":format!("HTMLInputElement.{property}")}));
    }
    let value = get(input, "value")?;
    let current = get(input, property)?;
    let validity = get(input, "validity")?;
    if !validity.is_object() {
        return Ok(
            json!({"unavailable":"HTMLInputElement.validity", "value":json_value(&validity)?}),
        );
    }
    if !Reflect::has(&validity, &mismatch.into())? {
        return Ok(json!({"unavailable":format!("ValidityState.{mismatch}")}));
    }
    json_value(&Array::of3(&value, &current, &get(&validity, mismatch)?))
}

fn range_step(document: &JsValue) -> Observation {
    let input = element(document, "input")?;
    for (name, value) in [
        ("type", "range"),
        ("min", "0"),
        ("max", "10"),
        ("step", "2"),
    ] {
        attribute(&input, name, value)?;
    }
    set(&input, "value", &"3".into())?;
    input_state(&input, "valueAsNumber", "stepMismatch")
}

fn email_trailing_comma(document: &JsValue) -> Observation {
    let input = element(document, "input")?;
    attribute(&input, "type", "email")?;
    attribute(&input, "multiple", "")?;
    set(&input, "value", &"member@example.invalid,".into())?;
    input_state(&input, "multiple", "typeMismatch")
}

fn formdata_event(document: &JsValue) -> Observation {
    let form = element(document, "form")?;
    let input = element(document, "input")?;
    attribute(&input, "name", "field")?;
    attribute(&input, "value", "value")?;
    call(&form, "appendChild", &[input])?;
    if !get(&form, "removeEventListener")?.is_function() {
        return Ok(json!({"unavailable":"EventTarget.removeEventListener"}));
    }
    let count = Rc::new(Cell::new(0_u32));
    let events = count.clone();
    let listener = Closure::<dyn FnMut()>::new(move || events.set(events.get() + 1));
    let args = ["formdata".into(), listener.as_ref().clone()];
    call(&form, "addEventListener", &args)?;
    let result = construct("FormData", std::slice::from_ref(&form));
    call(&form, "removeEventListener", &args)?;
    let field = call(&result?, "get", &["field".into()])?;
    json_value(&Array::of2(&count.get().into(), &field))
}

fn hidden_until_found(document: &JsValue) -> Observation {
    let el = element(document, "div")?;
    attribute(&el, "hidden", "until-found")?;
    if !Reflect::has(&el, &"hidden".into())? {
        return Ok(json!({"unavailable":"HTMLElement.hidden"}));
    }
    json_value(&get(&el, "hidden")?)
}

fn with_style(document: &JsValue, test: fn(&JsValue) -> Observation) -> Observation {
    let style = get(&element(document, "div")?, "style")?;
    if !style.is_object() {
        return Ok(json!({"unavailable":"HTMLElement.style", "value":json_value(&style)?}));
    }
    test(&style)
}

fn empty_priority(document: &JsValue) -> Observation {
    with_style(document, |style| {
        let property = JsValue::from_str("color");
        call(style, "setProperty", &[property.clone(), "red".into()])?;
        let before = call(style, "getPropertyValue", std::slice::from_ref(&property))?;
        call(
            style,
            "setProperty",
            &[property.clone(), "".into(), "x".into()],
        )?;
        let after = call(style, "getPropertyValue", &[property])?;
        json_value(&Array::of2(&before, &after))
    })
}

fn item_order(document: &JsValue) -> Observation {
    with_style(document, |style| {
        if !Reflect::has(style, &"cssText".into())? {
            return Ok(json!({"unavailable":"CSSStyleDeclaration.cssText"}));
        }
        set(style, "cssText", &"color:red!important;opacity:1".into())?;
        let first = call(style, "item", &[0.into()])?;
        let second = call(style, "item", &[1.into()])?;
        json_value(&Array::of2(&first, &second))
    })
}

fn labelledby_order(document: &JsValue) -> Observation {
    let group = element(document, "div")?;
    for id in ["first", "second"] {
        let label = element(document, "span")?;
        set(&label, "id", &id.into())?;
        set(&label, "textContent", &id.into())?;
        call(&group, "appendChild", &[label])?;
    }
    let control = element(document, "button")?;
    call(&group, "appendChild", std::slice::from_ref(&control))?;
    attribute(&control, "aria-labelledby", "second first")?;
    if !Reflect::has(&control, &"ariaLabelledByElements".into())? {
        return Ok(json!({"unavailable":"Element.ariaLabelledByElements"}));
    }
    let labels = get(&control, "ariaLabelledByElements")?;
    if !Array::is_array(&labels) {
        return json_value(&labels);
    }
    let length = get(&labels, "length")?
        .as_f64()
        .ok_or("missing label array length")? as u32;
    let ids = Array::new_with_length(length);
    for index in 0..length {
        let key = index.to_string();
        if Reflect::has(&labels, &index.into())? {
            let label = get(&labels, &key)?;
            if !label.is_object() {
                // A string entry must not compare equal to an element with that ID.
                return Ok(json!({"index": index, "primitive": json_value(&label)?}));
            }
            set(&ids, &key, &get(&label, "id")?)?;
        }
    }
    json_value(&ids)
}
