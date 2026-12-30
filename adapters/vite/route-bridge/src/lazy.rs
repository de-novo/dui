//! Discover live loaders in route order and give each its own execution budget.
use crate::{call, error_message, get, is_element, object, optional, state};
use js_sys::{Array, Function, Object, Promise, Set};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};

fn collect(value: &JsValue, found: &Set, seen: &Set, depth: u8) -> Result<(), JsValue> {
    if depth > 40 || !value.is_object() || seen.has(value) {
        return Ok(());
    }
    seen.add(value);
    let lazy = get(value, "lazy")?;
    if lazy.is_function() {
        found.add(&lazy);
    }
    if is_element(value) {
        let kind = get(value, "type")?;
        let loader = state().lazy_loaders.get(kind.unchecked_ref::<Object>());
        if loader.is_truthy() {
            found.add(&loader);
        }
        collect(
            &optional(&get(value, "props")?, "children")?,
            found,
            seen,
            depth + 1,
        )?;
    }
    let children = if Array::is_array(value) {
        value.clone()
    } else {
        let element = get(value, "element")?;
        if is_element(&element) {
            collect(&element, found, seen, depth + 1)?;
        }
        get(value, "children")?
    };
    if Array::is_array(&children) {
        crate::records::visit_array(&children, |child| collect(&child, found, seen, depth + 1))?;
    }
    // Only ancestors are cycles. A sibling may reach this object at a shallower depth.
    seen.delete(value);
    Ok(())
}

fn race(loader: Function, expired: &JsValue) -> Result<Promise, JsValue> {
    // Keep the zero-argument call inside the promise reaction so throws reject it.
    let invoke = Closure::once_into_js(move || loader.call0(&JsValue::UNDEFINED));
    let pending = call(&Promise::resolve(&JsValue::UNDEFINED), "then", &[invoke])?;
    let timer = Promise::new(&mut |resolve, reject| {
        let callback = resolve.bind1(&JsValue::UNDEFINED, expired);
        if let Err(error) = call(
            &js_sys::global(),
            "setTimeout",
            &[callback.into(), 2000.into()],
        ) {
            let _ = reject.call1(&JsValue::UNDEFINED, &error);
        }
    });
    Ok(Promise::race(&Array::of2(&pending, &timer)))
}

/// The loaders of the captured routes that nobody has called yet, in route order.
fn missing() -> Result<Array, JsValue> {
    let found = Set::new(&JsValue::UNDEFINED);
    for capture in state().captures.iter() {
        collect(
            &get(&capture, "routes")?,
            &found,
            &Set::new(&JsValue::UNDEFINED),
            0,
        )?;
    }
    let missing = Array::new();
    for loader in Array::from(&found).iter() {
        if !state().lazy_results.has(loader.unchecked_ref::<Object>()) {
            missing.push(&loader);
        }
    }
    Ok(missing)
}

/// Calls the loaders of routes that came after the first look, as those that a router component
/// renders. The answer is whether there were any. Their results are there when the host has
/// finished its tasks.
pub(crate) fn begin() -> Result<bool, JsValue> {
    let missing = missing()?;
    if missing.length() == 0 {
        return Ok(false);
    }
    // A loader whose call breaks has this answer, and nobody calls it again.
    let unsettled = failed("lazy loader did not settle within the execution budget".into())?;
    for loader in missing.iter() {
        state()
            .lazy_results
            .set(loader.unchecked_ref::<Object>(), &unsettled);
    }
    drop(future_to_promise(async move {
        load(missing).await?;
        Ok(JsValue::UNDEFINED)
    }));
    Ok(true)
}

pub(crate) async fn resolve() -> Result<(), JsValue> {
    load(missing()?).await
}

fn failed(error: JsValue) -> Result<JsValue, JsValue> {
    object(&[("status", "error".into()), ("error", error)])
}

async fn load(loaders: Array) -> Result<(), JsValue> {
    let jobs = Array::new();
    for loader in loaders.iter() {
        // Schedule every race before awaiting any loader. The private token cannot
        // collide with a loader returning undefined, null, or its own object.
        let expired: JsValue = Object::new().into();
        let pending = race(loader.clone().unchecked_into(), &expired);
        jobs.push(&future_to_promise(async move {
            let outcome = match pending {
                Ok(promise) => JsFuture::from(promise).await,
                Err(error) => Err(error),
            };
            let result = match outcome {
                Ok(value) if value == expired => {
                    failed("lazy loader did not settle within the execution budget".into())
                }
                Ok(value) => object(&[("status", "ok".into()), ("value", value)]),
                Err(error) => failed(error_message(&error).into()),
            }?;
            state()
                .lazy_results
                .set(loader.unchecked_ref::<Object>(), &result);
            Ok(JsValue::UNDEFINED)
        }));
    }
    JsFuture::from(Promise::all(&jobs)).await?;
    Ok(())
}
