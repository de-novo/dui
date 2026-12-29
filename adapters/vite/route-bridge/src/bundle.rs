use crate::{call, get, set};
use js_sys::{Array, Object, Promise, Reflect, RegExp};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

fn copy_options(source: JsValue) -> Result<Object, JsValue> {
    Ok(Object::assign(
        &Object::new(),
        &source.dyn_into::<Object>()?,
    ))
}

fn facade_plugin(files: Object) -> Result<Object, JsValue> {
    let plugin = Object::new();
    set(&plugin, "name", &"dui-route-probe-facades".into())?;
    set(&plugin, "enforce", &"pre".into())?;

    // Vite may retain its hooks after the build settles. Let JS own their lifetimes.
    let resolve_id =
        Closure::<dyn Fn(JsValue) -> Result<JsValue, JsValue>>::own(move |id: JsValue| {
            if !id.is_string() || !Object::has_own(&files, &id) {
                return Ok(JsValue::NULL);
            }
            let file = Reflect::get(&files, &id)?;
            if file.is_falsy() {
                return Ok(JsValue::NULL);
            }
            let resolved = Object::new();
            set(&resolved, "id", &file)?;
            set(&resolved, "moduleSideEffects", &JsValue::TRUE)?;
            Ok(resolved.into())
        })
        .into_js_value();
    set(&plugin, "resolveId", &resolve_id)?;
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
    out_dir: &JsValue,
) -> Result<(), JsValue> {
    let config = copy_options(get(plan, "vite")?)?;
    let build = copy_options(get(&config, "build")?)?;
    let lib = copy_options(get(&build, "lib")?)?;
    let file_name = Closure::<dyn Fn() -> JsValue>::own(|| "probe-entry.js".into()).into_js_value();
    set(&lib, "fileName", &file_name)?;
    set(&build, "lib", &lib)?;
    set(&build, "outDir", out_dir)?;

    let plugin = facade_plugin(get(paths, "files")?.dyn_into::<Object>()?)?;
    set(&config, "root", project)?;
    set(&config, "plugins", &Array::of1(&plugin))?;
    let resolve = resolve_options(paths)?;
    set(&config, "resolve", &resolve)?;
    set(&config, "build", &build)?;

    let result = call(vite, "build", &[config.into()])?;
    JsFuture::from(Promise::resolve(&result)).await?;
    Ok(())
}
