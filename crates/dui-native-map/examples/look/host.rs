//! Synchronous, call-local handles preserve shared panel tables, insertion order and
//! JS number bits. No handle or borrowed memory survives a call.
use super::{round, tint};
use dui_native_map::foundation::fact::FactValue as F;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct Js(u32);

#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    fn get(value: Js, key: Js) -> Js;
    fn put(value: Js, key: Js, item: Js);
    fn keys(value: Js) -> Js;
    fn object() -> Js;
    fn array() -> Js;
    fn number(value: f64) -> Js;
    fn numeric(value: Js) -> f64;
    fn truth(value: Js) -> bool;
    fn kind(value: Js) -> u32;
    fn literal(ptr: *const u8, len: usize) -> Js;
    fn equal(a: Js, b: Js) -> bool;
    fn string(ptr: *const u8, len: usize) -> Js;
    fn length(value: Js) -> usize;
    fn copy_bytes(value: Js, ptr: *mut u8, len: usize);
    fn failure(value: Js);
}

// The paired TS imports only index this call's handle table. String transfers
// copy exactly the byte length negotiated synchronously with the host.
impl Js {
    const UNDEFINED: Self = Self(0);
    const NULL: Self = Self(1);
    fn object() -> Self {
        unsafe { object() }
    }
    fn array() -> Self {
        unsafe { array() }
    }
    fn num(n: f64) -> Self {
        unsafe { number(n) }
    }
    fn n(self) -> f64 {
        unsafe { numeric(self) }
    }
    fn yes(self) -> bool {
        unsafe { truth(self) }
    }
    fn kind(self) -> u32 {
        unsafe { kind(self) }
    }
    fn str(text: &str) -> Self {
        unsafe { string(text.as_ptr(), text.len()) }
    }
    fn text(self) -> String {
        let mut buf = vec![0; unsafe { length(self) }];
        unsafe { copy_bytes(self, buf.as_mut_ptr(), buf.len()) };
        String::from_utf8(buf).unwrap_or_default()
    }
    fn at(self, key: Self) -> Self {
        unsafe { get(self, key) }
    }
    fn literal(text: &'static str) -> Self {
        unsafe { literal(text.as_ptr(), text.len()) }
    }
    fn field(self, name: &'static str) -> Self {
        self.at(Self::literal(name))
    }
    fn set(self, key: Self, v: Self) {
        unsafe { put(self, key, v) }
    }
    fn write(self, key: &'static str, v: Self) {
        self.set(Self::literal(key), v)
    }
    fn items(self) -> impl DoubleEndedIterator<Item = Js> + ExactSizeIterator {
        (0..self.field("length").n() as usize).map(move |i| self.at(Self::num(i as f64)))
    }
    fn keys(self) -> impl Iterator<Item = Js> {
        unsafe { keys(self) }.items()
    }
    fn copy(self) -> Self {
        let out = Self::object();
        for key in self.keys() {
            out.set(key, self.at(key))
        }
        out
    }
}
fn pair([light, dark]: [Js; 2]) -> Js {
    let out = Js::object();
    out.write("light", light);
    out.write("dark", dark);
    out
}
type Reply = Result<Js, String>;
fn case(facts: Js, id: Js) -> Reply {
    let found = facts.field("cases").at(id);
    if !found.yes() {
        return Err(format!("no measured case {}", id.text()));
    }
    Ok(found)
}
// Export named functions rather than duplicating an operation-number table in Node.
// The receiver and arguments occupy slots 4 through 10 after the four JS constants.
macro_rules! operation {
    ($name:ident, |$($param:ident),*| $body:expr) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn $name() -> u32 {
            let mut args = (4..).map(Js);
            $(let $param = args.next().expect("unbounded arguments");)*
            finish($body)
        }
    };
}
fn finish(result: Reply) -> u32 {
    match result {
        Ok(v) => v.0,
        Err(reason) => {
            unsafe { failure(Js::str(&reason)) };
            0
        }
    }
}
#[path = "gtk/host.rs"]
mod gtk_bindings;
operation!(lookup, |f, id| case(f, id));
operation!(changed, |_f, usual, own, noise| input_fact(usual)
    .and_then(|usual| tint::changed(&usual, &input_fact(own)?, noise.n()))
    .and_then(|colors| transfer(&colors)));
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    fn stringify(value: Js) -> Js;
    fn parse(value: Js) -> Js;
}
fn transfer(value: &F) -> Result<Js, String> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    Ok(unsafe { parse(Js::str(&text)) })
}
fn mac_reason(one: Js) -> Option<&'static str> {
    super::selection::reason(&one.field("kind").text(), &one.field("variant").text())
}

operation!(mac_reason_for, |_f, one| Ok(
    mac_reason(one).map_or(Js::UNDEFINED, Js::literal)
));
fn input_fact(input: Js) -> Result<F, String> {
    serde_json::from_str(&unsafe { stringify(input) }.text()).map_err(|e| e.to_string())
}

#[path = "table_host.rs"]
mod table_host;
