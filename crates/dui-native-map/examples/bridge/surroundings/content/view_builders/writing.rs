//! Model entries written close to how they read as JSON, and the measured
//! facts they are written from. Every design of the Android library and the
//! `compose` look share this.
use super::*;

/// What a model entry can hold.
pub(super) trait Value {
    fn js(self) -> Js;
}
impl Value for Js {
    fn js(self) -> Js {
        self
    }
}
impl Value for &str {
    fn js(self) -> Js {
        text(self)
    }
}
impl Value for String {
    fn js(self) -> Js {
        text(&self)
    }
}
impl Value for f64 {
    fn js(self) -> Js {
        numeric(self)
    }
}
impl Value for i32 {
    fn js(self) -> Js {
        numeric(f64::from(self))
    }
}
impl Value for bool {
    fn js(self) -> Js {
        boolean(self)
    }
}
/// Adds what a list holds to another. The host refuses a missing one.
pub(super) fn spill(out: Js, from: Js) {
    for one in entries(from) {
        append(out, one)
    }
}
/// An object or a list of the model, or any other value. `..value` copies what another one
/// holds, and a key in brackets is calculated.
macro_rules! js {
    ({ $($body:tt)* }) => {{
        let out = fresh();
        js!(@put out; $($body)* ,);
        out
    }};
    ([ $($body:tt)* ]) => {{
        let out = array();
        js!(@add out; $($body)* ,);
        out
    }};
    (@put $out:ident; $(,)*) => {};
    (@put $out:ident; .. $from:expr, $($rest:tt)*) => {
        assign($out, Value::js($from));
        js!(@put $out; $($rest)*)
    };
    (@put $out:ident; [$key:expr] : { $($value:tt)* }, $($rest:tt)*) => {
        set($out, Value::js($key), js!({ $($value)* }));
        js!(@put $out; $($rest)*)
    };
    (@put $out:ident; [$key:expr] : $value:expr, $($rest:tt)*) => {
        set($out, Value::js($key), Value::js($value));
        js!(@put $out; $($rest)*)
    };
    (@put $out:ident; $key:ident : { $($value:tt)* }, $($rest:tt)*) => {
        set($out, text(stringify!($key)), js!({ $($value)* }));
        js!(@put $out; $($rest)*)
    };
    (@put $out:ident; $key:ident : [ $($value:tt)* ], $($rest:tt)*) => {
        set($out, text(stringify!($key)), js!([ $($value)* ]));
        js!(@put $out; $($rest)*)
    };
    (@put $out:ident; $key:ident : $value:expr, $($rest:tt)*) => {
        set($out, text(stringify!($key)), Value::js($value));
        js!(@put $out; $($rest)*)
    };
    (@add $out:ident; $(,)*) => {};
    (@add $out:ident; .. $from:expr, $($rest:tt)*) => {
        spill($out, Value::js($from));
        js!(@add $out; $($rest)*)
    };
    (@add $out:ident; { $($value:tt)* }, $($rest:tt)*) => {
        append($out, js!({ $($value)* }));
        js!(@add $out; $($rest)*)
    };
    (@add $out:ident; [ $($value:tt)* ], $($rest:tt)*) => {
        append($out, js!([ $($value)* ]));
        js!(@add $out; $($rest)*)
    };
    (@add $out:ident; $value:expr, $($rest:tt)*) => {
        append($out, Value::js($value));
        js!(@add $out; $($rest)*)
    };
    ($value:expr) => { Value::js($value) };
}
pub(super) use js;

/// A rule: the conditions, and what they change.
macro_rules! on {
    ($conditions:tt, $style:tt) => {
        rule(js!($conditions), js!($style))
    };
}
pub(super) use on;

pub(super) const ROUND: f64 = 9999.;

/// The measured case reader. Missing records fail as they do in the host.
#[derive(Clone, Copy)]
pub(super) struct Facts(pub(super) Js);
impl Facts {
    pub(super) fn ask(self, key: &str, args: &[Js]) -> Outcome {
        facts::call(self.0, key, args)
    }
    pub(super) fn size(self, id: &str) -> Outcome {
        self.ask("size", &[text(id)])
    }
    pub(super) fn label(self, id: &str, index: u32) -> Outcome {
        self.ask("label", &[text(id), numeric(f64::from(index))])
    }
    pub(super) fn frame(self, id: &str, index: u32) -> Outcome {
        Ok(need(self.label(id, index)?, "frame"))
    }
    pub(super) fn view(self, id: &str, name: &str, index: u32) -> Outcome {
        self.ask("view", &[text(id), text(name), numeric(f64::from(index))])
    }
    pub(super) fn node(self, id: &str, name: &str) -> Outcome {
        self.ask("node", &[text(id), text(name)])
    }
    pub(super) fn image(self, id: &str, name: &str) -> Outcome {
        self.ask("drawable", &[text(id), text(name), text("image")])
    }
    pub(super) fn probe(self, id: &str, name: &str) -> Outcome {
        self.ask("probe", &[text(id), text(name)])
    }
    pub(super) fn elevation(self, id: &str) -> Outcome {
        self.ask("elevation", &[text(id)])
    }
    /// The part of a sampled line in one color: where it starts and how long it is.
    pub(super) fn run(self, id: &str, name: &str, color: &str) -> Outcome {
        self.ask("run", &[text(id), text(name), text(color)])
    }
    pub(super) fn corner(self, id: &str) -> Outcome {
        self.ask("corner", &[text(id)])
    }
    pub(super) fn case(self, id: &str) -> Outcome {
        self.ask("case", &[text(id)])
    }
    pub(super) fn paint(self, id: &str, place: &str, color: &str) -> Outcome {
        self.ask("paint", &[text(id), text(place), text(color)])
    }
    pub(super) fn ink(self, id: &str, color: &str, index: u32) -> Outcome {
        self.ask(
            "textColor",
            &[text(id), text(color), numeric(f64::from(index))],
        )
    }
}

pub(super) fn need(value: Js, key: &str) -> Js {
    strict_get(value, text(key))
}
/// Reads a chain of keys, each of which fails on a missing owner as in the host.
pub(super) trait Strict {
    fn need(self, key: &str) -> Js;
}
impl Strict for Js {
    fn need(self, key: &str) -> Js {
        need(self, key)
    }
}
/// An entry of a measured run. A missing or a null run is refused.
pub(super) fn taken(run: Js, index: u32) -> Outcome {
    if absent(run) {
        let what = if null(run) {
            "object null"
        } else {
            "undefined"
        };
        let why = format!("{what} is not iterable (cannot read property Symbol(Symbol.iterator))");
        return Err(single(port("typeError"), text(&why))?);
    }
    Ok(at(run, index))
}
pub(super) fn number(value: Js, key: &str) -> f64 {
    as_number(need(value, key))
}
pub(super) fn helper(name: &str, a: Js, b: Js, c: Js, d: Js) -> Outcome {
    material::apply(name, a, b, c, d)
}
/// The entries of several lists in one.
pub(super) fn joined(lists: &[Js]) -> Js {
    let out = array();
    for &one in lists {
        extend_array(out, one)
    }
    out
}
pub(super) fn listed(value: Js) -> Js {
    if absent(value) { array() } else { value }
}
pub(super) fn change(target: Js, key: &str) -> Js {
    if absent(target.need(key)) {
        put(target, key, array())
    }
    target.need(key)
}
pub(super) fn style_of(root: Js, name: &str) -> Outcome {
    Ok(need(named(root, name)?, "style"))
}
pub(super) fn named(root: Js, name: &str) -> Outcome {
    part(root, text(name))
}
pub(super) fn restyled(target: Js, style: Js) {
    put(target, "style", spread(target.need("style"), style))
}
pub(super) fn remove(target: Js, key: &str) -> Result<(), Js> {
    pair(port("remove"), target, text(key)).map(|_| ())
}
pub(super) fn extended(from: Js, edit: impl FnOnce(Js, Js) -> Result<(), Js>) -> Outcome {
    let entry = clone_value(from)?;
    put(entry, "source", text("measured"));
    edit(entry, entry.need("root"))?;
    Ok(entry)
}
pub(super) fn agrees(expected: impl Value, seen: impl Value, what: &str) -> Outcome {
    helper("agrees", expected.js(), seen.js(), text(what), NONE)
}
pub(super) fn label(name: &str, kind: &str, style: Js) -> Outcome {
    helper("text", text(name), text(kind), style, NONE)
}
pub(super) fn icon(size: impl Value, name: &str) -> Outcome {
    helper("icon", size.js(), text(name), NONE, NONE)
}
pub(super) fn own_view() -> Outcome {
    helper("own", NONE, NONE, NONE, NONE)
}
/// How opaque the ripple is on an accent color and on a plain ground.
pub(super) fn on_color() -> Outcome {
    helper("onColor", NONE, NONE, NONE, NONE)
}
pub(super) fn on_surface() -> Outcome {
    helper("onSurface", NONE, NONE, NONE, NONE)
}
pub(super) fn layers(ink: &str, shares: Js, style: Js) -> Outcome {
    helper("layers", text(ink), shares, style, NONE)
}
pub(super) fn recolored(parts: Js, when: Js, ink: &str, shares: Js) -> Outcome {
    helper("recolored", parts, when, text(ink), shares)
}
/// `ink` as opaque as the ripple of `state`.
pub(super) fn wash(ink: &str, shares: Js, state: &str) -> String {
    format!("{ink}/{}", string_value(shares.need(state)))
}
/// The entries of a list that a method of the host would walk. A missing list names it.
pub(super) fn each(list: Js, method: &str) -> impl DoubleEndedIterator<Item = Js> + use<> {
    need(list, method);
    entries(list)
}
/// The entries that a check keeps, or nothing if the list has none.
pub(super) fn kept(list: Js, keep: impl Fn(Js) -> bool) -> Js {
    let out = array();
    for one in each(list, "filter").filter(|&one| keep(one)) {
        append(out, one)
    }
    out
}
pub(super) fn found(list: Js, is: impl Fn(Js) -> bool) -> Js {
    each(list, "find").find(|&one| is(one)).unwrap_or(NONE)
}
/// Whether a rule has a condition.
pub(super) fn when_has(rule: Js, condition: &str) -> bool {
    includes(rule.need("if"), text(condition))
}
pub(super) fn is_named(one: Js, name: &str) -> bool {
    equal(one.need("name"), text(name))
}
/// All of an object but some keys.
pub(super) fn without(from: Js, names: &[&str]) -> Js {
    let out = fresh();
    for key in entries(keys(from)) {
        if !names.contains(&string_value(key).as_str()) {
            set(out, key, get(from, key))
        }
    }
    out
}
/// A number as the host writes it into a text.
pub(super) fn shown(value: f64) -> String {
    string_value(numeric(value))
}
/// Rounds to the nearest `1 / parts`, with a half up.
pub(super) fn rounded(value: f64, parts: f64) -> f64 {
    facts::whole(value * parts) / parts
}
/// A length that follows a number of the control.
pub(super) fn amount(of: &str, plus: impl Value) -> Outcome {
    helper("amount", text(of), plus.js(), NONE, NONE)
}
pub(super) fn centred() -> Js {
    js!({ alignItems: "center", justifyContent: "center" })
}
/// How opaque the ground of a layer is, as its color says it.
pub(super) fn share_of(layer: Js) -> String {
    let color = layer.need("style").need("background");
    need(color, "split");
    let color = string_value(color);
    color.split('/').nth(1).unwrap_or("undefined").to_owned()
}
/// The builders of some kinds of a design, which the registry calls by name.
pub(super) fn builders(design: &str, kinds: &[&str]) -> Outcome {
    let out = fresh();
    for kind in kinds {
        let builder = single(port("bind"), text(&format!("{design}-{kind}")))?;
        put(out, kind, builder)
    }
    Ok(out)
}
