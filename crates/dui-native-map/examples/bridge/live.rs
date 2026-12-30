//! Project the resolved model onto live SDK arguments. No JS reference or
//! borrowed string outlives a synchronous invocation. Slot 0 is undefined.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct Js(u32);
const NONE: Js = Js(0);

#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn fresh() -> Js;
    safe fn array() -> Js;
    safe fn append(list: Js, item: Js);
    safe fn keys(object: Js) -> Js;
    safe fn length(array: Js) -> u32;
    safe fn at(array: Js, index: u32) -> Js;
    safe fn get(object: Js, key: Js) -> Js;
    safe fn strict_get(object: Js, key: Js) -> Js;
    safe fn set(object: Js, key: Js, value: Js);
    safe fn own(object: Js, key: Js) -> bool;
    safe fn has(object: Js, key: Js) -> bool;
    safe fn equal(a: Js, b: Js) -> bool;
    safe fn truth(v: Js) -> bool;
    safe fn null(v: Js) -> bool;
    safe fn finite(value: Js) -> bool;
    safe fn is_array(value: Js) -> bool;
    safe fn boolean(value: bool) -> Js;
    safe fn numeric(n: f64) -> Js;
    safe fn copy(v: Js) -> Js;
    safe fn spread(first: Js, second: Js) -> Js;
    fn string(ptr: *const u8, len: usize) -> Js;
    fn constant(ptr: *const u8, len: usize) -> Js;
}
unsafe extern "C" {
    // The linker puts these at the two ends of the static data. No text there
    // ever changes, because the module keeps none in a mutable static.
    static __global_base: u8;
    static __data_end: u8;
}
fn text(s: &str) -> Js {
    let fixed = (&raw const __global_base)..(&raw const __data_end);
    // The host reads this exact immutable byte range during the call. It may
    // keep the string of a literal, whose address always means the same text.
    unsafe {
        if fixed.contains(&s.as_ptr()) {
            constant(s.as_ptr(), s.len())
        } else {
            string(s.as_ptr(), s.len())
        }
    }
}
fn object<const N: usize>(fields: [(&str, Js); N]) -> Js {
    let out = fresh();
    for (k, v) in fields {
        set(out, text(k), v)
    }
    out
}
fn list(items: &[Js]) -> Js {
    let out = array();
    for &item in items {
        append(out, item)
    }
    out
}
fn wrap(v: Js) -> Js {
    object([("value", v)])
}
impl Js {
    fn field(self, key: &str) -> Self {
        get(self, text(key))
    }
    fn yes(self, key: &str) -> bool {
        truth(self.field(key))
    }
    fn is(self, key: &str, s: &str) -> bool {
        equal(self.field(key), text(s))
    }
    fn fields(self) -> impl Iterator<Item = Js> {
        let names = keys(self);
        (0..length(names)).map(move |i| at(names, i))
    }
    fn unwrapped(self) -> Self {
        if has(self, text("value")) {
            self.field("value")
        } else {
            self
        }
    }
}
#[path = "collection.rs"]
mod collection;

#[path = "tints.rs"]
mod tints;

#[path = "content_items.rs"]
mod content_items;
#[path = "value_cases/mod.rs"]
mod value_cases;
