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
fn projection(out: Js, rule: Js, value: Js) -> Js {
    let rows = array();
    let model = out.field("model");
    if out.yes("tiles") {
        set(model.field("value"), text("repeat"), rule.field("tiles"))
    }
    let mode = super::projection(
        out.yes("empty"),
        truth(model),
        out.yes("content"),
        own(out, text("value")),
        out.yes("plain"),
    );
    let Some(mode) = mode else { return NONE };
    if mode == "empty" {
        return rows;
    }
    if mode == "model" {
        if model.is("property", "maskBorder") {
            let slice = model.field("value").field("slice");
            for edge in slice.fields() {
                if null(get(slice, edge)) {
                    set(slice, edge, numeric(f64::NAN))
                }
            }
        }
        append(
            rows,
            list(&[text("model"), NONE, object([("model", model)])]),
        );
    } else if mode == "content" {
        let content = out.field("content");
        for key in content.fields() {
            let model = object([("property", key), ("value", get(content, key))]);
            append(
                rows,
                list(&[
                    text("model"),
                    NONE,
                    object([("on", text("content")), ("model", model)]),
                ]),
            );
        }
    } else {
        let result = out.field("value");
        if out.yes("align") {
            set(
                result,
                text("alignment"),
                wrap(value.field("alignment").unwrapped()),
            )
        }
        for key in result.fields() {
            let item = get(result, key);
            if item.is("unit", "dp") && null(item.field("value")) {
                set(item, text("value"), numeric(f64::NAN))
            }
        }
        let path = rule.field(mode);
        let args = list(&[path, result]);
        if out.yes("yAxis") {
            append(args, object([("yAxis", out.field("yAxis"))]))
        }
        append(rows, args);
    }
    rows
}
fn stroke_args(input: Js) -> Js {
    let args = fresh();
    for key in ["style", "lineWidth", "antialiased"] {
        let value = input.field(key);
        if value != NONE {
            set(args, text(key), value)
        }
    }
    args
}
fn stroke(out: Js, rule: Js, source: Js, args: Js, fill: Js, foreground: Js) -> Js {
    let rows = array();
    let shape = source.field("self");
    let content = source.field("content");
    let content = if content == NONE { foreground } else { content };
    let mode = super::stroke(out.yes("paint"), out.yes("width"));
    if mode == "width" {
        let value = object([
            ("self", shape),
            ("lineWidth", out.field("width")),
            ("content", content),
        ]);
        return list(&[list(&[rule.field("plain"), value])]);
    }
    let paint = if mode == "paint" {
        let color = fill.field("content");
        if color == NONE || null(color) {
            foreground
        } else {
            color
        }
    } else {
        let inset = object([("self", shape), ("amount", out.field("amount"))]);
        let inner = object([("api", rule.field("inset")), ("args", inset)]);
        let path = object([("self", wrap(inner)), ("rect", out.field("rect"))]);
        append(rows, list(&[rule.field("path"), path]));
        content
    };
    let call = copy(args);
    set(call, text("content"), paint);
    append(rows, list(&[rule.field("gives"), call]));
    rows
}
fn style(out: Js, handles: Js) -> Js {
    let index = out.field("index");
    let style = if index == NONE {
        out.field("style")
    } else {
        get(handles, index)
    };
    if !out.yes("thin") {
        return style;
    }
    let args = object([("self", wrap(style)), ("opacity", wrap(out.field("share")))]);
    object([
        ("api", text("SwiftUICore.ShapeStyle.opacity(_:)")),
        ("args", args),
    ])
}

#[unsafe(no_mangle)]
pub extern "C" fn project_view() -> u32 {
    projection(Js(1), Js(2), Js(3)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn stroke_arguments() -> u32 {
    stroke_args(Js(1)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn stroke_writes() -> u32 {
    stroke(Js(1), Js(2), Js(3), Js(4), Js(5), Js(6)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn project_style() -> u32 {
    style(Js(1), Js(2)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn project_label() -> u32 {
    let rule = Js(1);
    if truth(Js(2)) {
        rule.field("prominent")
    } else {
        object([("api", rule.field("usual"))])
    }
    .0
}
#[unsafe(no_mangle)]
pub extern "C" fn project_weight() -> u32 {
    let w = Js(1).field("weight");
    object([
        ("weight", w),
        ("gives", w),
        ("font", text("font(_:)")),
        ("own", text("fontWeight(_:)")),
    ])
    .0
}
#[unsafe(no_mangle)]
pub extern "C" fn project_edges() -> u32 {
    object([("regions", Js(1)), ("edges", wrap(Js(2)))]).0
}
#[unsafe(no_mangle)]
pub extern "C" fn project_named_style() -> u32 {
    object([("api", Js(1)), ("args", Js(2))]).0
}

#[unsafe(no_mangle)]
pub extern "C" fn lookup_key() -> u32 {
    let (rule, query) = (Js(1), Js(2));
    let key = query.field("key");
    if query.is("op", "given") {
        return key.0;
    }
    let scaled = (query.is("op", "near") && query.is("key", "near"))
        || (query.is("op", "around") && query.is("key", "around"));
    get(if scaled { rule.field("scaling") } else { rule }, key).0
}
#[unsafe(no_mangle)]
pub extern "C" fn view_input() -> u32 {
    let (action, fact) = (Js(1), Js(2));
    let value = fact.field("value");
    let has_top = equal(action, text("capInsets")) && has(value, text("top"));
    object([
        ("action", action),
        ("value", value),
        ("path", fact.field("path")),
        ("yAxis", fact.field("yAxis")),
        ("size", fact.field("size")),
        ("hasTop", boolean(has_top)),
    ])
    .0
}
#[unsafe(no_mangle)]
pub extern "C" fn receiver() -> u32 {
    if is_array(Js(1)) {
        1
    } else {
        Js(1).unwrapped().0
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn effects() -> u32 {
    Js(1).unwrapped().0
}
#[unsafe(no_mangle)]
pub extern "C" fn foreground() -> u32 {
    let input = Js(1);
    if null(input) {
        return input.0;
    }
    if is_array(input) {
        for i in 0..length(input) {
            if has(input, numeric(f64::from(i))) && !finite(at(input, i)) {
                return input.0;
            }
        }
    }
    list(&[input]).0
}
#[unsafe(no_mangle)]
pub extern "C" fn current_color() -> u32 {
    wrap(text("currentcolor")).0
}

#[path = "collection.rs"]
mod collection;

#[path = "tints.rs"]
mod tints;

#[path = "viewport.rs"]
mod viewport;

#[path = "content_items.rs"]
mod content_items;
#[path = "value_cases/mod.rs"]
mod value_cases;
