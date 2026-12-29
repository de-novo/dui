//! Both Vite builds use one Node host. Preserve project module and plugin identity.
use crate::{Output, bundle::bundle, call, compare_labels, error_message, get, object};
use js_sys::{Array, JSON, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[cfg(feature = "checks")]
pub(crate) mod checks;

struct Host {
    modules: JsValue,
    scratch: JsValue,
    scanner: JsValue,
    args: Array,
}

impl Host {
    fn new(modules: JsValue, scanner: JsValue, args: Array) -> Result<Self, JsValue> {
        // Project code can change Node's working directory while Vite builds.
        let scratch = call(&modules, "resolve", &[])?;
        Ok(Self {
            scratch,
            modules,
            scanner,
            args,
        })
    }

    fn read(&self, path: &str) -> Output {
        let source = call(&self.modules, "join", &[self.scratch.clone(), path.into()])?;
        let contents = call(&self.modules, "readFileSync", &[source, "utf8".into()])?;
        JSON::parse(&contents.as_string().ok_or("probe data must be UTF-8")?)
    }

    fn scan(&self, command: &str, value: JsValue) -> Result<(), JsValue> {
        let input = JSON::stringify(&object(&[("op", command.into()), ("data", value)])?)?;
        let streams = Array::of3(&"pipe".into(), &"ignore".into(), &"inherit".into());
        let options = object(&[
            ("cwd", self.scratch.clone()),
            ("input", input.into()),
            ("stdio", streams.into()),
        ])?;
        call(
            &self.modules,
            "execFileSync",
            &[self.scanner.clone(), self.args.clone().into(), options],
        )?;
        Ok(())
    }

    fn prepare(&self, project: &JsValue, plan: &JsValue) -> Output {
        let file = call(
            &self.modules,
            "join",
            &[project.clone(), "package.json".into()],
        )?;
        let require = call(&self.modules, "createRequire", &[file])?;
        let router = get(plan, "router")?;
        let resolve = |key: &str| -> Output {
            let name = get(&router, key)?;
            Ok(if name.is_falsy() {
                JsValue::NULL
            } else {
                // An absent optional package has no alias. Vite reports any
                // unresolved application import at the actual build boundary.
                call(&require, "resolve", &[name]).unwrap_or(JsValue::NULL)
            })
        };
        let paths = object(&[
            ("router", resolve("primaryPackage")?),
            ("react", resolve("runtimePackage")?),
            ("client", resolve("domClientPackage")?),
        ])?;
        self.scan("bindings", paths)?;
        self.read("bindings.json")
    }

    async fn vite(&self, project: &JsValue) -> Output {
        let entry = call(&self.modules, "resolveViteEntry", std::slice::from_ref(project))
            .map_err(|e| {
                let detail = error_message(&e);
                JsValue::from_str(&format!(
                    "the project does not expose a supported build tool through its installed dependencies (vite: {detail})"
                ))
            })?;
        let url = call(&self.modules, "pathToFileURL", &[entry])?;
        let module = call(&self.modules, "importModule", &[get(&url, "href")?])?;
        JsFuture::from(Promise::resolve(&module)).await
    }

    fn register(&self, source_root: JsValue) -> Result<(), JsValue> {
        self.scan("discover", source_root)?;
        let labels = self.read("labels.json")?.dyn_into::<Array>()?;
        let mut fields = Vec::with_capacity(labels.length() as usize);
        for (i, label) in labels.iter().enumerate() {
            fields.push((i, label.as_string().ok_or("invalid registration label")?));
        }
        fields.sort_by(|a, b| compare_labels(&a.1, &b.1));
        let order: Array = fields
            .into_iter()
            .map(|(index, _)| JsValue::from(index as u32))
            .collect();
        self.scan("register", order.into())
    }
}

async fn run(modules: JsValue, process: &JsValue) -> Result<(), JsValue> {
    let argv = get(process, "argv")?.dyn_into::<Array>()?;
    let project = call(&modules, "resolve", &[argv.get(2)])?;
    let source_root = JSON::parse(&argv.get(3).as_string().ok_or("missing source root")?)?;
    let host = Host::new(modules, argv.get(4), argv.slice(5, argv.length()))?;
    let plan = host.read("probe-config.json")?;
    let paths = host.prepare(&project, &plan)?;
    let vite = host.vite(&project).await?;
    let discovery = call(
        &host.modules,
        "join",
        &[host.scratch.clone(), "discovery".into()],
    )?;
    bundle(&vite, &plan, &paths, &project, &discovery).await?;
    host.register(source_root)?;
    let out = get(&get(&get(&plan, "vite")?, "build")?, "outDir")?;
    bundle(&vite, &plan, &paths, &project, &out).await?;
    call(
        &get(process, "stdout")?,
        "write",
        &["\n\x1edui:route-probe:completed\n".into()],
    )?;
    Ok(())
}

#[wasm_bindgen(js_name=buildProbe)]
pub async fn build_probe(modules: JsValue, process: JsValue) -> Result<(), JsValue> {
    if let Err(error) = run(modules.clone(), &process).await {
        let reason = get(&error, "message")
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| error_message(&error));
        // Waiting for the event loop here can hide the build failure when a
        // plugin has left a timer running. Write the diagnostic before exit.
        let _ = call(
            &modules,
            "writeFileSync",
            &[2.into(), format!("{reason}\n").into()],
        );
        call(&process, "exit", &[1.into()])?;
    }
    Ok(())
}
