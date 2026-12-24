//! ES modules. The worker resolves and loads every module itself; the host compiles a source
//! in a context, links each import to the record the worker chose, and evaluates. `import()`
//! and `import.meta` call back into the worker's handler of that script or module.

use super::bind::{Thrown, set_function, string, text, throw, whole};
use super::contexts::context_of;
use super::state::{ModuleEntry, host};
use std::collections::HashMap;

/// The host-defined options of a script or module: the number of its `import()` handler.
pub(super) fn host_options<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    dynamic: v8::Local<'s, v8::Value>,
) -> v8::Local<'s, v8::Data> {
    let options = v8::PrimitiveArray::new(scope, 1);
    let number = whole(dynamic).map_or(-1.0, |number| number as f64);
    let number = v8::Number::new(scope, number);
    options.set(scope, 0, number.into());
    options.into()
}

/// `registerDynamic(handler)`: a number for `handler`, which answers `import(specifier)` of
/// the scripts and modules that carry the number.
fn register_dynamic<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Ok(handler) = v8::Local::<v8::Function>::try_from(args.get(0)) else {
        return throw(
            scope,
            Thrown::Type,
            "an import() handler must be a function",
            None,
        );
    };
    let handler = v8::Global::new(scope, handler);
    let Some(host) = host(scope) else { return };
    host.dynamic.push(handler);
    let number = host.dynamic.len() - 1;
    rv.set(v8::Number::new(scope, number as f64).into());
}

fn entry_index(
    scope: &mut v8::PinScope<'_, '_>,
    module: v8::Local<'_, v8::Module>,
) -> Option<usize> {
    let identity = module.get_identity_hash().get();
    let candidates: Vec<(usize, v8::Global<v8::Module>)> = host(scope)?
        .modules
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.identity == identity)
        .map(|(index, entry)| (index, entry.module.clone()))
        .collect();
    candidates
        .into_iter()
        .find(|(_, global)| v8::Local::new(scope, global) == module)
        .map(|(index, _)| index)
}

/// Module `id` and the context it belongs to.
fn module_at<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    id: v8::Local<'s, v8::Value>,
) -> Option<(v8::Local<'s, v8::Module>, v8::Local<'s, v8::Context>)> {
    let index = whole(id)? as usize;
    let entry = host(scope)?.modules.get(index)?;
    let (module, context) = (entry.module.clone(), entry.context.clone());
    Some((
        v8::Local::new(scope, module),
        v8::Local::new(scope, context),
    ))
}

/// `compileModule(source, key, identifier, line, column, importMeta, dynamic)`: a module record
/// in the context of `key`. Returns `[id, specifiers]`; throws the syntax error of the source.
fn compile_module<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some(context) = context_of(scope, args.get(1)) else {
        return throw(
            scope,
            Thrown::Type,
            "a module needs a context",
            Some("ERR_INVALID_ARG_TYPE"),
        );
    };
    let Some(code) = args.get(0).to_string(scope) else {
        return;
    };
    let name = args.get(2);
    let line = whole(args.get(3)).unwrap_or(0) as i32;
    let column = whole(args.get(4)).unwrap_or(0) as i32;
    let import_meta = v8::Local::<v8::Function>::try_from(args.get(5))
        .ok()
        .map(|function| v8::Global::new(scope, function));
    let options = host_options(scope, args.get(6));
    let module = {
        let scope = &mut v8::ContextScope::new(scope, context);
        let origin = v8::ScriptOrigin::new(
            scope,
            name,
            line,
            column,
            false,
            0,
            None,
            false,
            false,
            true,
            Some(options),
        );
        let mut source = v8::script_compiler::Source::new(code, Some(&origin));
        let Some(module) = v8::script_compiler::compile_module(scope, &mut source) else {
            return;
        };
        module
    };
    let requests = module.get_module_requests();
    let mut specifiers = Vec::with_capacity(requests.length());
    for index in 0..requests.length() {
        let Some(request) = requests.get(scope, index) else {
            continue;
        };
        let Ok(request) = v8::Local::<v8::ModuleRequest>::try_from(request) else {
            continue;
        };
        specifiers.push(request.get_specifier().into());
    }
    let entry = ModuleEntry {
        module: v8::Global::new(scope, module),
        context: v8::Global::new(scope, context),
        identity: module.get_identity_hash().get(),
        linked: HashMap::new(),
        import_meta,
    };
    let Some(host) = host(scope) else { return };
    host.modules.push(entry);
    let id = host.modules.len() - 1;
    let id = v8::Number::new(scope, id as f64);
    let specifiers = v8::Array::new_with_elements(scope, &specifiers);
    rv.set(v8::Array::new_with_elements(scope, &[id.into(), specifiers.into()]).into());
}

/// `setLink(id, specifier, target)`: the import `specifier` of module `id` is module `target`.
fn set_link<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let specifier = text(scope, args.get(1));
    let (Some(id), Some(target)) = (whole(args.get(0)), whole(args.get(2))) else {
        return throw(scope, Thrown::Type, "setLink needs two module ids", None);
    };
    let Some(host) = host(scope) else { return };
    let known = (target as usize) < host.modules.len();
    match host.modules.get_mut(id as usize) {
        Some(entry) if known => {
            entry.linked.insert(specifier, target as usize);
        }
        _ => throw(scope, Thrown::Range, "no such module", None),
    }
}

fn resolve<'s>(
    context: v8::Local<'s, v8::Context>,
    specifier: v8::Local<'s, v8::String>,
    _attributes: v8::Local<'s, v8::FixedArray>,
    referrer: v8::Local<'s, v8::Module>,
) -> Option<v8::Local<'s, v8::Module>> {
    v8::callback_scope!(unsafe scope, context);
    let specifier = specifier.to_rust_string_lossy(scope);
    let referrer = entry_index(scope, referrer)?;
    let target = host(scope)?
        .modules
        .get(referrer)?
        .linked
        .get(&specifier)
        .copied();
    let Some(target) = target else {
        throw(
            scope,
            Thrown::Error,
            &format!("the import '{specifier}' was not linked"),
            Some("ERR_VM_MODULE_LINK_FAILURE"),
        );
        return None;
    };
    let global = host(scope)?.modules.get(target)?.module.clone();
    Some(v8::Local::new(scope, global))
}

/// `instantiate(id)`: links the graph below module `id` as `setLink` said.
fn instantiate<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let Some((module, context)) = module_at(scope, args.get(0)) else {
        return throw(scope, Thrown::Range, "no such module", None);
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let _ = module.instantiate_module(scope, resolve);
}

/// `evaluate(id)`: the promise of the evaluation of module `id`.
fn evaluate<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some((module, context)) = module_at(scope, args.get(0)) else {
        return throw(scope, Thrown::Range, "no such module", None);
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    if let Some(result) = module.evaluate(scope) {
        rv.set(result);
    }
}

fn status<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some((module, _)) = module_at(scope, args.get(0)) else {
        return;
    };
    let name = match module.get_status() {
        v8::ModuleStatus::Uninstantiated => "unlinked",
        v8::ModuleStatus::Instantiating => "linking",
        v8::ModuleStatus::Instantiated => "linked",
        v8::ModuleStatus::Evaluating => "evaluating",
        v8::ModuleStatus::Evaluated => "evaluated",
        v8::ModuleStatus::Errored => "errored",
    };
    rv.set(string(scope, name).into());
}

fn exception<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some((module, _)) = module_at(scope, args.get(0)) else {
        return;
    };
    if module.get_status() == v8::ModuleStatus::Errored {
        rv.set(module.get_exception());
    }
}

fn namespace<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some((module, _)) = module_at(scope, args.get(0)) else {
        return;
    };
    match module.get_status() {
        v8::ModuleStatus::Instantiated
        | v8::ModuleStatus::Evaluating
        | v8::ModuleStatus::Evaluated => {
            rv.set(module.get_module_namespace());
        }
        _ => throw(
            scope,
            Thrown::Error,
            "Module status must not be unlinked or linking",
            Some("ERR_MODULE_NOT_LINKED"),
        ),
    }
}

/// V8 asks for `import.meta` of a module: the worker's handler of that module fills it.
pub(super) unsafe extern "C" fn import_meta(
    context: v8::Local<v8::Context>,
    module: v8::Local<v8::Module>,
    meta: v8::Local<v8::Object>,
) {
    v8::callback_scope!(unsafe scope, context);
    let main = host(scope).and_then(|host| host.main.clone());
    if let Some((main, url)) = main
        && v8::Local::new(scope, main) == module
    {
        let key = string(scope, "url");
        let url = string(scope, &url);
        let _ = meta.create_data_property(scope, key.into(), url.into());
        return;
    }
    let Some(index) = entry_index(scope, module) else {
        return;
    };
    let Some(handler) = host(scope).and_then(|host| host.modules.get(index)?.import_meta.clone())
    else {
        return;
    };
    let handler = v8::Local::new(scope, handler);
    let receiver = v8::undefined(scope).into();
    let _ = handler.call(scope, receiver, &[meta.into()]);
}

/// V8 asks for `import(specifier)` from a script or module: the worker's handler with the number
/// in its origin loads, links and evaluates it and answers with the namespace.
pub(super) fn import_dynamically<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    options: v8::Local<'s, v8::Data>,
    _resource: v8::Local<'s, v8::Value>,
    specifier: v8::Local<'s, v8::String>,
    _attributes: v8::Local<'s, v8::FixedArray>,
) -> Option<v8::Local<'s, v8::Promise>> {
    // SAFETY: every script and module of this isolate is compiled by this host with a
    // `PrimitiveArray` as its options (`host_options`); code that V8 compiles itself (eval, new
    // Function) inherits them. V8 keeps both kinds as one fixed array, so an empty one stays empty.
    let options = unsafe { v8::Local::<v8::PrimitiveArray>::cast_unchecked(options) };
    let number = (options.length() > 0)
        .then(|| options.get(scope, 0))
        .and_then(|number| whole(number.into()));
    let handler = number.and_then(|number| host(scope)?.dynamic.get(number as usize).cloned());
    let resolver = v8::PromiseResolver::new(scope)?;
    let promise = resolver.get_promise(scope);
    let Some(handler) = handler else {
        let message = string(
            scope,
            &format!(
                "import('{}') has no handler here",
                specifier.to_rust_string_lossy(scope)
            ),
        );
        let error = v8::Exception::type_error(scope, message);
        resolver.reject(scope, error);
        return Some(promise);
    };
    let handler = v8::Local::new(scope, handler);
    let receiver = v8::undefined(scope).into();
    let answer = handler.call(scope, receiver, &[specifier.into()])?;
    resolver.resolve(scope, answer);
    Some(promise)
}

pub(super) fn install(scope: &mut v8::PinScope<'_, '_>, object: v8::Local<'_, v8::Object>) {
    set_function(scope, object, "registerDynamic", register_dynamic);
    set_function(scope, object, "compileModule", compile_module);
    set_function(scope, object, "setLink", set_link);
    set_function(scope, object, "instantiate", instantiate);
    set_function(scope, object, "evaluate", evaluate);
    set_function(scope, object, "moduleStatus", status);
    set_function(scope, object, "moduleException", exception);
    set_function(scope, object, "moduleNamespace", namespace);
}
