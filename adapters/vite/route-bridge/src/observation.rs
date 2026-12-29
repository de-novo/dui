//! Preserve references in the application realm. Only the final report is data.
use crate::{
    Output, call, error_message, get, lazy, navigation, object, optional, records, set, state,
};
use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

fn registrable(value: &JsValue) -> bool {
    value.is_function() || value.is_object()
}

#[wasm_bindgen(js_name=registerModule)]
pub fn register_module(module: JsValue, namespace: JsValue) -> Result<(), JsValue> {
    if !namespace.is_object() {
        return Ok(());
    }
    let shared = state();
    for key in Object::keys(namespace.unchecked_ref::<Object>()).iter() {
        let value = Reflect::get(&namespace, &key)?;
        if registrable(&value) && !shared.identities.has(value.unchecked_ref()) {
            let identity = object(&[("module", module.clone()), ("export", key)])?;
            shared.identities.set(value.unchecked_ref(), &identity);
        }
    }
    Ok(())
}

#[wasm_bindgen(js_name=recordModuleError)]
pub fn record_module_error(module: JsValue, error: JsValue) -> Result<(), JsValue> {
    state().module_errors.push(&object(&[
        ("module", module),
        ("error", error_message(&error).into()),
    ])?);
    Ok(())
}

#[wasm_bindgen(js_name=registerLibraryComponent)]
pub fn register_library_component(name: JsValue, value: JsValue) {
    if registrable(&value) {
        state().library_types.set(value.unchecked_ref(), &name);
    }
}

#[wasm_bindgen(js_name=configureRouter)]
pub fn configure_router(spec: JsValue) -> Result<(), JsValue> {
    if !spec.is_object() {
        return Ok(());
    }
    let shared = state();
    for (name, field) in [
        ("pathFactories", &shared.path_factories),
        ("hashFactories", &shared.hash_factories),
    ] {
        if let Ok(factories) = get(&spec, name)?.dyn_into::<Array>() {
            let mut names = Vec::new();
            records::visit_array(&factories, |v| {
                names.extend(v.as_string());
                Ok(())
            })?;
            field.replace(names);
        }
    }
    if let Some(name) = get(&spec, "routeComponent")?.as_string() {
        shared.route_component.replace(name);
    }
    Ok(())
}

#[wasm_bindgen(js_name=noteRouterMode)]
pub fn note_router_mode(mode: &str) {
    match mode {
        "path" => state().mode.set("path"),
        "hash" => state().mode.set("hash"),
        _ => {}
    }
}

#[wasm_bindgen(js_name=captureFactory)]
pub fn capture_factory(factory: String, args: Array, stack: JsValue) -> Result<(), JsValue> {
    let shared = state();
    if shared.hash_factories.borrow().contains(&factory) {
        shared.mode.set("hash");
    }
    if shared.path_factories.borrow().contains(&factory) {
        shared.mode.set("path");
    }
    let routes = Reflect::get(&args, &0.into())?;
    if !routes.is_object() || shared.capture_set.has(routes.unchecked_ref()) {
        return Ok(());
    }
    shared.capture_set.add(routes.unchecked_ref());
    shared.captures.push(&object(&[
        ("factory", factory.into()),
        ("routes", routes),
        ("stack", stack),
    ])?);
    Ok(())
}

#[wasm_bindgen(js_name=captureLazy)]
pub fn capture_lazy(value: JsValue, loader: JsValue) {
    if registrable(&value) && loader.is_function() {
        state().lazy_loaders.set(value.unchecked_ref(), &loader);
    }
}

fn attempt(result: Result<JsValue, JsValue>, success: &str) -> Output {
    match result {
        Ok(_) => object(&[("status", success.into())]),
        Err(error) => object(&[
            ("status", "error".into()),
            ("error", error_message(&error).into()),
        ]),
    }
}

#[wasm_bindgen(js_name=invokeFactory)]
pub async fn invoke_factory(label: JsValue, factory: Function) -> Result<(), JsValue> {
    let outcome = match factory.call0(&JsValue::UNDEFINED) {
        Ok(value) => JsFuture::from(Promise::resolve(&value)).await,
        Err(error) => Err(error),
    };
    let record = attempt(outcome, "ok")?;
    set(&record, "label", &label)?;
    state().invocations.push(&record);
    Ok(())
}

#[wasm_bindgen(js_name=renderApplication)]
pub fn render_application(
    react: JsValue,
    create_root: JsValue,
    component: JsValue,
) -> Result<bool, JsValue> {
    let Some(create_root) = create_root
        .dyn_ref::<Function>()
        .filter(|_| registrable(&component))
    else {
        return Ok(false);
    };
    let result = (|| -> Result<Option<JsValue>, JsValue> {
        let document = get(&js_sys::global(), "document")?;
        if !optional(&document, "createElement")?.is_function() {
            return Ok(None);
        }
        let host = call(&document, "createElement", &["div".into()])?;
        let body = get(&document, "body")?;
        if host.is_falsy() || body.is_falsy() {
            return Ok(None);
        }
        call(
            &host,
            "setAttribute",
            &["data-dui-route-probe-root".into(), "".into()],
        )?;
        call(&body, "appendChild", std::slice::from_ref(&host))?;
        let root = create_root.call1(&JsValue::UNDEFINED, &host)?;
        let element = call(&react, "createElement", &[component])?;
        call(&root, "render", &[element]).map(Some)
    })()
    .transpose();
    let Some(result) = result else {
        return Ok(false);
    };
    let invoked = result.is_ok();
    state().render_attempts.push(&attempt(result, "invoked")?);
    Ok(invoked)
}

fn publish() -> Result<(), JsValue> {
    navigation::process()?;
    let shared = state();
    let captures = Array::new();
    for capture in shared.captures.iter() {
        let routes = get(&capture, "routes")?;
        let serialized = if Array::is_array(&routes) {
            records::serialize_array(&routes, &mut Vec::new())?
        } else {
            Array::new()
        };
        let item = Object::new();
        for key in ["factory", "stack", "base", "location"] {
            set(&item, key, &get(&capture, key)?)?;
        }
        set(&item, "routes", &serialized)?;
        captures.push(&item);
    }
    let exploration = object(&[
        ("navigations", shared.navigations.clone().into()),
        ("candidates", shared.candidates.clone().into()),
        ("bounded", navigation::MAX_NAVIGATIONS.into()),
        ("renderAttempts", shared.render_attempts.clone().into()),
    ])?;
    let result = object(&[
        ("captures", captures.into()),
        ("invocations", shared.invocations.clone().into()),
        ("moduleErrors", shared.module_errors.clone().into()),
        ("unsupportedGenerators", shared.unsupported.clone().into()),
        ("exploration", exploration),
    ])?;
    set(&shared.probe, "result", &result)?;
    set(&shared.probe, "status", &"ok".into())
}

#[wasm_bindgen(js_name=finishProbe)]
pub async fn finish_probe() -> Result<(), JsValue> {
    if let Err(error) = lazy::resolve().await.and_then(|()| publish()) {
        let shared = state();
        set(&shared.probe, "status", &"error".into())?;
        set(&shared.probe, "error", &error_message(&error).into())?;
    }
    Ok(())
}

#[wasm_bindgen]
pub fn install() -> Result<(), JsValue> {
    let shared = state();
    set(&shared.probe, "status", &"running".into())?;
    let drive = Closure::<dyn Fn() -> Output>::own(navigation::drive);
    let finish = Closure::<dyn Fn() -> Result<(), JsValue>>::own(publish);
    for (name, hook) in [
        ("__duiProbeInternalDrive", drive.into_js_value()),
        ("__duiProbeInternalFinalize", finish.into_js_value()),
    ] {
        let desc = object(&[("value", hook)])?;
        let constructor = get(&js_sys::global(), "Object")?;
        call(
            &constructor,
            "defineProperty",
            &[shared.probe.clone().into(), name.into(), desc],
        )?;
    }
    set(&js_sys::global(), "__duiRouteProbe", &shared.probe)
}
