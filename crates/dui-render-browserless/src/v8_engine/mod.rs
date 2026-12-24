//! The V8 engine of browserless execution. dui runs its worker bundle in V8 embedded in its own
//! binary instead of in a Node process: the child is `dui __browserless-v8 [flags] worker.js
//! [arguments]`, so the process budget, the arguments and the output files stay those of the
//! Node worker.
//!
//! The host here stays: contexts, modules, the event loop, the clock, file reads and limits,
//! made for a document and not for Node. Node's names are answered by the shims in
//! `node-shims/`, which leave with step C of the plan.

mod bind;
mod clone;
mod codecs;
mod compress;
mod contexts;
mod files;
mod limits;
mod modules;
mod state;
mod tasks;

use files::Files;
use state::Host;
use std::{
    ffi::OsString,
    io::Write as _,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Once, atomic::Ordering},
};

/// The first argument that makes `dui` this engine's child process.
pub const CHILD_COMMAND: &str = "__browserless-v8";

/// The Node shims, bundled in front of the worker by the build.
const NODE_SHIMS: &str = include_str!(concat!(env!("OUT_DIR"), "/v8-node-shims.js"));

/// Node exits with 13 when the main module never settles.
const UNSETTLED_EXIT: u8 = 13;

struct Arguments {
    heap_mebibytes: Option<usize>,
    /// The other V8 flags given before the worker, as Node takes them (`--battery-saver-mode`).
    v8_flags: Vec<String>,
    worker: PathBuf,
    /// The worker's own arguments, as `process.argv` has them after the program and script.
    rest: Vec<String>,
}

fn parse(arguments: Vec<OsString>) -> Result<Arguments, String> {
    let mut heap_mebibytes = None;
    let mut v8_flags = Vec::new();
    let mut arguments = arguments
        .into_iter()
        .map(|argument| argument.to_string_lossy().into_owned());
    let worker = loop {
        let Some(argument) = arguments.next() else {
            return Err(
                "usage: dui __browserless-v8 [--max-old-space-size=MiB] [--v8-flag]... worker.js [arguments]"
                    .into(),
            );
        };
        if let Some(size) = argument.strip_prefix("--max-old-space-size=") {
            heap_mebibytes = Some(size.parse().map_err(|_| format!("bad heap size {size}"))?);
        } else if argument.starts_with("--") {
            v8_flags.push(argument);
        } else {
            break PathBuf::from(argument);
        }
    };
    Ok(Arguments {
        heap_mebibytes,
        v8_flags,
        worker,
        rest: arguments.collect(),
    })
}

/// The folders the worker may read and write, from its own arguments.
fn files(arguments: &Arguments) -> Files {
    let mut read = Vec::new();
    let mut write = Vec::new();
    let parent = |path: &str| Path::new(path).parent().map(Path::to_path_buf);
    let mut options = arguments.rest.iter();
    while let Some(option) = options.next() {
        let Some(value) = options.clone().next() else {
            break;
        };
        match option.as_str() {
            "--root" | "--project-root" => read.push(PathBuf::from(value)),
            "--html" | "--state-json" | "--measurements" | "--bootstrap-js" | "--module" => {
                read.extend(parent(value));
            }
            "--out" => write.extend(parent(value)),
            _ => continue,
        }
        options.next();
    }
    read.extend(arguments.worker.parent().map(Path::to_path_buf));
    Files::new(read, write)
}

fn initialize(flags: &[String]) {
    static INITIALIZED: Once = Once::new();
    INITIALIZED.call_once(|| {
        // The worker turns `--expose-gc` on and off while it runs, as Node lets it.
        v8::V8::set_flags_from_string("--no-freeze-flags-after-init");
        for flag in flags {
            v8::V8::set_flags_from_string(flag);
        }
        let platform = v8::new_default_platform(0, false).make_shared();
        v8::V8::initialize_platform(platform);
        v8::V8::initialize();
    });
}

/// Compiles and runs `source` as the main module of the host's context, with `url` as its
/// `import.meta.url`; returns its promise.
fn run_main<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    name: &str,
    url: &str,
    source: &str,
) -> Option<v8::Local<'s, v8::Promise>> {
    let code = bind::string(scope, source);
    let name = bind::string(scope, name);
    let none = v8::undefined(scope).into();
    let options = modules::host_options(scope, none);
    let origin = v8::ScriptOrigin::new(
        scope,
        name.into(),
        0,
        0,
        false,
        0,
        None,
        false,
        false,
        true,
        Some(options),
    );
    let mut source = v8::script_compiler::Source::new(code, Some(&origin));
    let module = v8::script_compiler::compile_module(scope, &mut source)?;
    let main = (v8::Global::new(scope, module), url.to_owned());
    if let Some(host) = state::host(scope) {
        host.main = Some(main);
    }
    fn no_imports<'s>(
        _: v8::Local<'s, v8::Context>,
        _: v8::Local<'s, v8::String>,
        _: v8::Local<'s, v8::FixedArray>,
        _: v8::Local<'s, v8::Module>,
    ) -> Option<v8::Local<'s, v8::Module>> {
        None
    }
    module.instantiate_module(scope, no_imports)?;
    let result = module.evaluate(scope)?;
    v8::Local::<v8::Promise>::try_from(result).ok()
}

fn run_shims(scope: &mut v8::PinScope<'_, '_>) -> bool {
    let code = bind::string(scope, NODE_SHIMS);
    // A `node:` name: these scripts stand in for Node's own, whose frames the worker leaves out of
    // the stacks it records, as it does in Node.
    let name = bind::string(scope, "node:internal/dui-node-shims");
    let origin = v8::ScriptOrigin::new(
        scope,
        name.into(),
        0,
        0,
        false,
        0,
        None,
        false,
        false,
        false,
        None,
    );
    v8::Script::compile(scope, code, Some(&origin))
        .and_then(|script| script.run(scope))
        .is_some()
}

/// The `file:` URL of a path, with the characters a URL path cannot hold escaped.
fn file_url(path: &Path) -> String {
    let absolute = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let mut url = String::from("file://");
    for byte in absolute.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~!$&'()*+,;=:@".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

/// The architecture in Node's words.
fn node_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    }
}

fn install_host(scope: &mut v8::PinScope<'_, '_>, worker: &Path, rest: &[String]) {
    let object = v8::Object::new(scope);
    contexts::install(scope, object);
    modules::install(scope, object);
    tasks::install(scope, object);
    files::install(scope, object);
    codecs::install(scope, object);
    clone::install(scope, object);
    compress::install(scope, object);
    limits::install(scope, object);
    let mut argv = vec!["dui".to_owned(), worker.to_string_lossy().into_owned()];
    argv.extend(rest.iter().cloned());
    let argv: Vec<v8::Local<v8::Value>> = argv
        .iter()
        .map(|argument| bind::string(scope, argument).into())
        .collect();
    let argv = v8::Array::new_with_elements(scope, &argv);
    bind::set_value(scope, object, "argv", argv.into());
    let environment = v8::Object::new(scope);
    for (name, value) in std::env::vars() {
        let value = bind::string(scope, &value);
        bind::set_value(scope, environment, &name, value.into());
    }
    bind::set_value(scope, object, "env", environment.into());
    let cwd = std::env::current_dir()
        .map(|cwd| cwd.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "/".into());
    for (name, value) in [
        ("cwd", cwd.as_str()),
        ("platform", std::env::consts::OS),
        ("arch", node_arch()),
    ] {
        let value = bind::string(scope, value);
        bind::set_value(scope, object, name, value.into());
    }
    let global = scope.get_current_context().global(scope);
    bind::set_value(scope, global, "__dui", object.into());
}

/// Runs the worker and its event loop; the exit code of the process.
fn run(arguments: Arguments) -> Result<u8, String> {
    let source = std::fs::read_to_string(&arguments.worker)
        .map_err(|error| format!("cannot read {}: {error}", arguments.worker.display()))?;
    initialize(&arguments.v8_flags);
    let mut parameters = v8::CreateParams::default();
    if let Some(mebibytes) = arguments.heap_mebibytes {
        parameters = parameters.heap_limits(0, mebibytes * 1024 * 1024);
    }
    let isolate = &mut v8::Isolate::new(parameters);
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    isolate.set_host_import_module_dynamically_callback(modules::import_dynamically);
    isolate.set_host_initialize_import_meta_object_callback(modules::import_meta);
    isolate.set_promise_reject_callback(tasks::promise_rejected);
    // The callback may run until the isolate is gone, so its handle lives as long as the process.
    let handle: &'static mut v8::IsolateHandle = Box::leak(Box::new(isolate.thread_safe_handle()));
    isolate
        .add_near_heap_limit_callback(limits::near_heap_limit, std::ptr::from_mut(handle).cast());
    isolate.set_slot(Host::new(files(&arguments)));
    let code = {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_host(scope, &arguments.worker, &arguments.rest);
        v8::tc_scope!(let tc, scope);
        let url = file_url(&arguments.worker);
        let main = if run_shims(tc) {
            run_main(tc, "dui-runtime", &url, &source)
        } else {
            None
        };
        if main.is_none()
            && !tc.is_execution_terminating()
            && let Some(thrown) = tc.exception()
        {
            tasks::report_uncaught(tc, thrown);
        }
        if !tc.is_execution_terminating() {
            tasks::after_task(tc);
            tasks::run_loop(tc);
        }
        let exit = state::host(tc).and_then(|host| host.exit_code);
        match (exit, main) {
            (Some(code), _) => code.clamp(0, 255) as u8,
            (None, Some(main)) if main.state() == v8::PromiseState::Pending => {
                let _ = writeln!(
                    std::io::stderr(),
                    "Warning: Detected unsettled top-level await"
                );
                UNSETTLED_EXIT
            }
            (None, Some(main)) if main.state() == v8::PromiseState::Rejected => {
                let reason = main.result(tc);
                // A worker that fails at its top level always says why, whoever listens.
                tasks::write_error(tc, reason);
                tasks::report_uncaught(tc, reason);
                state::host(tc)
                    .and_then(|host| host.exit_code)
                    .map_or(1, |code| code.clamp(0, 255) as u8)
            }
            (None, _) => 0,
        }
    };
    if limits::HEAP_LIMIT_REACHED.load(Ordering::SeqCst) {
        return Ok(limits::HEAP_LIMIT_EXIT);
    }
    Ok(code)
}

/// The child process: `arguments` are those after [`CHILD_COMMAND`].
pub fn child_main(arguments: Vec<OsString>) -> ExitCode {
    match parse(arguments).and_then(run) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            let _ = writeln!(std::io::stderr(), "{message}");
            ExitCode::from(2)
        }
    }
}
