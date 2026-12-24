//! Contexts: every window is one. A context is named by its global object, or by the object that
//! was given for it, as `vm` names it. Code that made a context may reach into it, so every
//! context shares the security token of the host's own.

use super::bind::{Thrown, set_function, string, throw, whole};
use super::state::{ContextEntry, host};

/// The context that `key` names: its global, or the object that was given when it was made.
pub(super) fn context_of<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    key: v8::Local<'s, v8::Value>,
) -> Option<v8::Local<'s, v8::Context>> {
    let entries: Vec<(v8::Global<v8::Context>, v8::Global<v8::Object>)> = host(scope)?
        .contexts
        .iter()
        .map(|entry| (entry.context.clone(), entry.global.clone()))
        .collect();
    entries.into_iter().find_map(|(context, global)| {
        v8::Local::new(scope, global)
            .strict_equals(key)
            .then(|| v8::Local::new(scope, context))
    })
}

/// The promise hooks that `node:v8`'s `promiseHooks` set, applied to every context.
#[derive(Default)]
pub(super) struct PromiseHooks {
    pub init: Option<v8::Global<v8::Function>>,
    pub before: Option<v8::Global<v8::Function>>,
    pub after: Option<v8::Global<v8::Function>>,
    pub resolve: Option<v8::Global<v8::Function>>,
}

fn apply_hooks(scope: &mut v8::PinScope<'_, '_>, context: v8::Local<'_, v8::Context>) {
    let Some(hooks) = scope.get_slot::<PromiseHooks>() else {
        return;
    };
    let [init, before, after, resolve] =
        [&hooks.init, &hooks.before, &hooks.after, &hooks.resolve].map(Option::clone);
    let scope = &mut v8::ContextScope::new(scope, context);
    let init = init.map(|hook| v8::Local::new(scope, hook));
    let before = before.map(|hook| v8::Local::new(scope, hook));
    let after = after.map(|hook| v8::Local::new(scope, hook));
    let resolve = resolve.map(|hook| v8::Local::new(scope, hook));
    scope.set_promise_hooks(init, before, after, resolve);
}

/// `createContext(key?)`: a new context. With an object, that object names it; without, its
/// global does. Returns the key.
fn create_context<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let token = scope.get_current_context().get_security_token(scope);
    let context = v8::Context::new(scope, Default::default());
    context.set_security_token(token);
    let global = context.global(scope);
    let key = v8::Local::<v8::Object>::try_from(args.get(0)).unwrap_or(global);
    let entry = ContextEntry {
        context: v8::Global::new(scope, context),
        global: v8::Global::new(scope, key),
    };
    apply_hooks(scope, context);
    if let Some(host) = host(scope) {
        host.contexts.push(entry);
    }
    rv.set(key.into());
}

fn is_context<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let found = context_of(scope, args.get(0)).is_some();
    rv.set(v8::Boolean::new(scope, found).into());
}

/// `runInContext(code, key, filename, line, column, dynamic)`: runs a classic script in the
/// context of `key`. `dynamic` is the number of the `import()` handler of this script, or -1.
fn run_in_context<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some(context) = context_of(scope, args.get(1)) else {
        return throw(
            scope,
            Thrown::Type,
            "The \"contextifiedObject\" argument must be a vm.Context",
            Some("ERR_INVALID_ARG_TYPE"),
        );
    };
    let Some(code) = args.get(0).to_string(scope) else {
        return;
    };
    let name = args.get(2);
    let line = whole(args.get(3)).unwrap_or(0) as i32;
    let column = whole(args.get(4)).unwrap_or(0) as i32;
    let options = super::modules::host_options(scope, args.get(5));
    let scope = &mut v8::ContextScope::new(scope, context);
    let name = if name.is_string() {
        name
    } else {
        string(scope, "evalmachine.<anonymous>").into()
    };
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
        false,
        Some(options),
    );
    let Some(script) = v8::Script::compile(scope, code, Some(&origin)) else {
        return;
    };
    if let Some(result) = script.run(scope) {
        rv.set(result);
    }
}

/// `setPromiseHooks(init, before, after, resolve)`: hooks for every context, also later ones.
fn set_promise_hooks<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let hook = |scope: &mut v8::PinScope<'s, '_>, index: i32| {
        v8::Local::<v8::Function>::try_from(args.get(index))
            .ok()
            .map(|function| v8::Global::new(scope, function))
    };
    let hooks = PromiseHooks {
        init: hook(scope, 0),
        before: hook(scope, 1),
        after: hook(scope, 2),
        resolve: hook(scope, 3),
    };
    scope.set_slot(hooks);
    let mut contexts = vec![scope.get_current_context()];
    let entries: Vec<v8::Global<v8::Context>> = host(scope)
        .map(|host| {
            host.contexts
                .iter()
                .map(|entry| entry.context.clone())
                .collect()
        })
        .unwrap_or_default();
    contexts.extend(
        entries
            .into_iter()
            .map(|context| v8::Local::new(scope, context)),
    );
    for context in contexts {
        apply_hooks(scope, context);
    }
}

pub(super) fn install(scope: &mut v8::PinScope<'_, '_>, object: v8::Local<'_, v8::Object>) {
    set_function(scope, object, "createContext", create_context);
    set_function(scope, object, "isContext", is_context);
    set_function(scope, object, "runInContext", run_in_context);
    set_function(scope, object, "setPromiseHooks", set_promise_hooks);
}
