use crate::{call, get, host::writes, optional, set};
use js_sys::{Array, JSON, Object, Promise, Reflect, RegExp};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};

/// The steps after the module graph is complete. What they write belongs to the application's own
/// output, which the probe has no use for, and they can expect files that only that output has.
const OUTPUT_HOOKS: [&str; 3] = ["generateBundle", "writeBundle", "closeBundle"];

/// The plugins in a list of the project, which can hold promises and more lists.
async fn flattened(plugins: JsValue) -> Result<Vec<JsValue>, JsValue> {
    let mut waiting = vec![plugins];
    let mut found = Vec::new();
    while let Some(next) = waiting.pop() {
        let next = JsFuture::from(Promise::resolve(&next)).await?;
        if let Some(list) = next.dyn_ref::<Array>() {
            waiting.extend(list.iter());
        } else if next.is_object() {
            found.push(next);
        }
    }
    Ok(found)
}

/// Leaves out the output steps of the project's own plugins. The build tool adds its own only
/// after this hook.
async fn leave_out_output_steps(config: JsValue) -> Result<(), JsValue> {
    let mut lists = vec![get(&config, "plugins")?];
    let build = optional(&config, "build")?;
    for name in ["rollupOptions", "rolldownOptions"] {
        let options = optional(&build, name)?;
        lists.push(optional(&options, "plugins")?);
        lists.push(optional(&optional(&options, "output")?, "plugins")?);
    }
    for list in lists {
        for plugin in flattened(list).await? {
            for hook in OUTPUT_HOOKS {
                // A class can hold the hook on its prototype.
                if get(&plugin, hook)?.is_truthy() {
                    set(&plugin, hook, &JsValue::UNDEFINED)?;
                }
            }
        }
    }
    Ok(())
}

fn facade_plugin(files: Object) -> Result<Object, JsValue> {
    let plugin = Object::new();
    set(&plugin, "name", &"dui-route-probe-facades".into())?;
    set(&plugin, "enforce", &"pre".into())?;

    let config = Closure::<dyn Fn(JsValue) -> Promise>::own(|config: JsValue| {
        future_to_promise(async move {
            leave_out_output_steps(config).await?;
            Ok(JsValue::UNDEFINED)
        })
    })
    .into_js_value();
    set(&plugin, "config", &config)?;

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
