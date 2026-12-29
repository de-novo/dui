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
    safe fn required(object: Js, key: Js) -> Js;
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
#[path = "gtk/host.rs"]
mod gtk_bindings;
#[path = "marks_host.rs"]
mod mark_bindings;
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
// Only the requested parts of a case cross the boundary. Registration
// still targets the same JS objects as the other builders, including panel twins.
use super::builders::{self, Measurements};
use dui_native_map::foundation::fact::FactValue as F;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    fn stringify(value: Js) -> Js;
    fn parse(value: Js) -> Js;
}
fn transfer(value: &F) -> Result<Js, String> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    Ok(unsafe { parse(Js::str(&text)) })
}
impl Measurements for Js {
    fn missing_property(&self, key: &str) -> String {
        // Let the actual host throw the property access TypeError.
        required(Js::UNDEFINED, Js::str(key));
        unreachable!("reading a property of undefined must throw")
    }
    fn inactive_token(&self, key: &str, twin: &str) {
        self.field("inactive").set(Js::str(key), Js::str(twin))
    }
    fn panel_tint(&self, token: &str, id: &str, name: &str) -> Result<String, String> {
        let color = self.panel_color(token, id, name, None, true)?;
        self.field("tokens")
            .at(Js::str(token))
            .write("author", Js::literal("accentColor"));
        Ok(color)
    }
    fn panel_color(
        &self,
        token: &str,
        id: &str,
        name: &str,
        field: Option<&str>,
        apart: bool,
    ) -> Result<String, String> {
        // A phone panel has no inactive window. A separate token must also
        // bypass the system palette, even if its measured pair matches.
        let view = Js::object();
        for key in ["tokens", "inactive", "cases"] {
            view.write(key, self.field(key));
        }
        if !apart {
            view.write("system", self.field("system"));
        }
        let opts = Js::object();
        opts.write("inactive", Js(3));
        apple::color(
            view,
            Js::str(token),
            Js::str(id),
            Js::str(name),
            field.map_or(Js::UNDEFINED, Js::str),
            Js::UNDEFINED,
            opts,
        )
        .map(Js::text)
    }
    fn appkit_window(&self) -> Result<[String; 2], String> {
        Ok(self.field("colors").field("windowBackgroundColor").colors())
    }
    fn unique_glyph(&self, key: &str, shape: F) -> Result<(), String> {
        apple::glyph(*self, Js::str(key), transfer(&shape)?)?;
        Ok(())
    }
    fn mark_color(
        &self,
        token: &str,
        id: &str,
        key: &str,
        under: Option<&F>,
    ) -> Result<String, String> {
        let token = Js::str(token);
        let system = self.field("system");
        if under.is_none() {
            self.write("system", Js::NULL);
        }
        let color = apple::color(
            *self,
            token,
            Js::str(id),
            Js::str(key),
            Js::literal("color"),
            under.map(transfer).transpose()?.unwrap_or(Js::UNDEFINED),
            Js::UNDEFINED,
        )?;
        if under.is_none() {
            self.write("system", system);
            self.field("tokens")
                .at(token)
                .write("author", Js::literal("accentColor"));
        }
        Ok(color.text())
    }
    fn glyph(&self, key: &str, shape: F) -> Result<(), String> {
        let name = Js::str(key);
        if !self.field("glyphs").at(name).yes() {
            apple::glyph(*self, name, transfer(&shape)?)?;
        }
        Ok(())
    }
    fn system_tint(&self) -> Result<(F, String), String> {
        let system = self.field("system");
        let json = unsafe { stringify(system.field("tokens").field("tint")) }.text();
        let tint = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        Ok((tint, system.field("window").field("light").text()))
    }
    fn decoration_color(&self) -> Result<String, String> {
        let view = Js::object();
        for name in ["tokens", "inactive", "cases"] {
            view.write(name, self.field(name))
        }
        let key = Js::literal("calendarDecoration");
        let none = Js::UNDEFINED;
        let name = apple::color(
            view,
            key,
            Js::literal("calendar.dots"),
            Js::literal("dot.medium"),
            Js::literal("color"),
            none,
            none,
        )?;
        let own = view.field("tokens").at(key);
        let system = self.field("system");
        let fill = system.field("tokens").field("systemFill");
        for scheme in ["light", "dark"] {
            let color = channels(&fill.field(scheme).text());
            let window = channels(&system.field("window").field(scheme).text());
            if !near(over(color, window), channels(&own.field(scheme).text())) {
                return Err(format!(
                    "calendarDecoration is not systemFill in the {scheme}"
                ));
            }
        }
        for k in ["light", "dark", "source"] {
            own.write(k, fill.field(k))
        }
        own.write("author", Js::literal("color"));
        Ok(name.text())
    }
    fn case(&self, id: &str, paths: &[&str]) -> Result<F, String> {
        self.labeled_case(id, paths, &[])
    }
    fn labeled_case(&self, id: &str, paths: &[&str], labels: &[&str]) -> Result<F, String> {
        let found = case(*self, Js::str(id))?;
        let selected = Js::object();
        for path in paths {
            let mut source = found;
            let mut destination = selected;
            let mut keys = path.split('/').peekable();
            while let Some(name) = keys.next() {
                let key = Js::str(name);
                source = source.at(key);
                if keys.peek().is_none() {
                    destination.set(key, source);
                    break;
                }
                if destination.at(key) == Js::UNDEFINED {
                    destination.set(key, Js::object())
                }
                destination = destination.at(key);
            }
        }
        // A month has up to six rows of full labels. Copy only the words
        // used by this measurement, preserving their original order.
        if !labels.is_empty() {
            let wanted = Js::object();
            for name in labels {
                wanted.set(Js::str(name), Js::num(1.));
            }
            let words = Js::array();
            for word in found.field("parts").field("labels").items() {
                if wanted.at(word.field("text")).yes() {
                    words.set(words.field("length"), word);
                }
            }
            let parts = Js::object();
            parts.write("labels", words);
            selected.write("parts", parts);
        }
        let json = unsafe { stringify(selected) }.text();
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }
    fn color(&self, token: &str, id: &str, probe: &str) -> Result<String, String> {
        let none = Js::UNDEFINED;
        apple::color(
            *self,
            Js::str(token),
            Js::str(id),
            Js::str(probe),
            none,
            none,
            none,
        )
        .map(Js::text)
    }
    fn ink_of_mac(&self) -> Result<String, String> {
        Ok(self.field("inkOfMac").text())
    }
    fn system_background(&self) -> Result<String, String> {
        let tokens = self.field("system").field("tokens");
        if !tokens.field("label").yes() {
            return Err("the wheel's rows need the label color".to_owned());
        }
        Ok(tokens.field("systemBackground").field("light").text())
    }
    fn color_field(
        &self,
        token: &str,
        id: &str,
        name: &str,
        field: &str,
    ) -> Result<String, String> {
        let none = Js::UNDEFINED;
        apple::color(
            *self,
            Js::str(token),
            Js::str(id),
            Js::str(name),
            Js::str(field),
            none,
            none,
        )
        .map(Js::text)
    }
    fn tint(&self, token: &str, id: &str, probe: &str) -> Result<String, String> {
        let view = Js::object();
        for name in ["tokens", "inactive", "cases"] {
            view.write(name, self.field(name))
        }
        let key = Js::str(token);
        let none = Js::UNDEFINED;
        let color = apple::color(view, key, Js::str(id), Js::str(probe), none, none, none)?;
        self.field("tokens")
            .at(key)
            .write("author", Js::literal("accentColor"));
        Ok(color.text())
    }
    fn add(&self, token: &str, entry: F) -> Result<(), String> {
        apple::add(*self, Js::str(token), transfer(&entry)?)?;
        Ok(())
    }
    fn ink(&self, token: &str, color: &F) -> Result<String, String> {
        let tokens = self.field("system").field("tokens");
        let entry = transfer(color)?;
        if let Some(key) = tokens.keys().find(|&key| tokens.at(key).same_colors(entry)) {
            return Ok(format!("${}", key.text()));
        }
        entry.write("source", Js::literal("measured"));
        apple::add(*self, Js::str(token), entry)?;
        Ok(format!("${token}"))
    }
    fn register_glyph(&self, key: &str, shape: F) -> Result<(), String> {
        apple::glyph(*self, Js::str(key), transfer(&shape)?)?;
        Ok(())
    }
}
operation!(build_control, |f, kind| builders::build(&f, &kind.text())
    .and_then(|entry| transfer(&entry)));

fn mac_reason(one: Js) -> Option<&'static str> {
    super::selection::reason(&one.field("kind").text(), &one.field("variant").text())
}

// Keep both enumeration orders. An answer from the phone replaces the entire
// Catalyst case, so do not traverse and recolor the discarded measurement.
fn sources(mac: Js, phone: Js) -> Js {
    let answered = Js::object();
    for id in phone.keys() {
        let one = phone.at(id);
        if mac_reason(one).is_none() {
            answered.set(id, one)
        }
    }
    let inherited = Js::object();
    for id in mac.keys() {
        if answered.at(id) == Js::UNDEFINED {
            inherited.set(id, mac.at(id))
        }
    }
    let out = Js::object();
    out.write("answered", answered);
    out.write("inherited", inherited);
    out
}
operation!(mac_reason_for, |_f, one| Ok(
    mac_reason(one).map_or(Js::UNDEFINED, Js::literal)
));
operation!(case_sources, |_f, mac, phone| Ok(sources(mac, phone)));

// Only opaque system colors can be identified from a picture without knowing
// the window behind the panel. Retain references to the original token pairs.
operation!(panel_system, |facts| {
    let system = facts.field("system");
    let copy = Js::object();
    for key in system.keys() {
        copy.set(key, system.at(key));
    }
    let tokens = system.field("tokens");
    let opaque = Js::object();
    for key in tokens.keys() {
        let pair = tokens.at(key);
        if ["light", "dark"]
            .iter()
            .all(|scheme| pair.field(scheme).field("length").n() == 7.)
        {
            opaque.set(key, pair);
        }
    }
    copy.write("tokens", opaque);
    Ok(copy)
});

operation!(panel_table, |f| builders::panel_table(&f)
    .and_then(|table| transfer(&table)));
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn invoke(callback: Js, args: Js) -> Js;
}
fn array_of<const N: usize>(items: [Js; N]) -> Js {
    let array = Js::array();
    for entry in items {
        array.set(array.field("length"), entry);
    }
    array
}
operation!(control_registry, |bindings, factory| {
    let rows = Js::array();
    for &(kind, binding) in builders::CONTROLS {
        let key = Js::literal(kind);
        let builder = if binding.is_empty() {
            invoke(factory, array_of([key]))
        } else {
            bindings.field(binding)
        };
        rows.set(rows.field("length"), array_of([key, builder]));
    }
    Ok(rows)
});

#[path = "scenes.rs"]
mod scenes;
operation!(phone_scenes, |_f, phone, mac| Ok(scenes::merge(phone, mac)));

operation!(appkit_control, |f, kind| builders::appkit::build(
    &f,
    &kind.text()
)
.and_then(|entry| transfer(&entry)));
#[path = "inactive_host.rs"]
mod inactive_host;
operation!(apple_inactive, |part, twins| inactive_host::expand(
    part, twins
));
operation!(apple_rounded, |kind, look| inactive_host::rounded(
    kind, look
));
fn apple_sizes_list() -> Js {
    array_of(builders::appkit::SIZES.map(Js::literal))
}
operation!(apple_sizes, |_receiver| Ok(apple_sizes_list()));
operation!(apple_plain, |entries| inactive_host::plain(
    entries,
    apple_sizes_list()
));
operation!(apple_without, |style, keys| inactive_host::without(
    style, keys
));
operation!(apple_text, |name, slot| inactive_host::text(name, slot));
operation!(apple_selectable, |part| inactive_host::selectable(part));
operation!(apple_label_width, |_receiver| Ok(Js::literal(
    "device-pixel"
)));
operation!(apple_cell, |_receiver| {
    let style = Js::object();
    style.write("textWidthRounding", Js::literal("none"));
    Ok(style)
});

operation!(appkit_layer, |f, kind, look| input_fact(look)
    .and_then(|base| builders::appkit::layer(&f, &kind.text(), base))
    .and_then(|result| transfer(&result)));

fn input_fact(input: Js) -> Result<F, String> {
    serde_json::from_str(&unsafe { stringify(input) }.text()).map_err(|e| e.to_string())
}
operation!(shared_glass, |f| builders::panels::pad::shared(&f)
    .and_then(|v| transfer(&v)));
operation!(pad_columns, |f, surface, base| input_fact(surface)
    .and_then(|glass| {
        let value = builders::panels::pad::wide(&f, &glass, &input_fact(base)?)?;
        transfer(&value)
    }));
operation!(pad_tabs, |f, bar, item| input_fact(bar).and_then(|bar| {
    let result = builders::panels::pad::top(&f, bar, input_fact(item)?)?;
    transfer(&result)
}));

use builders::panels::phone;
operation!(phone_bars, |f, controls| {
    let selected = Js::object();
    for name in [
        "navigation-bar",
        "toolbar-button",
        "back-button",
        "tab-bar",
        "tab-bar-item",
    ] {
        selected.write(name, controls.field(name));
    }
    input_fact(selected).and_then(|base| transfer(&phone::bars(&f, &base)?))
});
operation!(bar_ground, |f, bar| input_fact(bar)
    .and_then(|v| transfer(&phone::ground(&f, v)?)));
operation!(item_styles, |f, bar, item| input_fact(bar)
    .and_then(|v| transfer(&phone::styled(&f, v, input_fact(item)?)?)));

operation!(uikit_icon_room, |_receiver| Ok(Js::num(
    builders::panels::layout::ICON_ROOM
)));
operation!(uikit_switch_overlap, |f, height| {
    builders::panels::layout::overlap(&f, 2, height.n()).and_then(|v| transfer(&v))
});
