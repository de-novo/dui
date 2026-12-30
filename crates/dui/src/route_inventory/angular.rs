//! Bundles the router configuration of an Angular project and reads the routes it declares.

use super::navigation::normalize;
use super::probe::{Build, Observation, Output, bundle, execution_failed, failed};
use super::writer::{Screen, Writer, route_name};
use crate::declared_shell::{
    BuildConfigSpec, effective_build_options, find_package_dir, json_at_path, normalize_lexical,
    stack_build_configs,
};
use crate::stacks::{RouteInventorySpec, RouteRecordSpec};
use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The browserless runtime loads modules of this kind.
const TARGET: [(&str, &str); 3] = [
    ("format", "esm"),
    ("platform", "browser"),
    ("target", "es2022"),
];
const MAX_DEPTH: usize = 24;

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
/// A path inside the project, relative to it.
fn inside(app: &Path, path: &Path) -> Option<String> {
    let path = normalize_lexical(path);
    let path = path.strip_prefix(normalize_lexical(app)).ok()?;
    Some(slashes(path)).filter(|path| !path.is_empty())
}
fn source_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if name.starts_with('.') || name.contains("node_modules") {
            continue;
        }
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            source_files(&path, found);
        } else if name.ends_with(".ts")
            && ![".spec.ts", ".test.ts"]
                .iter()
                .any(|end| name.ends_with(end))
        {
            found.push(path);
        }
    }
}

/// The module that the project gives to its router, else a usual place for one.
fn routes_entry(app: &Path, spec: &RouteInventorySpec) -> Option<String> {
    let mut files = Vec::new();
    source_files(&app.join(&spec.source_dir), &mut files);
    let mut files: Vec<_> = files.iter().filter_map(|path| inside(app, path)).collect();
    files.sort_by_cached_key(|file| file.encode_utf16().collect::<Vec<_>>());
    let given = files.iter().find_map(|file| {
        let text = String::from_utf8_lossy(&fs::read(app.join(file)).ok()?).into_owned();
        spec.provider_calls.iter().find_map(|call| {
            let call = regex::escape(call);
            let call = Regex::new(&format!(r"{call}\s*\(\s*([A-Za-z_$][A-Za-z0-9_$]*)")).ok()?;
            let name = regex::escape(&call.captures(&text)?[1]);
            let import = format!(
                r#"import\s*\{{[^}}]*(?-u:\b){name}(?-u:\b)[^}}]*\}}\s*from\s*["']([^"']+)["']"#
            );
            let import = Regex::new(&import).ok()?.captures(&text)?[1].to_owned();
            let base = Path::new(file).parent()?.join(&import);
            let ends = ["", ".ts", ".tsx", "/index.ts", "/index.tsx"];
            ends.iter().find_map(|end| {
                let path = app.join(format!("{}{end}", base.display()));
                let found = import.starts_with('.') && path.is_file();
                found.then(|| inside(app, &path)).flatten()
            })
        })
    });
    let usual = spec.entry_candidates.iter();
    given.or_else(|| {
        usual
            .into_iter()
            .find(|file| app.join(file).exists())
            .cloned()
    })
}

fn build_target<'a>(
    entry: &'a Map<String, Value>,
    spec: &BuildConfigSpec,
) -> Option<&'a Map<String, Value>> {
    let mut paths = spec.build_target_paths.iter();
    paths.find_map(|path| json_at_path(entry, path)?.as_object())
}

fn setup_specifiers(target: &Map<String, Value>, spec: &BuildConfigSpec) -> Vec<String> {
    let options = effective_build_options(target, spec);
    let declared = json_at_path(&options, &spec.setup_modules_path);
    let one = declared.filter(|value| value.is_string()).into_iter();
    let many = declared.and_then(Value::as_array).into_iter().flatten();
    let mut names = Vec::new();
    for name in one.chain(many).filter_map(Value::as_str).map(str::trim) {
        if !name.is_empty() && !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// The modules that the build loads before the application, from the project that it builds by
/// default.
fn declared_setup(app: &Path) -> Vec<String> {
    let text = |entry: &Map<String, Value>, path: &str| {
        json_at_path(entry, path)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    for spec in stack_build_configs() {
        if spec.setup_modules_path.is_empty() {
            continue;
        }
        for file in &spec.files {
            let config = fs::read(app.join(file)).ok();
            let config = config.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            let Some(config) = config.as_ref().and_then(Value::as_object) else {
                continue;
            };
            let projects = json_at_path(config, &spec.projects_path).and_then(Value::as_object);
            let Some(projects) = projects else {
                if let Some(target) = build_target(config, spec) {
                    return setup_specifiers(target, spec);
                }
                continue;
            };
            let default = text(config, &spec.default_project_path);
            let candidates = projects.iter().filter_map(|(name, entry)| {
                let entry = entry.as_object()?;
                let kind = text(entry, &spec.project_type_path).unwrap_or_default();
                if spec.excluded_project_types.contains(&kind) {
                    return None;
                }
                let target = build_target(entry, spec)?;
                let root = text(entry, &spec.project_root_path).unwrap_or_default();
                let is_root = ["", "."].contains(&root.trim());
                Some(((default.as_ref() != Some(name), !is_root, name), target))
            });
            if let Some((_, target)) = candidates.min_by_key(|(rank, _)| *rank) {
                return setup_specifiers(target, spec);
            }
        }
    }
    Vec::new()
}

/// How to bundle one of those modules: a file of the project, or a package that it names.
fn setup_build(app: &Path, artifact: &Path, name: &str, module: &str) -> Build {
    let ends = ["", ".ts", ".tsx", ".js", ".mjs", ".cjs"];
    let mut files = ends.iter().map(|end| app.join(format!("{name}{end}")));
    let file = files.find(|path| inside(app, path).is_some() && path.is_file());
    let mut options = json!({
        "absWorkingDir": app, "bundle": true, "outfile": artifact.join(module), "write": true,
        "sourcemap": false, "minify": false, "treeShaking": false, "logLevel": "silent",
    });
    for (key, value) in TARGET {
        options[key] = json!(value);
    }
    if let Some(file) = file {
        options["entryPoints"] = json!([file]);
    } else {
        let contents = format!("import {};\n", json!(name));
        options["stdin"] = json!({"contents":contents,"resolveDir":app,"loader":"ts"});
    }
    Build {
        options,
        followed: None,
    }
}

/// The mark of a file whose routes are no export of it.
const NG_MODULE: &str = "@NgModule";

pub(super) struct Router {
    /// The source file of the routes and the bundle that it became.
    entry: String,
    module: String,
    /// The source file behind each bundle, as far as one is known.
    outputs: BTreeMap<String, Option<String>>,
    setup_failures: Vec<(String, String)>,
    records: Option<&'static RouteRecordSpec>,
    /// Compiler packages of the stack that the project does not have.
    missing_compilers: Vec<String>,
}

pub(super) fn prepare(
    app: &Path,
    work: &Path,
    artifact: &Path,
    spec: &RouteInventorySpec,
    records: Option<&'static RouteRecordSpec>,
) -> Result<(Value, Router), (u8, Value)> {
    let entry = routes_entry(app, spec).ok_or_else(|| {
        failed("router package is installed, but no route configuration entry was found")
    })?;
    // A polyfill can import a package that needs the compiler, so the compiler comes first.
    let compilers = spec.compiler_packages.iter().cloned();
    let (mut setup, missing_compilers): (Vec<_>, Vec<_>) =
        compilers.partition(|name| find_package_dir(app, name).is_some());
    for name in declared_setup(app) {
        if !setup.contains(&name) {
            setup.push(name);
        }
    }
    let module_of = |index: usize| format!("setup-{index}.js");
    let mut builds: Vec<_> = (setup.iter().enumerate())
        .map(|(index, name)| setup_build(app, artifact, name, &module_of(index)))
        .collect();
    let mut options = json!({
        "absWorkingDir": work, "entryPoints": [app.join(&entry)], "bundle": true,
        "splitting": true, "outdir": artifact, "write": true, "metafile": true,
        "sourcemap": false, "minify": false, "treeShaking": false, "logLevel": "silent",
    });
    for (key, value) in TARGET {
        options[key] = json!(value);
    }
    // A lazy route module runs in the worker. A lazy component stays an import that names it. The
    // route that has the import tells them apart. When a route takes its function from elsewhere,
    // only the text of the module can. The routes of an NgModule are no export of its file.
    let followed = json!({
        "suffixes": ["", ".ts", ".tsx", "/index.ts"],
        "importer": r#"\bloadChildren\b(?:(?!\bload(?:Children|Component)\b)[\s\S])*?\bimport\(\s*["'`]([^"'`]+)["'`]"#,
        "pattern": r"export\s+(?:const|let|var)\s+routes\b|export\s+default\s+routes\b|export\s+default\s*\[",
        "except": NG_MODULE,
    });
    builds.push(Build {
        options,
        followed: Some(followed),
    });
    let mut built = bundle(app, work, &spec.bundler_packages, &builds)?.ok_or_else(|| {
        failed("the project build toolchain does not expose esbuild for route-config execution")
    })?;
    let main = built
        .pop()
        .ok_or_else(|| failed("the bundler gave no answer"))?;
    if let Some(error) = main.error {
        return Err(failed(error));
    }
    let mut setup_failures = Vec::new();
    let mut modules = Vec::new();
    for (index, (name, built)) in setup.into_iter().zip(built).enumerate() {
        match built.error {
            Some(error) => setup_failures.push((name, error)),
            None => {
                let module = format!("./{}", module_of(index));
                modules.push(json!({"specifier":name,"module":module}));
            }
        }
    }
    let bundled = |output: &Output| inside(artifact, &work.join(&output.file));
    let source = |output: &Output| inside(app, &work.join(output.entry_point.as_ref()?));
    let entries = || main.outputs.iter().filter(|out| out.entry_point.is_some());
    let module = entries()
        .find(|output| source(output).as_ref() == Some(&entry))
        .or_else(|| {
            let is_chunk = |file: &str| {
                file.rsplit('/')
                    .next()
                    .unwrap_or(file)
                    .starts_with("chunk-")
            };
            entries().find(|output| !is_chunk(&output.file))
        })
        .and_then(bundled)
        .ok_or_else(|| {
            failed("route configuration build did not emit the configured entry module")
        })?;
    let input = json!({
        "target": format!("./{module}"), "full": null, "setup": modules,
        "redirectKey": records.map(|records| &records.redirect_target_key),
    });
    let outputs = main.outputs.iter();
    let outputs = outputs.filter_map(|output| Some((bundled(output)?, source(output))));
    let router = Router {
        entry,
        module,
        outputs: outputs.collect(),
        setup_failures,
        records,
        missing_compilers,
    };
    Ok((input, router))
}

#[derive(Deserialize)]
struct Observed {
    routes: Option<Vec<Option<Route>>>,
}
/// A route record as the worker saw it. Functions are texts.
#[derive(Deserialize)]
struct Route {
    path: Option<String>,
    matched: bool,
    redirect: Option<Redirect>,
    #[serde(default)]
    index: bool,
    component: Option<String>,
    lazy: Option<String>,
    children: Option<Vec<Option<Route>>>,
    error: Option<String>,
}
#[derive(Deserialize)]
struct Redirect {
    to: Option<String>,
    #[serde(rename = "type")]
    kind: String,
}

/// The module that a route record stands in.
#[derive(Clone)]
struct Module {
    source: String,
    bundle: Option<String>,
}
#[derive(Clone)]
struct Component {
    file: String,
    export: Option<String>,
}

fn joined(parent: &str, child: &str) -> String {
    if child.starts_with('/') {
        normalize(child)
    } else {
        normalize(&format!("{parent}/{child}"))
    }
}
fn has_parameter(route: &str) -> bool {
    route.split('/').any(|part| part.starts_with(':'))
}
/// Whether the address names one page, without a parameter or a wildcard.
fn is_concrete(route: &str) -> bool {
    !route.contains(['*', '#', '?']) && !has_parameter(route)
}
fn import_of(function: &str) -> Option<String> {
    static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"import\(\s*["'`]([^"'`]+)["'`](?s:.*?)\)"#).expect("dynamic import")
    });
    Some(IMPORT.captures(function)?[1].to_owned())
}
/// The export that a lazy import picks: `Name` in `import("./x").then((m) => m.Name)`.
fn member_of(function: &str) -> Option<String> {
    static MEMBER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[A-Za-z_$][A-Za-z0-9_$]*\.([A-Za-z_$][A-Za-z0-9_$]*)").expect("member")
    });
    let then = &function[function.find(".then")?..];
    let body = then.rfind("=>").map_or(then, |at| &then[at + 2..]);
    Some(MEMBER.captures(body)?[1].to_owned())
}
/// A path from the folder of another file. It is `None` above the root.
fn beside(file: &str, import: &str) -> Option<String> {
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut parts = Vec::new();
    for part in folder.split('/').chain(import.split('/')) {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            _ => parts.push(part),
        }
    }
    import.starts_with('.').then(|| parts.join("/"))
}

struct Walk<'a, 'w> {
    app: &'a Path,
    router: &'a Router,
    writer: &'w mut Writer<'a>,
    redirects: Vec<(String, Result<String, String>, String)>,
    skipped: u64,
}
impl Walk<'_, '_> {
    fn source_of(&self, import: &str, module: &Module) -> Option<String> {
        let base = beside(&module.source, import)?;
        let ends = ["", ".ts", ".tsx", "/index.ts", "/index.tsx"];
        let mut files = ends.iter().map(|end| format!("{base}{end}"));
        files.find(|file| {
            let built = ["dist/", "build/", "coverage/", ".angular/"];
            (file.ends_with(".ts") || file.ends_with(".tsx"))
                && !file.contains("node_modules")
                && !built.iter().any(|folder| file.starts_with(folder))
                && self.app.join(file).is_file()
        })
    }
    fn module_of(&self, import: &str, module: &Module) -> Option<Module> {
        if let Some(source) = self.source_of(import, module) {
            let bundle = None;
            return Some(Module { source, bundle });
        }
        let bundle = beside(module.bundle.as_ref()?, import)?;
        let source = self.router.outputs.get(&bundle)?.clone()?;
        let bundle = Some(bundle);
        Some(Module { source, bundle })
    }
    /// Whether a lazy function opens a file that the bundler leaves out for its NgModule.
    fn is_ng_module(&self, lazy: &str, module: &Module) -> bool {
        let source = import_of(lazy).and_then(|import| self.source_of(&import, module));
        let text = source.and_then(|source| std::fs::read_to_string(self.app.join(source)).ok());
        text.is_some_and(|text| text.contains(NG_MODULE))
    }
    fn note(&mut self, code: &str, message: String, module: &Module) {
        let at = self.writer.start_of(&module.source);
        self.writer.diagnostic(code, message, at);
    }
    fn screen(
        &mut self,
        route: &str,
        module: &Module,
        own: Option<&Component>,
        layouts: &[Component],
        reason: &str,
    ) {
        const REASON: &str =
            "Angular component expansion is not implemented; this is route inventory evidence";
        let writer = &mut *self.writer;
        let mut place =
            |part: &Component| writer.component(&part.file, part.export.as_deref(), REASON);
        let own = own.and_then(&mut place);
        let layouts = layouts.iter().filter_map(place).map(|(id, _)| id).collect();
        let name = route_name(route);
        let name = if own.is_some() {
            name
        } else {
            format!("{name} (unresolved)")
        };
        let component = own.unwrap_or_else(|| {
            self.writer
                .unresolved_component(route, &module.source, reason)
        });
        self.writer.screen(Screen {
            route,
            template: has_parameter(route),
            component,
            layouts,
            name,
        });
    }

    /// The routes of a list in the order of the router. The answer holds their addresses.
    fn visit(
        &mut self,
        routes: &[Option<Route>],
        parent: &str,
        module: &Module,
        inherited: &[Component],
        depth: usize,
    ) -> BTreeSet<String> {
        let mut shown = BTreeSet::new();
        if depth > MAX_DEPTH {
            let message = format!("{parent}: lazy route graph exceeds the bounded recursion depth");
            self.note("unresolved-route", message, module);
            self.writer.unresolved += 1;
            return shown;
        }
        for route in routes.iter().flatten() {
            let path = route.path.as_deref().unwrap_or_default();
            let base = joined(parent, path);
            if route.matched || path.contains('*') {
                self.skipped += 1;
                let reason = if route.matched {
                    "function-matched routes cannot be represented as static route templates"
                } else {
                    "wildcard routes are not named screens"
                };
                self.note("unsupported-route", format!("{base}: {reason}"), module);
                continue;
            }
            if let Some(Redirect { to, kind }) = &route.redirect {
                let target = to.as_ref().map(|to| joined(parent, to));
                let shown = target.as_deref().unwrap_or("a runtime-computed target");
                self.note(
                    "redirect-route",
                    format!("{base} redirects to {shown}"),
                    module,
                );
                let target = target.ok_or_else(|| {
                    format!("the declared redirect target is a {kind} evaluated at navigation time")
                });
                self.redirects.push((base, target, module.source.clone()));
                continue;
            }
            let own = route.component.as_ref().and_then(|function| {
                let file = self.module_of(&import_of(function)?, module)?.source;
                let export = member_of(function);
                Some(Component { file, export })
            });
            let mut chain = inherited.to_vec();
            if route.lazy.is_some() || route.children.is_some() {
                chain.extend(own.clone());
            }
            if let Some(children) = &route.children {
                let import = route.lazy.as_deref().and_then(import_of);
                let next = import.and_then(|import| self.module_of(&import, module));
                let next = next.as_ref().unwrap_or(module);
                let below = self.visit(children, &base, next, &chain, depth + 1);
                let is_shown = below.contains(&base);
                shown.extend(below);
                if is_shown || !children.is_empty() {
                    continue;
                }
            } else if let Some(lazy) = &route.lazy {
                let error = route.error.as_deref();
                let error = error.unwrap_or("module did not export a route array");
                let error = self.router.explain(error);
                let reason = if self.is_ng_module(lazy, module) {
                    "the route loads an NgModule, and dui does not read the routes of an NgModule"
                        .to_owned()
                } else {
                    format!("lazy route module could not be executed: {error}")
                };
                self.note("unresolved-route", format!("{base}: {reason}"), module);
                self.screen(&base, module, None, &[], &reason);
                shown.insert(base);
                continue;
            }
            if route.path.is_some() || route.index {
                let reason = "executed route does not expose a provable component";
                self.screen(&base, module, own.as_ref(), inherited, reason);
                shown.insert(base);
            }
        }
        shown
    }
}

impl Router {
    /// The error of a module. If it asks for a compiler that is missing, the package comes first.
    fn explain(&self, error: &str) -> String {
        if self.missing_compilers.is_empty() || !error.to_lowercase().contains("compiler") {
            return error.to_owned();
        }
        let names = self.missing_compilers.join(", ");
        format!("{names} is not installed in the project: {error}")
    }

    pub fn finish(&self, app: &Path, seen: &Observation) -> Result<Value, String> {
        let observed: Observed = seen.result().map_err(|error| self.explain(&error))?;
        let routes = observed.routes.ok_or_else(|| {
            let entry = &self.entry;
            execution_failed(format!("{entry} did not export an executable route array"))
        })?;
        let mut writer = Writer::new(app);
        let entry = writer.start_of(&self.entry);
        let failures = self.setup_failures.iter();
        let failures =
            failures.map(|(name, error)| (name.as_str(), "could not be bundled", error.as_str()));
        let thrown = seen.setup_errors();
        let thrown = thrown.map(|(name, error)| (name, "failed during evaluation", error));
        for (name, what, error) in failures.chain(thrown) {
            let message = format!("{name}: module that loads before the routes {what}: {error}");
            writer.diagnostic("setup-module-unavailable", message, Value::Null);
        }
        let mut walk = Walk {
            app,
            router: self,
            writer: &mut writer,
            redirects: Vec::new(),
            skipped: 0,
        };
        let root = Module {
            source: self.entry.clone(),
            bundle: Some(self.module.clone()),
        };
        walk.visit(&routes, "", &root, &[], 0);
        let (redirects, skipped) = (walk.redirects, walk.skipped);
        if writer.screens.is_empty() {
            let reason = "executed router configuration did not declare any screens";
            return Err(execution_failed(reason));
        }
        let declared = redirects.len();
        self.write_redirects(redirects, &entry, &mut writer);
        let mut discovery = json!({
            "kind": "framework-route-inventory",
            "evidence": self.entry,
            "execution": "confined-browserless-worker",
            "declared": writer.screens.len(),
            "unresolved": writer.unresolved,
            "redirects": declared,
            "unsupported": skipped,
            "limitations": [
                "The route configuration module graph was bundled with the project's installed build dependency and executed in dui's confined browserless worker. Lazy route modules were executed inside that worker; component rendering remains an unresolved placeholder until an Angular language adapter exists.",
                "Parameterized routes are route templates; no parameter values are invented. Declared redirects are redirect edges and wildcard routes are diagnostics; neither is a screen.",
                "Only statically provable internal literal routerLink and anchor declarations are resolved into navigation edges; dynamic, parameterized, relative, and script-only navigation calls remain explicitly unresolved.",
            ],
        });
        if let Some(execution) = &seen.execution {
            discovery["confinedExecution"] = execution.clone();
        }
        Ok(writer.finish("dui-route-inventory-angular", discovery))
    }

    /// A redirect starts at one concrete route that no screen declares too. Any other keeps only
    /// its diagnostic.
    fn write_redirects(
        &self,
        redirects: Vec<(String, Result<String, String>, String)>,
        entry: &Value,
        writer: &mut Writer,
    ) {
        let Some(records) = self.records else {
            return;
        };
        let routes = writer
            .screens
            .iter()
            .filter_map(|row| row["route"].as_str());
        let mut taken: BTreeSet<_> = routes.map(str::to_owned).collect();
        for (from, target, file) in redirects {
            if !is_concrete(&from) || !taken.insert(from.clone()) {
                continue;
            }
            let to = match target {
                Ok(route) if is_concrete(&route) => json!({"kind":"route","route":route}),
                Ok(route) => {
                    let reason = format!(
                        "declared target {route} is a route template; parameter values are not invented"
                    );
                    json!({"kind":"unresolved","reason":reason})
                }
                Err(reason) => json!({"kind":"unresolved","reason":reason}),
            };
            let mut at = writer.start_of(&file);
            if at.is_null() {
                at = entry.clone();
            }
            writer.redirects.push(json!({"id":format!("redirect:{from}"),"from":from,"to":to,"origin":"syntax","evidence":records.redirect_evidence,"location":at}));
        }
    }
}
