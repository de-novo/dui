//! These checks run in separate Node processes with a disposable working directory.
use super::{Host, build_probe};
use crate::{Output, call, get, object};
use js_sys::{Array, Function};
use wasm_bindgen::prelude::*;

fn builtin(process: &JsValue, module: &str) -> Output {
    call(process, "getBuiltinModule", &[module.into()])
}

pub(crate) fn changed_directory() -> Result<(), JsValue> {
    let process = get(&js_sys::global(), "process")?;
    let path = builtin(&process, "path")?;
    let fs = builtin(&process, "fs")?;
    let child = builtin(&process, "child_process")?;
    let modules = object(&[
        ("join", get(&path, "join")?),
        ("scratch", call(&process, "cwd", &[])?),
        ("readFileSync", get(&fs, "readFileSync")?),
        ("execFileSync", get(&child, "execFileSync")?),
    ])?;
    // Both run.js and package.json exist only beside the original entry.
    let args = Array::of2(&"--check".into(), &"run.js".into());
    let host = Host::new(modules, get(&process, "execPath")?, args)?;
    call(&fs, "mkdirSync", &["elsewhere".into()])?;
    call(&process, "chdir", &["elsewhere".into()])?;
    host.scan("discover", ".".into())?;
    let response = host.read("package.json")?;
    if get(&response, "type")? != "module" {
        return Err("scanner read from the changed working directory".into());
    }
    Ok(())
}

pub(crate) async fn failed_build() -> Result<(), JsValue> {
    let global = js_sys::global();
    let process = get(&global, "process")?;
    let fs = builtin(&process, "fs")?;
    let exit = get(&process, "exit")?.dyn_into::<Function>()?;
    // A pending plugin timer must not mask the original failure. If the host
    // only sets exitCode, the timer fires and the parent sees a different code.
    let timer = exit.bind1(&process, &93.into());
    call(&global, "setTimeout", &[timer.into(), 3000.into()])?;
    let fail =
        Closure::<dyn Fn() -> Output>::new(|| Err(js_sys::Error::new("fixture failure").into()));
    let modules = object(&[
        ("resolve", fail.as_ref().clone()),
        ("writeFileSync", get(&fs, "writeFileSync")?),
    ])?;
    build_probe(modules, process).await?;
    Err("expected a failed build to terminate the host".into())
}

pub(crate) async fn same_output() -> Result<(), JsValue> {
    let plan = js_sys::JSON::parse(
        r#"{"vite":{"build":{"lib":{"formats":["es"]},"rollupOptions":{"external":[]},"outDir":"/scratch/artifact","emptyOutDir":true}}}"#,
    )?;
    let paths = js_sys::JSON::parse(r#"{"aliases":[],"files":{}}"#)?;
    let project = JsValue::from_str("/project");
    let seen = Array::new();
    let record = seen.clone();
    let observe = Closure::<dyn Fn(JsValue) -> Output>::new(move |config: JsValue| {
        let options = get(&config, "build")?;
        record.push(&get(&options, "outDir")?);
        // Vite plugins can both inspect and mutate the first call's options.
        let external = get(&get(&options, "rollupOptions")?, "external")?.dyn_into::<Array>()?;
        let formats = get(&get(&options, "lib")?, "formats")?.dyn_into::<Array>()?;
        if external.length() != 0 || formats.length() != 1 || formats.get(0) != "es" {
            return Err("plugin mutated the next build’s nested options".into());
        }
        external.push(&"plugin".into());
        formats.push(&"cjs".into());
        crate::set(&options, "outDir", &"/plugin".into())?;
        Ok(JsValue::UNDEFINED)
    });
    let vite = object(&[("build", observe.as_ref().clone())])?;
    let bind = object(&[("bindHook", js_sys::Function::new_no_args("").into())])?;
    let conversions = super::Conversions::new(&bind)?;
    for _ in 0..2 {
        super::bundle(&vite, &plan, &paths, &project, &conversions).await?;
    }
    if seen.length() != 2 || seen.get(0) != "/scratch/artifact" || seen.get(1) != seen.get(0) {
        return Err("build output directory changed between passes".into());
    }
    Ok(())
}
