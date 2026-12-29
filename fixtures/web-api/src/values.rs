//! Observable URL, parameter, exception and structured-clone behavior.
use crate::{
    binding, call, construct, get, json_value, object, record, set, unavailable_with_value,
};
use js_sys::{Array, Function, Object, Reflect, Symbol, global};
use serde_json::{Map, Value};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

type Observation = Result<Value, JsValue>;

pub fn run(cases: &mut Map<String, Value>) {
    record(cases, "url.relative", relative());
    record(cases, "url.invalid-port", invalid_port());
    record(cases, "params.duplicate-order", duplicate_order());
    record(cases, "params.delete-value", delete_value());
    record(cases, "params.pair-realm", pair_realm());
    record(cases, "url.live-params", live_params());
    record(cases, "url.opaque-query", opaque_query());
    record(cases, "dom-exception.legacy-code", legacy_code());
    record(cases, "clone.alias-cycle", alias_cycle());
    record(cases, "clone.transfer", transfer());
    record(cases, "clone.function-error", function_error());
}

fn relative() -> Observation {
    let url = construct(
        "URL",
        &[
            "../a b?q=1#part".into(),
            "https://EXAMPLE.invalid:443/base/page".into(),
        ],
    )?;
    json_value(&Array::of3(
        &get(&url, "href")?,
        &get(&url, "origin")?,
        &get(&url, "pathname")?,
    ))
}

fn invalid_port() -> Observation {
    let url = construct("URL", &["https://example.invalid:65536/".into()])?;
    json_value(&get(&url, "href")?)
}

fn duplicate_order() -> Observation {
    let params = construct("URLSearchParams", &["b=first&a=%2B&b=second&a=+".into()])?;
    call(&params, "sort", &[])?;
    json_value(&Array::of3(
        &call(&params, "toString", &[])?,
        &call(&params, "getAll", &["a".into()])?,
        &call(&params, "getAll", &["b".into()])?,
    ))
}

fn delete_value() -> Observation {
    let params = construct("URLSearchParams", &["a=1&b=2&a=3&a=1".into()])?;
    let pair = [JsValue::from_str("a"), JsValue::from_str("1")];
    call(&params, "delete", &pair)?;
    json_value(&Array::of3(
        &call(&params, "toString", &[])?,
        &call(&params, "has", &pair)?,
        &call(&params, "has", &["a".into(), "3".into()])?,
    ))
}

// Compare the actual constructor and prototype. A host exception can have
// the right name but fail the page's instanceof check.
fn pair_realm() -> Observation {
    let page = global();
    let params = binding(&page, "URLSearchParams")?;
    let class = binding(&page, "TypeError")?;
    let proto = object("TypeError.prototype", get(&class, "prototype")?)?;
    let has_instance = match Reflect::get(&class, &Symbol::has_instance())?.dyn_into::<Function>() {
        Ok(hook) => hook,
        Err(value) => return unavailable_with_value("TypeError[Symbol.hasInstance]", &value),
    };
    let results = Array::new();
    for length in 0..=3 {
        let entry = ["name", "value", "extra"]
            .into_iter()
            .take(length)
            .map(JsValue::from_str)
            .collect::<Array>();
        let init = Array::of2(&Array::of2(&"key".into(), &"one".into()), &entry);
        let row = match Reflect::construct(&params, &Array::of1(&init)) {
            Ok(instance) => Array::of2(&"returned".into(), &call(&instance, "toString", &[])?),
            Err(error) if error.is_object() => {
                let prototype = Reflect::get_prototype_of(&error)?;
                Array::of4(
                    &get(&error, "name")?,
                    &(get(&error, "constructor")? == JsValue::from(class.clone())).into(),
                    &(JsValue::from(prototype) == proto).into(),
                    &Reflect::apply(&has_instance, &class, &Array::of1(&error))?,
                )
            }
            Err(error) => return Err(error),
        };
        results.push(&row);
    }
    json_value(&results)
}

fn opaque_query() -> Observation {
    let results = Array::new();
    for suffix in ["", "#anchor"] {
        let input = format!("example:card  ?view=summary{suffix}");
        let url = construct("URL", &[input.into()])?;
        let before = get(&url, "pathname")?;
        let params = object("URL.searchParams", get(&url, "searchParams")?)?;
        call(&params, "delete", &["view".into()])?;
        results.push(&Array::of3(
            &before,
            &get(&url, "pathname")?,
            &get(&url, "href")?,
        ));
    }
    json_value(&results)
}

fn live_params() -> Observation {
    let url = construct("URL", &["https://example.invalid/?x=a%20b&x=c".into()])?;
    let params = get(&url, "searchParams")?;
    if !params.is_object() {
        return unavailable_with_value("URL.searchParams", &params);
    }
    call(&params, "set", &["x".into(), "x y".into()])?;
    let after_set = get(&url, "search")?;
    set(&url, "search", &"?next=1&next=2".into())?;
    let current = get(&url, "searchParams")?;
    if !current.is_object() {
        return unavailable_with_value("URL.searchParams", &current);
    }
    json_value(&Array::of3(
        &after_set,
        &(params == current).into(),
        &call(&params, "getAll", &["next".into()])?,
    ))
}

fn legacy_code() -> Observation {
    let error = construct(
        "DOMException",
        &["closed".into(), "InvalidStateError".into()],
    )?;
    // The instanceof check must also stay inside this case if its hook throws.
    let class = get(&global(), "Error")?;
    if !class.is_function() {
        return unavailable_with_value("Error", &class);
    }
    let hook = match Reflect::get(&class, &Symbol::has_instance())?.dyn_into::<Function>() {
        Ok(hook) => hook,
        Err(value) => return unavailable_with_value("Error[Symbol.hasInstance]", &value),
    };
    let instance = Reflect::apply(&hook, &class, &Array::of1(&error))?;
    json_value(&Array::of4(
        &get(&error, "name")?,
        &get(&error, "message")?,
        &get(&error, "code")?,
        &instance,
    ))
}

fn alias_cycle() -> Observation {
    let shared = Object::new();
    set(&shared, "value", &1.into())?;
    let graph = Object::new();
    set(&graph, "a", &shared)?;
    set(&graph, "b", &shared)?;
    set(&graph, "self", &graph)?;
    let copy = call(&global(), "structuredClone", &[graph.into()])?;
    if !copy.is_object() {
        return unavailable_with_value("structuredClone", &copy);
    }
    let a = get(&copy, "a")?;
    if !a.is_object() {
        return unavailable_with_value("structuredClone.a", &a);
    }
    set(&a, "value", &2.into())?;
    let b = get(&copy, "b")?;
    if !b.is_object() {
        return unavailable_with_value("structuredClone.b", &b);
    }
    let cycle = get(&copy, "self")?;
    if !cycle.is_object() {
        return unavailable_with_value("structuredClone.self", &cycle);
    }
    json_value(&Array::of4(
        &(cycle == copy).into(),
        &(a == b).into(),
        &get(&b, "value")?,
        &get(&shared, "value")?,
    ))
}

fn transfer() -> Observation {
    let view = construct("Uint8Array", &[Array::of2(&7.into(), &8.into()).into()])?;
    let options = Object::new();
    let buffer = get(&view, "buffer")?;
    if !buffer.is_object() {
        return unavailable_with_value("Uint8Array.buffer", &buffer);
    }
    set(&options, "transfer", &Array::of1(&buffer))?;
    let copy = call(
        &global(),
        "structuredClone",
        &[view.clone(), options.into()],
    )?;
    if !copy.is_object() {
        return unavailable_with_value("structuredClone", &copy);
    }
    json_value(&Array::of4(
        &get(&view, "byteLength")?,
        &get(&copy, "byteLength")?,
        &get(&copy, "0")?,
        &get(&copy, "1")?,
    ))
}

fn function_error() -> Observation {
    let input = Object::new();
    let function = Closure::<dyn Fn() -> i32>::new(|| 1);
    set(&input, "fn", function.as_ref())?;
    let copy = call(&global(), "structuredClone", &[input.into()])?;
    if !copy.is_object() {
        return unavailable_with_value("structuredClone", &copy);
    }
    let cloned_function = get(&copy, "fn")?;
    if !cloned_function.is_function() {
        return unavailable_with_value("structuredClone.fn", &cloned_function);
    }
    json_value(&cloned_function.js_typeof())
}
