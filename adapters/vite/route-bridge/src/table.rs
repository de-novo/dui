//! Write down the route table that a framework built. Only code in the same JavaScript engine can
//! hold the functions and lazy modules of a table. Every decision about them is in
//! `crates/dui/src/route_inventory`.
use crate::{
    Output, call, error_message, get, js_string, object,
    records::{array_length, source, visit_array},
    set,
};
use js_sys::{Array, Function, JSON, Promise, Reflect, RegExp, Set, TypeError};
use std::{future::Future, pin::Pin};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

const MAX_DEPTH: usize = 24;

fn text(value: JsValue) -> JsValue {
    if value.is_string() {
        value
    } else {
        JsValue::UNDEFINED
    }
}

/// A field of a value that need not be an object.
fn field(value: &JsValue, key: &str) -> Output {
    if value.is_object() || value.is_function() {
        get(value, key)
    } else {
        Ok(JsValue::UNDEFINED)
    }
}

fn either(value: JsValue, other: impl FnOnce() -> Output) -> Output {
    if value.is_null_or_undefined() {
        other()
    } else {
        Ok(value)
    }
}

fn written(value: &JsValue) -> Output {
    if value.is_function() {
        source(value)
    } else {
        Ok(JsValue::UNDEFINED)
    }
}

async fn settled(value: JsValue) -> Output {
    JsFuture::from(Promise::resolve(&value)).await
}

/// The children that a lazy module brings.
async fn loaded(route: &JsValue) -> Output {
    let module = settled(call(route, "loadChildren", &[])?).await?;
    if Array::is_array(&module) {
        return Ok(module);
    }
    if module.is_null_or_undefined() {
        let kind = if module.is_null() {
            "null"
        } else {
            "undefined"
        };
        let reason = format!("Cannot read properties of {kind} (reading 'routes')");
        return Err(TypeError::new(&reason).into());
    }
    either(field(&module, "routes")?, || field(&module, "default"))
}

/// One route. A lazy module runs only where a screen can follow.
async fn route(route: JsValue, redirect_key: Option<String>, depth: usize) -> Output {
    let given = text(get(&route, "path")?);
    let matched = get(&route, "matcher")?.is_function();
    let has_star = given.as_string().is_some_and(|path| path.contains('*'));
    let row = object(&[("path", given), ("matched", matched.into())])?;
    let redirect = match &redirect_key {
        Some(key) => get(&route, key)?,
        None => JsValue::UNDEFINED,
    };
    let has_redirect = !redirect.is_null_or_undefined();
    if has_redirect {
        let kind = redirect.js_typeof();
        let redirect = object(&[("to", text(redirect)), ("type", kind)])?;
        set(&row, "redirect", &redirect)?;
    }
    if matched || has_star || has_redirect {
        return Ok(row);
    }
    let is_index = get(&route, "index")? == JsValue::TRUE;
    set(&row, "index", &is_index.into())?;
    set(&row, "component", &written(&get(&route, "loadComponent")?)?)?;
    let lazy = written(&get(&route, "loadChildren")?)?;
    set(&row, "lazy", &lazy)?;
    let mut children = get(&route, "children")?;
    if lazy.is_truthy() {
        children = match loaded(&route).await {
            Ok(children) => children,
            Err(error) => {
                set(&row, "error", &js_string(&error)?.into())?;
                JsValue::UNDEFINED
            }
        };
    }
    if Array::is_array(&children) {
        let children = routes(children, redirect_key, depth + 1).await?;
        set(&row, "children", &children)?;
    }
    Ok(row)
}

/// The routes of a router configuration.
fn routes(
    list: JsValue,
    redirect_key: Option<String>,
    depth: usize,
) -> Pin<Box<dyn Future<Output = Output>>> {
    Box::pin(async move {
        let rows = Array::new();
        let mut index = 0;
        while index < array_length(&list)? {
            let item = Reflect::get(&list, &index.into())?;
            index += 1;
            let row = if depth > MAX_DEPTH || !item.is_object() {
                JsValue::NULL
            } else {
                route(item, redirect_key.clone(), depth).await?
            };
            rows.push(&row);
        }
        Ok(rows.into())
    })
}

fn page(route: &JsValue) -> Output {
    let page = get(route, "page")?;
    let pattern = get(route, "pattern")?;
    let mut row = vec![
        ("id", js_string(&get(route, "id")?)?.into()),
        ("leaf", field(&page, "leaf")?),
        ("layouts", field(&page, "layouts")?),
    ];
    if pattern.is_instance_of::<RegExp>() {
        let matcher = object(&[
            ("regex", get(&pattern, "source")?),
            ("flags", get(&pattern, "flags")?),
            (
                "params",
                either(get(route, "params")?, || Ok(JsValue::NULL))?,
            ),
        ])?;
        row.push(("matcher", matcher));
    }
    object(&row)
}

fn manifest(value: &JsValue) -> Output {
    let client = field(value, "client")?;
    let client = object(&[
        ("start", text(field(&client, "start")?)),
        ("app", text(field(&client, "app")?)),
    ])?;
    let given = field(value, "routes")?;
    let mut routes = JsValue::UNDEFINED;
    if Array::is_array(&given) {
        let pages = Array::new();
        visit_array(&given, |route| {
            if field(&route, "page")?.is_truthy() {
                pages.push(&page(&route)?);
            }
            Ok(())
        })?;
        routes = pages.into();
    }
    object(&[("client", client), ("routes", routes)])
}

async fn read(evidence: &JsValue, module: JsValue, import: &Function) -> Output {
    let declared = either(get(&module, "routes")?, || get(&module, "default"))?;
    let built = get(&module, "manifest")?;
    let published = field(&built, "prerendered_routes")?;
    let published = published
        .dyn_into::<Set>()
        .ok()
        .filter(|set| set.size() > 0);
    let full = get(evidence, "full")?;
    let mut whole = JsValue::UNDEFINED;
    if published.is_some()
        && full.is_truthy()
        && let Ok(module) = opened(import, &full).await
    {
        whole = manifest(&get(&module, "manifest")?)?;
    }
    let dictionary = get(&module, "dictionary")?;
    let dictionary = if dictionary.is_object() {
        // The binding of `Object.entries` lets an error of a getter past Rust.
        call(&get(&js_sys::global(), "Object")?, "entries", &[dictionary])?
    } else {
        JsValue::UNDEFINED
    };
    let declared = if Array::is_array(&declared) {
        let redirect_key = get(evidence, "redirectKey")?.as_string();
        routes(declared, redirect_key, 0).await?
    } else {
        JsValue::UNDEFINED
    };
    let prerendered = published.map(|paths| {
        let paths = Array::from(&paths);
        let paths = paths.iter().filter(JsValue::is_string);
        JsValue::from(paths.collect::<Array>())
    });
    let built = if built.is_truthy() {
        manifest(&built)?
    } else {
        JsValue::UNDEFINED
    };
    object(&[
        ("routes", declared),
        ("manifest", built),
        ("prerendered", prerendered.unwrap_or(JsValue::UNDEFINED)),
        ("full", whole),
        ("dictionary", dictionary),
    ])
}

async fn opened(import: &Function, module: &JsValue) -> Output {
    settled(import.call1(&JsValue::UNDEFINED, module)?).await
}

async fn observed(evidence: &JsValue, probe: &JsValue, import: &Function) -> Result<(), JsValue> {
    let errors = get(probe, "setupErrors")?.dyn_into::<Array>()?;
    for setup in Array::from(&get(evidence, "setup")?).iter() {
        if let Err(error) = opened(import, &get(&setup, "module")?).await {
            errors.push(&object(&[
                ("specifier", get(&setup, "specifier")?),
                ("error", error_message(&error).into()),
            ])?);
        }
    }
    let module = opened(import, &get(evidence, "target")?).await?;
    // The worker shortens long lists in a value, but not a text.
    let result = JSON::stringify(&read(evidence, module, import).await?)?;
    set(probe, "result", &result)?;
    set(probe, "status", &"ok".into())
}

/// Reads what `evidence` names and keeps the answer in the global `name`.
#[wasm_bindgen(js_name=observeTable)]
pub async fn observe(evidence: JsValue, name: String, import: Function) -> Result<(), JsValue> {
    let probe = object(&[
        ("status", "running".into()),
        ("setupErrors", Array::new().into()),
    ])?;
    Reflect::set(&js_sys::global(), &name.into(), &probe)?;
    if let Err(error) = observed(&evidence, &probe, &import).await {
        set(&probe, "status", &"error".into())?;
        set(&probe, "error", &error_message(&error).into())?;
    }
    Ok(())
}
