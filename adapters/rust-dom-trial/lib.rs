//! The WebAssembly entry of the Rust DOM trial (issue 2713). Not on any default path.
//! The DOM has only the APIs that one recorded screen calls. Any other API fails with its name.
/// dui's own HTML parser. It needs only the standard library.
#[path = "../../crates/dui-core/src"]
#[allow(dead_code)]
mod parser {
    pub mod html_entities;
    pub mod html_parser;
    pub mod html_tokenizer;
}
pub(crate) use parser::{html_entities, html_parser, html_tokenizer};

mod dom;

use dom::value::{Callback, Host, Value};
use std::cell::RefCell;

/// Largest text that crosses in one call, in UTF-16 units, shared by all arguments of the call.
const UNITS: usize = 1 << 19;
const SLOTS: usize = 6;

#[link(wasm_import_module = "host")]
unsafe extern "C" {
    /// Calls a JavaScript function that the page gave. 1 if it returned `false`. Its exception
    /// is the host's to report.
    /// The arguments are in the slots. `this` is a handle, or `NOTHING`.
    fn call(function: u32, this: u32, count: usize) -> u32;
    /// Reads one property of a JavaScript object into slot 0.
    fn property(object: u32, name: *const u8, length: usize);
    /// A structured clone of a JavaScript value.
    fn copy(value: u32) -> u32;
    /// The JavaScript stack, into slot 0.
    fn stack();
    /// The text of a file of the build, into slot 0. Null if there is none.
    fn file(path: *const u8, length: usize);
}
const NOTHING: u32 = u32::MAX;

struct Page {
    slots: Vec<[u32; 3]>,
    numbers: Vec<f64>,
    units: Vec<u16>,
    out: Vec<u16>,
}

thread_local! {
    static PAGE: RefCell<Page> = const { RefCell::new(Page { slots: Vec::new(), numbers: Vec::new(), units: Vec::new(), out: Vec::new() }) };
}

const UNDEFINED: u32 = 0;
const NULL: u32 = 1;
const BOOLEAN: u32 = 2;
const NUMBER: u32 = 3;
const TEXT: u32 = 4;
/// An object of this DOM: its handle and its interface.
const OBJECT: u32 = 5;
/// A JavaScript value that the host keeps.
const HELD: u32 = 6;
const FAILED: u32 = 7;

fn read(slot: usize) -> Result<Value, String> {
    PAGE.with_borrow(|page| {
        let [tag, a, b] = page.slots[slot];
        Ok(match tag {
            UNDEFINED => Value::Undefined,
            NULL => Value::Null,
            BOOLEAN => Value::Bool(a != 0),
            NUMBER => Value::Number(page.numbers[slot]),
            TEXT => Value::Text(
                String::from_utf16(&page.units[a as usize..(a + b) as usize])
                    .map_err(|_| "text with a lone surrogate is not built".to_owned())?,
            ),
            OBJECT => Value::Object(a),
            _ => Value::Held(a),
        })
    })
}

fn write(result: Result<Value, String>) {
    write_at(0, result);
}
/// Only one text can cross at a time.
fn write_at(slot: usize, result: Result<Value, String>) {
    PAGE.with_borrow_mut(|page| {
        let mut text = |tag, text: String| {
            page.out.clear();
            page.out.extend(text.encode_utf16());
            [tag, page.out.as_ptr() as u32, page.out.len() as u32]
        };
        page.slots[slot] = match result {
            Ok(Value::Undefined) => [UNDEFINED, 0, 0],
            Ok(Value::Null) => [NULL, 0, 0],
            Ok(Value::Bool(value)) => [BOOLEAN, u32::from(value), 0],
            Ok(Value::Number(value)) => {
                page.numbers[slot] = value;
                [NUMBER, 0, 0]
            }
            Ok(Value::Text(value)) => text(TEXT, value),
            Ok(Value::Object(id)) => [OBJECT, id, dom::interface_of(id)],
            Ok(Value::Held(id)) => [HELD, id, 0],
            Err(message) => text(FAILED, message),
        };
    });
}

struct JavaScript;
impl Host for JavaScript {
    fn call(&self, function: Callback, this: Option<u32>, arguments: &[Value]) -> bool {
        for (slot, argument) in arguments.iter().enumerate() {
            write_at(slot, Ok(argument.clone()));
        }
        unsafe { call(function, this.unwrap_or(NOTHING), arguments.len()) != 0 }
    }
    fn property(&self, object: u32, name: &str) -> Result<Value, String> {
        unsafe { property(object, name.as_ptr(), name.len()) }
        read(0)
    }
    fn copy(&self, value: u32) -> u32 {
        unsafe { copy(value) }
    }
    fn file(&self, path: &str) -> Option<String> {
        unsafe { file(path.as_ptr(), path.len()) }
        match read(0) {
            Ok(Value::Text(text)) => Some(text),
            _ => None,
        }
    }
    fn stack(&self) -> String {
        unsafe { stack() }
        match read(0) {
            Ok(Value::Text(text)) => text,
            _ => String::new(),
        }
    }
}

/// Prepares the transfer buffers. Returns nothing: the addresses follow by name.
#[unsafe(no_mangle)]
extern "C" fn setup() {
    PAGE.set(Page {
        slots: vec![[0; 3]; SLOTS],
        numbers: vec![0.0; SLOTS],
        units: vec![0; UNITS],
        out: Vec::with_capacity(256),
    });
    dom::use_host(&JavaScript);
}
#[unsafe(no_mangle)]
extern "C" fn slots() -> *const u32 {
    PAGE.with_borrow(|page| page.slots.as_ptr().cast())
}
#[unsafe(no_mangle)]
extern "C" fn numbers() -> *const f64 {
    PAGE.with_borrow(|page| page.numbers.as_ptr())
}
#[unsafe(no_mangle)]
extern "C" fn units() -> *const u16 {
    PAGE.with_borrow(|page| page.units.as_ptr())
}
#[unsafe(no_mangle)]
extern "C" fn unit_count() -> usize {
    UNITS
}

/// The interfaces and members, for the host to define. See `dom::api::describe`.
#[unsafe(no_mangle)]
extern "C" fn describe() {
    write(Ok(Value::Text(dom::api::describe())));
}
#[unsafe(no_mangle)]
extern "C" fn interface(id: u32) -> u32 {
    dom::interface_of(id)
}
/// Slot 0 has the document, slot 1 its address.
#[unsafe(no_mangle)]
extern "C" fn open() {
    write(both(dom::open));
}
/// Slot 0 has the key, slot 1 the value of one session entry.
#[unsafe(no_mangle)]
extern "C" fn seed() {
    write(both(dom::seed));
}
fn both(run: fn(&str, &str) -> Result<Value, String>) -> Result<Value, String> {
    match (read(0)?, read(1)?) {
        (Value::Text(a), Value::Text(b)) => run(&a, &b),
        _ => Err("two texts expected".into()),
    }
}
/// One call of the page. `this` is a handle.
#[unsafe(no_mangle)]
extern "C" fn invoke(member: usize, this: u32, count: usize) {
    let arguments: Result<Vec<_>, _> = (0..count.min(SLOTS)).map(read).collect();
    write(arguments.and_then(|arguments| dom::api::invoke(member, this, &arguments)));
}
/// Slot 0 has a name that no member has. Fails if a web page would find it.
#[unsafe(no_mangle)]
extern "C" fn absent(interface: usize, handle: u32) {
    let handle = (handle != NOTHING).then_some(handle);
    write(name().and_then(|name| dom::api::absent(interface, handle, &name)));
}
/// Slot 0 has the name of an `in` check.
#[unsafe(no_mangle)]
extern "C" fn exists(interface: usize) {
    write(name().and_then(|name| dom::api::exists(interface, &name)));
}
/// Slot 0 has a name that no setter has, slot 1 its new value. True if the DOM took it.
#[unsafe(no_mangle)]
extern "C" fn assign(handle: u32) {
    write(name().and_then(|name| dom::api::assign(handle, &name, &read(1)?)));
}
fn name() -> Result<String, String> {
    match read(0)? {
        Value::Text(name) => Ok(name),
        _ => Err("a name expected".into()),
    }
}
/// Milliseconds since the page started.
#[unsafe(no_mangle)]
extern "C" fn now() -> f64 {
    dom::now()
}
/// Runs the next queued task. True while there was one.
#[unsafe(no_mangle)]
extern "C" fn task() {
    write(dom::task());
}
/// Slot 0 has an address like `@1.2.1`: the element children from the root element down.
#[unsafe(no_mangle)]
extern "C" fn click() {
    write(read(0).and_then(|address| match address {
        Value::Text(address) => dom::click(&address),
        _ => Err("an address expected".into()),
    }));
}
/// The document as evidence, in JSON. Slot 0 has the addresses of the loaded modules, one in each
/// line.
#[unsafe(no_mangle)]
extern "C" fn report() {
    write(name().map(|modules| Value::Text(dom::report::report(&modules))));
}
