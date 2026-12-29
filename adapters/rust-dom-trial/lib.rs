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
    fn call(function: u32, this: u32, argument: u32) -> u32;
    /// Reads one property of a JavaScript object into slot 0.
    fn property(object: u32, name: *const u8, length: usize);
    /// A structured clone of a JavaScript value.
    fn copy(value: u32) -> u32;
    /// The JavaScript stack, into slot 0.
    fn stack();
}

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
    PAGE.with_borrow_mut(|page| {
        let mut text = |tag, text: String| {
            page.out.clear();
            page.out.extend(text.encode_utf16());
            [tag, page.out.as_ptr() as u32, page.out.len() as u32]
        };
        page.slots[0] = match result {
            Ok(Value::Undefined) => [UNDEFINED, 0, 0],
            Ok(Value::Null) => [NULL, 0, 0],
            Ok(Value::Bool(value)) => [BOOLEAN, u32::from(value), 0],
            Ok(Value::Number(value)) => {
                page.numbers[0] = value;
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
    fn call(&self, function: Callback, this: u32, argument: u32) -> bool {
        unsafe { call(function, this, argument) != 0 }
    }
    fn property(&self, object: u32, name: &str) -> Result<Value, String> {
        unsafe { property(object, name.as_ptr(), name.len()) }
        read(0)
    }
    fn copy(&self, value: u32) -> u32 {
        unsafe { copy(value) }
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
extern "C" fn absent(interface: usize, below: u32) {
    write(read(0).and_then(|name| match name {
        Value::Text(name) => dom::api::absent(interface, &name, below != 0),
        _ => Ok(Value::Undefined),
    }));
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
/// The document as evidence, in JSON.
#[unsafe(no_mangle)]
extern "C" fn report() {
    write(Ok(Value::Text(dom::report::report())));
}
