//! Observable URL, parameter, exception and structured-clone behavior.
use crate::{call, get, json_value, record, set};
use js_sys::{Array, Error, Object, Uint8Array, global};
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{DomException, Url, UrlSearchParams};

pub fn run(cases: &mut Map<String, Value>) {
    let scope = global();
    let mut observe = |id: &str, api: &str, run: fn() -> Result<Value, JsValue>| {
        let result = get(&scope, api).and_then(|binding| {
            if binding.is_undefined() {
                Ok(json!({"unavailable":api}))
            } else {
                run()
            }
        });
        record(cases, id, result);
    };

    observe("url.relative", "URL", || {
        let url = Url::new_with_base("../a b?q=1#part", "https://EXAMPLE.invalid:443/base/page")?;
        Ok(json!([url.href(), url.origin(), url.pathname()]))
    });
    observe("url.invalid-port", "URL", || {
        Ok(json!(Url::new("https://example.invalid:65536/")?.href()))
    });
    observe("params.duplicate-order", "URLSearchParams", || {
        let params = UrlSearchParams::new_with_str("b=first&a=%2B&b=second&a=+")?;
        params.sort()?;
        json_value(&Array::of3(
            &call(&params, "toString", &[])?,
            &params.get_all("a"),
            &params.get_all("b"),
        ))
    });
    observe("params.delete-value", "URLSearchParams", || {
        let params = UrlSearchParams::new_with_str("a=1&b=2&a=3&a=1")?;
        // web-sys exposes only the single-argument delete and has overloads.
        let pair = [JsValue::from_str("a"), JsValue::from_str("1")];
        call(&params, "delete", &pair)?;
        json_value(&Array::of3(
            &call(&params, "toString", &[])?,
            &call(&params, "has", &pair)?,
            &call(&params, "has", &["a".into(), "3".into()])?,
        ))
    });
    observe("url.live-params", "URL", || {
        let url = Url::new("https://example.invalid/?x=a%20b&x=c")?;
        let params = url.search_params();
        params.set("x", "x y");
        let after_set = url.search();
        url.set_search("?next=1&next=2");
        Ok(json!([
            after_set,
            params == url.search_params(),
            json_value(&params.get_all("next"))?
        ]))
    });
    observe("dom-exception.legacy-code", "DOMException", || {
        let error = DomException::new_with_message_and_name("closed", "InvalidStateError")?;
        Ok(json!([
            error.name(),
            error.message(),
            error.code(),
            error.is_instance_of::<Error>()
        ]))
    });

    observe("clone.alias-cycle", "structuredClone", || {
        let shared = Object::new();
        set(&shared, "value", &1.into())?;
        let graph = Object::new();
        set(&graph, "a", &shared)?;
        set(&graph, "b", &shared)?;
        set(&graph, "self", &graph)?;
        let copy = call(&global(), "structuredClone", &[graph.into()])?;
        let a = get(&copy, "a")?;
        set(&a, "value", &2.into())?;
        let b = get(&copy, "b")?;
        Ok(json!([
            get(&copy, "self")? == copy,
            a == b,
            json_value(&get(&b, "value")?)?,
            json_value(&get(&shared, "value")?)?
        ]))
    });
    observe("clone.transfer", "structuredClone", || {
        let view = Uint8Array::new_from_slice(&[7, 8]);
        let options = Object::new();
        set(&options, "transfer", &Array::of1(&view.buffer()))?;
        let copy = call(
            &global(),
            "structuredClone",
            &[view.clone().into(), options.into()],
        )?;
        let result = Array::of2(&view.byte_length().into(), &get(&copy, "byteLength")?);
        for byte in Array::from(&copy).iter() {
            result.push(&byte);
        }
        json_value(&result)
    });
    observe("clone.function-error", "structuredClone", || {
        let input = Object::new();
        let function = Closure::<dyn Fn() -> i32>::new(|| 1);
        set(&input, "fn", function.as_ref())?;
        let copy = call(&global(), "structuredClone", &[input.into()])?;
        json_value(&get(&copy, "fn")?.js_typeof())
    });
}
