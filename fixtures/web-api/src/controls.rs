//! Independent observations on detached form controls and declaration blocks.
use crate::{call, construct, get, json_value, record, set};
use js_sys::Array;
use serde_json::{Map, Value, json};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::Document;

type Observation = Result<Value, JsValue>;

pub fn run(cases: &mut Map<String, Value>) {
    let global = js_sys::global();
    let mut observe = |id: &str, api: &str, test: fn(&Document) -> Observation| {
        let result = get(&global, api).and_then(|binding| {
            if binding.is_undefined() {
                return Ok(json!({"unavailable": api}));
            }
            test(get(&global, "document")?.unchecked_ref())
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

fn range_step(document: &Document) -> Observation {
    let input = document.create_element("input")?;
    for (name, value) in [
        ("type", "range"),
        ("min", "0"),
        ("max", "10"),
        ("step", "2"),
    ] {
        input.set_attribute(name, value)?;
    }
    set(&input, "value", &"3".into())?;
    let number = get(&input, "valueAsNumber")?;
    if number.is_undefined() {
        return Ok(json!({"unavailable":"HTMLInputElement.valueAsNumber"}));
    }
    let validity = get(&input, "validity")?;
    if validity.is_null() || validity.is_undefined() {
        return Ok(json!({"unavailable":"HTMLInputElement.validity"}));
    }
    let mismatch = get(&validity, "stepMismatch")?;
    if mismatch.is_undefined() {
        return Ok(json!({"unavailable":"ValidityState.stepMismatch"}));
    }
    json_value(&Array::of3(&get(&input, "value")?, &number, &mismatch))
}

fn email_trailing_comma(document: &Document) -> Observation {
    let input = document.create_element("input")?;
    input.set_attribute("type", "email")?;
    input.set_attribute("multiple", "")?;
    set(&input, "value", &"member@example.invalid,".into())?;
    let multiple = get(&input, "multiple")?;
    if multiple.is_undefined() {
        return Ok(json!({"unavailable":"HTMLInputElement.multiple"}));
    }
    let validity = get(&input, "validity")?;
    if validity.is_null() || validity.is_undefined() {
        return Ok(json!({"unavailable":"HTMLInputElement.validity"}));
    }
    let mismatch = get(&validity, "typeMismatch")?;
    if mismatch.is_undefined() {
        return Ok(json!({"unavailable":"ValidityState.typeMismatch"}));
    }
    json_value(&Array::of3(&get(&input, "value")?, &multiple, &mismatch))
}

fn formdata_event(document: &Document) -> Observation {
    let form = document.create_element("form")?;
    let input = document.create_element("input")?;
    input.set_attribute("name", "field")?;
    input.set_attribute("value", "value")?;
    form.append_child(&input)?;
    let count = Rc::new(Cell::new(0_u32));
    let events = count.clone();
    let listener = Closure::<dyn FnMut()>::new(move || events.set(events.get() + 1));
    let callback = listener.as_ref().unchecked_ref();
    form.add_event_listener_with_callback("formdata", callback)?;
    let result = construct("FormData", &[form.clone().into()]);
    form.remove_event_listener_with_callback("formdata", callback)?;
    let data = result?;
    if !get(&data, "get")?.is_function() {
        return Ok(json!({"unavailable":"FormData.get"}));
    }
    let field = call(&data, "get", &["field".into()])?;
    json_value(&Array::of2(&count.get().into(), &field))
}

fn hidden_until_found(document: &Document) -> Observation {
    let el = document.create_element("div")?;
    el.set_attribute("hidden", "until-found")?;
    let hidden = get(&el, "hidden")?;
    if hidden.is_undefined() {
        return Ok(json!({"unavailable":"HTMLElement.hidden"}));
    }
    json_value(&hidden)
}

fn empty_priority(document: &Document) -> Observation {
    let element = document.create_element("div")?;
    let style = get(&element, "style")?;
    if style.is_null() || style.is_undefined() {
        return Ok(json!({"unavailable":"HTMLElement.style"}));
    }
    for method in ["setProperty", "getPropertyValue"] {
        if !get(&style, method)?.is_function() {
            return Ok(json!({"unavailable":format!("CSSStyleDeclaration.{method}")}));
        }
    }
    let property = JsValue::from_str("color");
    call(&style, "setProperty", &[property.clone(), "red".into()])?;
    let before = call(&style, "getPropertyValue", std::slice::from_ref(&property))?;
    call(
        &style,
        "setProperty",
        &[property.clone(), "".into(), "x".into()],
    )?;
    let after = call(&style, "getPropertyValue", &[property])?;
    json_value(&Array::of2(&before, &after))
}

fn item_order(document: &Document) -> Observation {
    let element = document.create_element("div")?;
    let style = get(&element, "style")?;
    if style.is_null() || style.is_undefined() {
        return Ok(json!({"unavailable":"HTMLElement.style"}));
    }
    if get(&style, "cssText")?.is_undefined() {
        return Ok(json!({"unavailable":"CSSStyleDeclaration.cssText"}));
    }
    if !get(&style, "item")?.is_function() {
        return Ok(json!({"unavailable":"CSSStyleDeclaration.item"}));
    }
    set(&style, "cssText", &"color:red!important;opacity:1".into())?;
    let first = call(&style, "item", &[0.into()])?;
    let second = call(&style, "item", &[1.into()])?;
    json_value(&Array::of2(&first, &second))
}

fn labelledby_order(document: &Document) -> Observation {
    let group = document.create_element("div")?;
    for id in ["first", "second"] {
        let label = document.create_element("span")?;
        label.set_id(id);
        label.set_text_content(Some(id));
        group.append_child(&label)?;
    }
    let control = document.create_element("button")?;
    group.append_child(&control)?;
    control.set_attribute("aria-labelledby", "second first")?;
    let labels = get(&control, "ariaLabelledByElements")?;
    if labels.is_undefined() {
        return Ok(json!({"unavailable":"Element.ariaLabelledByElements"}));
    }
    if !Array::is_array(&labels) {
        return json_value(&labels);
    }
    let ids = Array::new();
    for label in Array::from(&labels) {
        ids.push(&get(&label, "id")?);
    }
    json_value(&ids)
}
