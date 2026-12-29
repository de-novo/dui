use crate::{call, get, set};
use js_sys::{Function, Object, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

async fn settle(value: JsValue) -> Result<JsValue, JsValue> {
    JsFuture::from(Promise::resolve(&value)).await
}

#[wasm_bindgen]
pub fn react(ns: JsValue, original: JsValue, runtime: JsValue) -> Result<JsValue, JsValue> {
    let base = if original.is_object() || original.is_function() {
        &original
    } else {
        &ns
    };
    // Keep the original prototype (including a module namespace's null prototype).
    let object = get(&js_sys::global(), "Object")?;
    let prototype = call(&object, "getPrototypeOf", std::slice::from_ref(base))?;
    let wrapped = call(&object, "create", &[prototype])?;
    call(&object, "assign", &[wrapped.clone(), base.clone()])?;

    let lazy =
        Closure::<dyn Fn(JsValue) -> Result<JsValue, JsValue>>::own(move |loader: JsValue| {
            let kind = call(&ns, "lazy", std::slice::from_ref(&loader))?;
            call(&runtime, "captureLazy", &[kind.clone(), loader])?;
            Ok(kind)
        })
        .into_js_value();
    set(&wrapped, "lazy", &lazy)?;
    let exports = Object::new();
    set(&exports, "lazy", &lazy)?;
    set(&exports, "wrapped", &wrapped)?;
    Ok(exports.into())
}

#[wasm_bindgen]
pub async fn load(runtime: JsValue, label: JsValue, read: Function) -> Result<JsValue, JsValue> {
    let result = match read.call0(&JsValue::UNDEFINED) {
        Ok(value) => settle(value).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(module) => Ok(module),
        Err(error) => {
            call(&runtime, "recordModuleError", &[label, error])?;
            Ok(JsValue::NULL)
        }
    }
}

#[wasm_bindgen]
pub async fn invoke(
    runtime: JsValue,
    ns: JsValue,
    name: String,
    label: JsValue,
) -> Result<(), JsValue> {
    if ns.is_truthy() && get(&ns, &name)?.is_function() {
        // Resolve the live export inside the host's error boundary and retain its receiver.
        let factory =
            Closure::<dyn Fn() -> Result<JsValue, JsValue>>::own(move || call(&ns, &name, &[]));
        settle(call(
            &runtime,
            "invokeFactory",
            &[label, factory.as_ref().clone()],
        )?)
        .await?;
    }
    Ok(())
}

#[wasm_bindgen]
pub async fn finish(
    runtime: JsValue,
    react: JsValue,
    create_root: JsValue,
    entry: JsValue,
    root: JsValue,
) -> Result<(), JsValue> {
    for module in [entry, root] {
        if !module.is_null_or_undefined()
            && get(&module, "default")?.is_truthy()
            && call(
                &runtime,
                "renderApplication",
                &[react.clone(), create_root.clone(), get(&module, "default")?],
            )?
            .is_truthy()
        {
            break;
        }
    }
    settle(call(&runtime, "finishProbe", &[])?).await?;
    Ok(())
}
