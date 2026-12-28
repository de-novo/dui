//! Synchronous, call-local handles preserve shared panel tables, insertion order and
//! JS number bits. No handle or borrowed memory survives a call.
use super::{channels, hex, near, over, round, tint};
#[path = "apple.rs"]
mod apple;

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
    fn same_colors(self, other: Js) -> bool {
        self.pair()
            .into_iter()
            .zip(other.pair())
            .all(|(a, b)| unsafe { equal(a, b) })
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
    fn pair(self) -> [Js; 2] {
        ["light", "dark"].map(|key| self.field(key))
    }
    fn colors(self) -> [String; 2] {
        self.pair().map(Js::text)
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
operation!(lookup, |f, id| case(f, id));
operation!(read_channels, |_f, a| {
    let out = Js::array();
    for (i, v) in channels(&a.text()).into_iter().enumerate() {
        out.set(Js::num(i as f64), Js::num(v.into()))
    }
    Ok(out)
});
operation!(is_near, |_f, a, b| Ok(
    if near(channels(&a.text()), channels(&b.text())) {
        Js(2)
    } else {
        Js(3)
    }
));
operation!(composite, |_f, a, b| Ok(Js::str(&hex(over(
    channels(&a.text()),
    channels(&b.text())
)))));
operation!(
    color,
    |f, token, id, name, field, under, opts| apple::color(f, token, id, name, field, under, opts)
);
operation!(add, |f, key, value| apple::add(f, key, value));
operation!(glyph, |f, name, shape| apple::glyph(f, name, shape));
operation!(text, |f, id| apple::text(f, id));
operation!(probe, |f, id, name, scene| apple::probe(f, id, name, scene));
operation!(system_token, |f, seen, under| Ok(apple::system_token(
    f, seen, under
)));
operation!(changed, |_f, usual, own, noise| apple::changed(
    usual,
    own,
    noise.n()
));
operation!(shades, |_f, colors, tints, options| apple::shades(
    colors, tints, options
));
