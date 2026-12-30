//! Interfaces of the page (Web IDL §3.7). A `Proxy` hands `this` and `new.target` to Rust, and the
//! page reads "[native code]" as the source of its functions, as it does in a browser.
use crate::{Output, construct, fixed, function, get, host};
use js_sys::{Array, Function, JsString, Object, Proxy, Reflect};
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

/// Calls of the page that have not returned. A trap leaves its call in here.
struct Entered {
    /// The call that was running before.
    outer: usize,
}
thread_local! {
    static ENTERED: Cell<u32> = const { Cell::new(0) };
    /// The function of the running call, by its place in `TRAPS`.
    static RUNNING: Cell<usize> = const { Cell::new(0) };
    static TRAPS: RefCell<Vec<JsValue>> = const { RefCell::new(Vec::new()) };
    static CLASSES: OnceCell<Classes> = const { OnceCell::new() };
}
impl Entered {
    /// A page that calls itself through us without end gets the error of an exhausted stack here.
    /// Where the engine throws it, inside of this module, no code of ours could clean up.
    fn new(trap: usize) -> Output<Self> {
        if ENTERED.get() >= DEEPEST {
            return Err(range_error("Maximum call stack size exceeded"));
        }
        ENTERED.set(ENTERED.get() + 1);
        Ok(Self {
            outer: RUNNING.replace(trap),
        })
    }
}
impl Drop for Entered {
    fn drop(&mut self) {
        ENTERED.set(ENTERED.get() - 1);
        RUNNING.set(self.outer);
    }
}
pub fn entered() -> u32 {
    ENTERED.get()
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
}
fn classes<T>(read: impl FnOnce(&Classes) -> T) -> T {
    CLASSES.with(|classes| read(classes.get().expect("the interfaces are installed")))
}
pub fn bind_classes() -> Output<()> {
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
    };
    CLASSES
        .with(|slot| slot.set(classes))
        .map_err(|_| "installed twice".into())
}

#[wasm_bindgen]
extern "C" {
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
    let errors = get(&js_sys::global(), "Error")?;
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
    let function = Closure::<Trap>::new(move |_target, first, second| {
        let _entered = Entered::new(place)?;
        run(first, second)
    })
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
pub fn type_error(message: &str) -> JsValue {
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
pub fn microtask(task: impl FnOnce() -> Output<()> + 'static) {
    queue_microtask(&Closure::once_into_js(move || {
        let _entered = Entered::new(usize::MAX)?;
        task()
    }));
}

fn define(target: &JsValue, name: &JsValue, value: &JsValue, flags: &[&str]) -> Output<()> {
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
            Err(type_error(&format!(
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
