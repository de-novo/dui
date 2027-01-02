//! Interfaces of the page (Web IDL §3.7). A `Proxy` hands `this` and `new.target` to Rust, and the
//! page reads "[native code]" as the source of its functions, as it does in a browser.
use crate::{Output, construct, fixed, function, get, host};
use js_sys::{
    Array, Function, JsString, Object, Promise, Proxy, Reflect, WebAssembly::RuntimeError,
};
use std::cell::{Cell, OnceCell, RefCell};
use wasm_bindgen::prelude::*;

/// What the page hands to one of our functions.
pub struct Call {
    pub this: JsValue,
    pub args: Array,
}
impl Call {
    pub fn arg(&self, index: u32) -> JsValue {
        self.args.get(index)
    }
}

const DEEPEST: u32 = 100;

thread_local! {
    /// Calls of the page inside of each other.
    static ENTERED: Cell<u32> = const { Cell::new(0) };
    static LOST: Cell<bool> = const { Cell::new(false) };
    /// The function of the running call, by its place in `TRAPS`.
    static RUNNING: Cell<usize> = const { Cell::new(0) };
    static TRAPS: RefCell<Vec<JsValue>> = const { RefCell::new(Vec::new()) };
    static CLASSES: OnceCell<Classes> = const { OnceCell::new() };
    static NO_ARGUMENTS: Array = Array::new();
}
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = Reflect, js_name = apply, catch)]
    fn protect(run: &mut dyn FnMut(), this: &JsValue, args: &Array) -> Result<JsValue, JsValue>;
}
/// Runs a call of the page.
///
/// The page can use up the engine's stack, and then the engine throws in the middle of this module.
/// The page gets that error, as it does from code of its own. No `RefCell` is borrowed while other
/// code runs, so later calls work. A trap of this module is no such error: the host ends the run.
// Put the local callback first so the Wasm symbols of these closures sort by
// caller before the host-dependent crate hashes of their return types.
fn enter<F, T>(trap: usize, run: F) -> Output<T>
where
    F: FnOnce() -> Output<T>,
{
    let (depth, running) = (ENTERED.get(), RUNNING.get());
    if depth >= DEEPEST {
        return Err(range_error("Maximum call stack size exceeded"));
    }
    let (mut run, mut result) = (Some(run), None);
    let mut call = || {
        ENTERED.set(depth + 1);
        RUNNING.set(trap);
        result = run.take().map(|run| run());
    };
    let ended = NO_ARGUMENTS.with(|none| protect(&mut call, &JsValue::UNDEFINED, none));
    // First of all, because every call to the engine can fail with a used up stack.
    ENTERED.set(depth);
    RUNNING.set(running);
    if let Err(error) = ended {
        if error.is_instance_of::<RuntimeError>() {
            lose_call();
        }
        return Err(error);
    }
    result.unwrap_or_else(|| Err(JsValue::UNDEFINED))
}
/// This module cannot go on. The host ends the run before it reports anything.
pub fn lose_call() {
    LOST.set(true);
}
pub fn has_lost_call() -> bool {
    LOST.get()
}

/// The classes of the page as they are before its first script.
struct Classes {
    bind: Function,
    /// A function that is no constructor.
    plain: Function,
    exception: Function,
    type_error: Function,
    range_error: Function,
    event: Function,
    progress: Function,
    then: Function,
}
fn classes<T>(read: impl FnOnce(&Classes) -> T) -> T {
    CLASSES.with(|classes| read(classes.get().expect("the interfaces are installed")))
}
pub fn bind_classes() -> Output<()> {
    ERRORS.with(|_| ());
    let window = host::window();
    let functions = get(function(&window, "Function")?.as_ref(), "prototype")?;
    let classes = Classes {
        bind: function(&functions, "bind")?,
        plain: function(&functions, "toString")?,
        exception: function(&window, "DOMException")?,
        type_error: function(&window, "TypeError")?,
        range_error: function(&window, "RangeError")?,
        event: function(&window, "Event")?,
        progress: function(&window, "ProgressEvent")?,
        then: function(Promise::resolve(&JsValue::NULL).as_ref(), "then")?,
    };
    CLASSES
        .with(|slot| slot.set(classes))
        .map_err(|_| "installed twice".into())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = Error)]
    static ERRORS: JsValue;
    #[wasm_bindgen(js_namespace = Error, js_name = captureStackTrace, catch)]
    fn capture_stack(error: &JsValue, below: &JsValue) -> Result<(), JsValue>;
}
/// An error of ours. Its stack begins where the page called, as in a browser. The frames of this
/// module would push those of the page out of it.
fn thrown(error: Output) -> JsValue {
    let error = error.unwrap_or_else(|failure| failure);
    let trap = TRAPS.with_borrow(|traps| traps.get(RUNNING.get()).cloned());
    if let Some(trap) = trap {
        // Without a stack of its own it is still the error.
        let _ = begin_at_page(&error, &trap);
    }
    error
}
fn begin_at_page(error: &JsValue, trap: &JsValue) -> Output<()> {
    let errors = ERRORS.with(JsValue::clone);
    let (key, stack) = ("stackTraceLimit".into(), "stack".into());
    let limit = Reflect::get(&errors, &key)?;
    let shown = limit.as_f64().unwrap_or(10.0);
    // The engine skips the JavaScript above `trap`, but not the frames of Wasm.
    Reflect::set(&errors, &key, &(shown + 40.0).into())?;
    let captured = capture_stack(error, trap);
    Reflect::set(&errors, &key, &limit)?;
    captured?;
    let mut frames = 0.0;
    let lines = Reflect::get(error, &stack)?
        .dyn_into::<JsString>()?
        .split("\n");
    let page = lines.iter().filter(|line| {
        let line: &JsString = line.unchecked_ref();
        if !line.starts_with("    at ", 0) {
            return true;
        }
        if line.starts_with("    at wasm://", 0) {
            return false;
        }
        frames += 1.0;
        frames <= shown
    });
    let page: Array = page.collect();
    define(
        error,
        &stack,
        &page.join("\n"),
        &["configurable", "writable"],
    )
}
type Trap = dyn Fn(JsValue, JsValue, JsValue) -> Output;
/// A handler of a `Proxy`. `run` gets what the engine passes after the target.
fn trap(run: impl Fn(JsValue, JsValue) -> Output + 'static) -> JsValue {
    let place = TRAPS.with_borrow(Vec::len);
    let function =
        Closure::<Trap>::new(move |_target, first, second| enter(place, || run(first, second)))
            .into_js_value();
    TRAPS.with_borrow_mut(|traps| traps.push(function.clone()));
    function
}
/// A `DOMException` of the page.
pub fn exception(name: &str, message: &JsValue) -> JsValue {
    thrown(classes(|page| {
        construct(&page.exception, &[message.clone(), name.into()])
    }))
}
pub fn type_error(message: impl Into<JsValue>) -> JsValue {
    thrown(classes(|page| {
        construct(&page.type_error, &[message.into()])
    }))
}
fn range_error(message: &str) -> JsValue {
    thrown(classes(|page| {
        construct(&page.range_error, &[message.into()])
    }))
}
pub fn fire(target: &JsValue, name: &'static str) -> Output<()> {
    let event = classes(|page| construct(&page.event, &[fixed(name)]))?;
    target.unchecked_ref::<Target>().dispatch(&event).map(drop)
}
/// Fires a progress event (XMLHttpRequest §3.9). A total of zero means that the length is unknown.
pub fn fire_progress(target: &JsValue, name: &'static str, loaded: f64, total: f64) -> Output<()> {
    let facts = crate::object(&[
        ("lengthComputable", (total != 0.0).into()),
        ("loaded", loaded.into()),
        ("total", total.into()),
    ])?;
    let event = classes(|page| construct(&page.progress, &[fixed(name), facts.into()]))?;
    target.unchecked_ref::<Target>().dispatch(&event).map(drop)
}

#[wasm_bindgen]
extern "C" {
    type Target;
    #[wasm_bindgen(method, js_name = dispatchEvent, catch)]
    fn dispatch(this: &Target, event: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = queueMicrotask)]
    fn queue_microtask(task: &JsValue);
}
/// Runs `task` where the page's own microtasks run, in the order of the queue.
// Keep the queue call in its callers. Separate generic instances sort against
// js-sys functions by host-dependent crate hashes and change the Wasm import order.
#[inline(always)]
pub fn microtask(task: impl FnOnce() -> Output<()> + 'static) {
    queue_microtask(&Closure::once_into_js(move || {
        // No code of the page is running. A used up stack can have left a wrong depth.
        ENTERED.set(0);
        enter(usize::MAX, task)
    }));
}

/// Runs code of ours that the host calls. A trap in it ends the run as one in a page's call does.
pub fn guarded<T>(run: impl FnOnce() -> Output<T>) -> Output<T> {
    enter(usize::MAX, run)
}
/// A function that gets a value, once.
pub fn once(run: impl FnOnce(JsValue) -> Output + 'static) -> Function {
    Closure::once_into_js(move |value| guarded(|| run(value))).unchecked_into()
}
/// A function of ours for `bound`. There is one for all of its calls.
pub fn step(run: impl Fn(JsValue, JsValue) -> Output + 'static) -> Function {
    let place = TRAPS.with_borrow(Vec::len);
    let function = Closure::<dyn Fn(JsValue, JsValue) -> Output>::new(move |state, value| {
        enter(place, || run(state, value))
    })
    .into_js_value();
    TRAPS.with_borrow_mut(|traps| traps.push(function.clone()));
    function.unchecked_into()
}
#[wasm_bindgen]
extern "C" {
    type Step;
    #[wasm_bindgen(method)]
    fn bind(this: &Step, context: &JsValue, state: &Array) -> Function;
}
/// `step` with a state that the function alone holds, so that both go when the page drops it.
pub fn bound<const N: usize>(step: &Function, state: [JsValue; N]) -> Function {
    let state = state.iter().collect();
    step.unchecked_ref::<Step>()
        .bind(&JsValue::UNDEFINED, &state)
}
pub fn state<const N: usize>(state: &JsValue) -> [JsValue; N] {
    let state: &Array = state.unchecked_ref();
    std::array::from_fn(|index| state.get(index as u32))
}
/// Continues when the promise ends, and returns the promise of what `done` makes of the value. As
/// `await` does, it ignores a `then` that the page has put in the place of the engine's own.
pub fn then(promise: &Promise, done: &Function, failed: &JsValue) -> Output {
    classes(|page| page.then.call2(promise, done, failed))
}
/// `then` where a promise is made. Its `reject` gets the error of a used up stack.
pub fn then_or_reject(promise: &Promise, done: &Function, failed: &JsValue, reject: &Function) {
    if let Err(error) = then(promise, done, failed) {
        // With no stack for this either, the promise stays open.
        let _ = reject.call1(&JsValue::UNDEFINED, &error);
    }
}
/// Ends a promise by its two functions.
pub fn settle(resolve: &JsValue, reject: &JsValue, value: Output) -> Output {
    let (end, value) = match value {
        Ok(value) => (resolve, value),
        Err(error) => (reject, error),
    };
    end.unchecked_ref::<Function>()
        .call1(&JsValue::UNDEFINED, &value)
}

pub fn define(target: &JsValue, name: &JsValue, value: &JsValue, flags: &[&str]) -> Output<()> {
    let property = crate::object(&[("value", value.clone())])?;
    for flag in flags {
        Reflect::set(&property, &(*flag).into(), &true.into())?;
    }
    Reflect::define_property(target.unchecked_ref::<Object>(), name, &property).map(drop)
}
fn accessor(target: &JsValue, name: &str, get: JsValue, set: JsValue, listed: bool) -> Output<()> {
    let property = crate::object(&[
        ("get", get),
        ("set", set),
        ("enumerable", listed.into()),
        ("configurable", true.into()),
    ])?;
    Reflect::define_property(target.unchecked_ref::<Object>(), &name.into(), &property).map(drop)
}

/// A function of the page's realm that answers through `handler`.
fn shown(source: &Function, name: &str, length: u32, handler: &Object) -> Output<Function> {
    let target = classes(|page| page.bind.apply(source, &Array::of1(&JsValue::UNDEFINED)))?;
    define(&target, &"name".into(), &name.into(), &["configurable"])?;
    define(&target, &"length".into(), &length.into(), &["configurable"])?;
    Ok(Proxy::new(&target, handler).unchecked_into())
}
/// A function that is no constructor, as methods and accessors are.
pub fn method(name: &str, length: u32, run: impl Fn(Call) -> Output + 'static) -> Output<Function> {
    let apply = trap(move |this, args| {
        run(Call {
            this,
            args: args.unchecked_into(),
        })
    });
    let handler = crate::object(&[("apply", apply)])?;
    shown(&classes(|page| page.plain.clone()), name, length, &handler)
}

/// An interface that inherits from another one. `base` is the class that makes the objects: the
/// interfaces in between add nothing to them.
pub struct Interface {
    pub class: Function,
    pub prototype: JsValue,
}
impl Interface {
    /// `run` finishes each new object. An error of it is what the page's `new` throws.
    pub fn new(
        name: &str,
        parent: &Function,
        base: &Function,
        run: impl Fn(&JsValue) -> Output<()> + 'static,
    ) -> Output<Self> {
        let made = base.clone();
        let construct = trap(move |_args, new_target| {
            let none = Array::new();
            let object =
                Reflect::construct_with_new_target(&made, &none, new_target.unchecked_ref())?;
            run(&object)?;
            Ok(object)
        });
        let refused = name.to_owned();
        let apply = trap(move |_this, _args| {
            Err(type_error(format!(
                "Failed to construct '{refused}': Please use the 'new' operator, this DOM object \
                 constructor cannot be called as a function."
            )))
        });
        let handler = crate::object(&[("construct", construct), ("apply", apply)])?;
        let class = shown(parent, name, 0, &handler)?;
        Reflect::set_prototype_of(class.unchecked_ref::<Object>(), parent.unchecked_ref())?;
        let prototype: Object = Object::create(get(parent, "prototype")?.unchecked_ref());
        define(&class, &"prototype".into(), &prototype, &[])?;
        let hidden = ["configurable", "writable"];
        define(&prototype, &"constructor".into(), &class, &hidden)?;
        let tag = js_sys::Symbol::to_string_tag();
        define(&prototype, &tag, &name.into(), &["configurable"])?;
        Ok(Self {
            class,
            prototype: prototype.into(),
        })
    }

    pub fn method(
        &self,
        name: &str,
        length: u32,
        run: impl Fn(Call) -> Output + 'static,
    ) -> Output<()> {
        let value = method(name, length, run)?;
        define(
            &self.prototype,
            &name.into(),
            &value,
            &["configurable", "writable"],
        )
    }
    pub fn getter(&self, name: &str, run: impl Fn(Call) -> Output + 'static) -> Output<()> {
        let read = method(&format!("get {name}"), 0, run)?;
        accessor(
            &self.prototype,
            name,
            read.into(),
            JsValue::UNDEFINED,
            false,
        )
    }
    pub fn attribute(
        &self,
        name: &str,
        read: impl Fn(Call) -> Output + 'static,
        write: impl Fn(Call) -> Output + 'static,
    ) -> Output<()> {
        let read = method(&format!("get {name}"), 0, read)?;
        let write = method(&format!("set {name}"), 1, write)?;
        accessor(&self.prototype, name, read.into(), write.into(), false)
    }
    /// An attribute that a page finds when it lists the object.
    pub fn listed(
        &self,
        name: &str,
        read: impl Fn(Call) -> Output + 'static,
        write: impl Fn(Call) -> Output + 'static,
    ) -> Output<()> {
        let read = method(&format!("get {name}"), 0, read)?;
        let write = method(&format!("set {name}"), 1, write)?;
        accessor(&self.prototype, name, read.into(), write.into(), true)
    }
    pub fn constant(&self, name: &str, value: u32) -> Output<()> {
        for holder in [self.class.as_ref(), &self.prototype] {
            define(holder, &name.into(), &value.into(), &["enumerable"])?;
        }
        Ok(())
    }
}
