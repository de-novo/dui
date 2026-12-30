use crate::{call, get, host::writes, set};
use js_sys::{Array, JSON, Object, Promise, Reflect, RegExp};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

fn facade_plugin(files: Object) -> Result<Object, JsValue> {
    let plugin = Object::new();
    set(&plugin, "name", &"dui-route-probe-facades".into())?;
    set(&plugin, "enforce", &"pre".into())?;

    // Vite may retain its hooks after the build settles. Let JS own their lifetimes.
    let resolve_id = Closure::<dyn Fn(JsValue, JsValue) -> Result<JsValue, JsValue>>::own(
        move |id: JsValue, importer: JsValue| {
            let Some(name) = id.as_string() else {
                return Ok(JsValue::NULL);
            };
            if !Object::has_own(&files, &id) {
                let found = writes::find(&name, importer.as_string().as_deref())?;
                return Ok(found.map_or(JsValue::NULL, JsValue::from));
            }
            let file = Reflect::get(&files, &id)?;
            if file.is_falsy() {
                return Ok(JsValue::NULL);
            }
            let resolved = Object::new();
            set(&resolved, "id", &file)?;
            set(&resolved, "moduleSideEffects", &JsValue::TRUE)?;
            Ok(resolved.into())
        },
    )
    .into_js_value();
    set(&plugin, "resolveId", &resolve_id)?;
    let load = Closure::<dyn Fn(String) -> Result<JsValue, JsValue>>::own(|id: String| {
        Ok(writes::source(&id)?.map_or(JsValue::NULL, JsValue::from))
    })
    .into_js_value();
    set(&plugin, "load", &load)?;
    Ok(plugin)
}

fn resolve_options(paths: &JsValue) -> Result<Object, JsValue> {
    let aliases = Array::new();
    for spec in get(paths, "aliases")?.dyn_into::<Array>()?.iter() {
        let pattern = get(&spec, "pattern")?
            .as_string()
            .ok_or("expected a facade alias pattern")?;
        let alias = Object::new();
        set(&alias, "find", &RegExp::new(&pattern, ""))?;
        set(&alias, "replacement", &get(&spec, "replacement")?)?;
        aliases.push(&alias);
    }
    let resolve = Object::new();
    set(&resolve, "alias", &aliases)?;
    Ok(resolve)
}

pub(super) async fn bundle(
    vite: &JsValue,
    plan: &JsValue,
    paths: &JsValue,
    project: &JsValue,
) -> Result<(), JsValue> {
    // The plan comes from JSON. Isolate nested arrays and objects as well as
    // the top-level options before installing this pass's live callbacks.
    let serialized = JSON::stringify(&get(plan, "vite")?)?;
    let config = JSON::parse(&serialized.as_string().ok_or("missing Vite options")?)?;
    let build = get(&config, "build")?;
    let lib = get(&build, "lib")?;
    let file_name = Closure::<dyn Fn() -> JsValue>::own(|| "probe-entry.js".into()).into_js_value();
    set(&lib, "fileName", &file_name)?;

    let plugin = facade_plugin(get(paths, "files")?.dyn_into::<Object>()?)?;
    set(&config, "root", project)?;
    set(&config, "plugins", &Array::of1(&plugin))?;
    let resolve = resolve_options(paths)?;
    set(&config, "resolve", &resolve)?;

    let result = call(vite, "build", &[config])?;
    JsFuture::from(Promise::resolve(&result)).await?;
    Ok(())
}
