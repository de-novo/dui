//! Run viewport observation requests in the order in which they become
//! necessary. Live references stay in the caller's invocation table.
use super::collection::{as_number, is_string, string_value};
use super::*;
type Outcome = Result<Js, Js>;

#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn invoke(function: Js, arguments: Js) -> Js;
    safe fn is_object(value: Js) -> bool;
    safe fn integer(value: Js) -> bool;
    safe fn negative_zero(value: Js) -> bool;
}
fn call(f: Js, args: &[Js]) -> Outcome {
    let answer = invoke(f, list(args));
    if answer.yes("failed") {
        Err(answer)
    } else {
        Ok(answer.field("value"))
    }
}
fn missing(message: &str) -> Js {
    object([("missing", text(message))])
}
fn number(v: Js, name: Js) -> Outcome {
    let scalar = if is_object(v) { v.field("value") } else { v };
    if finite(scalar) {
        Ok(scalar)
    } else {
        Err(missing(&format!(
            "{} is not one number",
            string_value(name)
        )))
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn viewport_number() -> u32 {
    match number(Js(1), Js(2)) {
        Ok(n) => n.0,
        Err(e) => e.0,
    }
}

fn dp(on: Js) -> Js {
    object([("unit", text("dp")), ("on", on)])
}
fn gives(row: Js) -> Js {
    object([("gives", list(&[row]))])
}
fn run(name: &str, c: Js) -> Outcome {
    let rule = c.field("rule");
    let facts = c.field("read");
    let near = |name: &str| call(c.field("near"), &[text(name)]);
    let given = |name: &str| call(c.field("given"), &[text(name)]);
    let take = |name: &str| call(c.field("take"), &[text(name)]);
    let around = |key: Js, reason: &str| call(c.field("around"), &[key, text(reason)]);
    let read = |key: Js, reason: &str| number(around(key, reason)?, key);
    let measure = |key: &str, reason: &str| read(rule.field(key), reason);
    let viewport = || measure("viewport", "the size of the viewport");
    let like = |args: &[Js]| call(c.field("like"), args);
    let emit = |args: &[Js]| like(args).map(gives);
    let path = || rule.field("gives");
    let current = || {
        string_value(at(facts, 0).field("path"))
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    let resolve = |kind: &str, value: Js| call(Js(3), &[text(kind), value]);
    let plan = |value: Js| resolve(name, value);
    let axis = || -> Outcome {
        let value = near("scrollDirection")?;
        Ok(if value == NONE || null(value) {
            rule.field("axis")
        } else {
            value
        })
    };
    match name {
        "scrollStart" => {
            let offset = number(
                at(facts, length(facts).saturating_sub(1)).field("value"),
                text(&current()),
            )?;
            let all = c.field("facts");
            let paths = array();
            for i in 0..length(all) {
                append(paths, at(all, i).field("path"))
            }
            let selected = resolve(
                "scrollAxis",
                object([
                    ("offset", offset),
                    ("path", at(facts, 0).field("path")),
                    ("axes", rule.field("axes")),
                    ("paths", paths),
                ]),
            )?;
            if !truth(selected) {
                return Ok(fresh());
            }
            let mut direction = selected.field("direction");
            if truth(direction) {
                direction = around(direction, "whether the content begins at the left")?
            }
            let density = if equal(direction, text("rtl")) {
                NONE
            } else {
                let d = measure("density", "the pixels of the screen in one dp")?;
                if negative_zero(d) { text("-0") } else { d }
            };
            let model = plan(object([
                ("property", selected.field("property")),
                ("offset", offset),
                ("direction", direction),
                ("density", density),
            ]))?;
            let v = model.field("value");
            let value = v.field("value");
            if is_string(value) {
                set(v, text("value"), numeric(as_number(value)))
            }
            emit(&[text("model"), NONE, object([("model", model)])])
        }
        "zeroOffset" => {
            let share = number(given(&current())?, text("anchor"))?;
            if equal(share, numeric(0.)) {
                return Ok(fresh());
            }
            let axis = axis()?;
            let padding = near("padding")?;
            if padding != NONE {
                take("padding")?;
            }
            let side = |name: &str| {
                let x = padding.field(name);
                if null(x) { NONE } else { x }
            };
            let edge = plan(object([
                ("share", share),
                ("viewport", viewport()?),
                ("axis", axis),
                ("start", side("start")),
                ("top", side("top")),
            ]))?;
            emit(&[path(), spread(padding, edge)])
        }
        "pageEnds" => {
            let fraction = near("viewportFraction")?;
            if fraction == NONE {
                return Err(missing(
                    "It adds the room beside the first page, and the facts do not include viewportFraction",
                ));
            }
            if equal(given("padEnds")?, boolean(false)) || as_number(fraction) >= 1. {
                return Ok(fresh());
            }
            let share = number(fraction, text("viewportFraction"))?;
            let room = plan(object([
                ("share", share),
                ("viewport", viewport()?),
                ("axis", axis()?),
            ]))?;
            emit(&[path(), room])
        }
        "fillRemaining" => {
            let out = plan(object([
                ("viewport", viewport()?),
                (
                    "before",
                    measure("before", "the length of the content before it")?,
                ),
                ("scrollBody", given("hasScrollBody")?),
            ]))?;
            if out.yes("least") {
                emit(&[rule.field("least"), out.field("least")])
            } else {
                emit(&[rule.field("fixed"), out.field("fixed"), Js(5)])
            }
        }
        "shrinkingHeader" => {
            let max = near("maxExtent")?;
            if max == NONE {
                return Err(missing(
                    "The header shrinks from maxExtent, and the facts do not include it",
                ));
            }
            take("maxExtent")?;
            let least = number(given("minExtent")?, text("minExtent"))?;
            let most = number(max, text("maxExtent"))?;
            let offset = measure("offset", "how far the header is scrolled")?;
            let value = plan(object([
                ("least", least),
                ("most", most),
                ("offset", offset),
            ]))?;
            emit(&[path(), numeric(as_number(value)), Js(5)])
        }
        "clippedOverlap" => {
            let mode = given("clipOverlap")?;
            if equal(mode, text("none")) {
                return Ok(fresh());
            }
            let width = measure("width", "the width of the viewport")?;
            let extent = measure("extent", "the length of the sliver")?;
            let offset = measure("offset", "how far the sliver is scrolled")?;
            let overlap = measure("overlap", "how far the header above covers it")?;
            let source = near("borderRadius")?;
            let radius = if source == NONE {
                NONE
            } else {
                let radius = fresh();
                if !null(source) {
                    for key in source.fields() {
                        let value = get(source, key);
                        if value != NONE && !null(value) {
                            set(radius, key, value)
                        }
                    }
                }
                radius
            };
            let clip = plan(object([
                ("mode", mode),
                ("width", width),
                ("extent", extent),
                ("offset", offset),
                ("overlap", overlap),
                ("radius", radius),
            ]))?;
            if !truth(clip) {
                return Ok(fresh());
            }
            if clip.yes("roundRect") {
                take("borderRadius")?;
            }
            emit(&[path(), clip])
        }
        "collapsingBackground" => {
            let mode = given("collapseMode")?;
            if equal(mode, text("none")) {
                return Ok(fresh());
            }
            let extents = rule.field("extents");
            let mut values = [NONE; 3];
            for i in 0..length(extents) {
                let value = read(at(extents, i), "the heights of the bar")?;
                if let Some(slot) = values.get_mut(i as usize) {
                    *slot = value
                }
            }
            let [now, least, most] = values;
            let top = plan(object([
                ("mode", mode),
                ("now", now),
                ("least", least),
                ("most", most),
            ]))?;
            emit(&[path(), numeric(as_number(top)), dp(rule.field("on"))])
        }
        "restingBackground" => {
            if equal(given(&current())?, boolean(false)) {
                return Ok(fresh());
            }
            let offset = measure("offset", "how far the page is scrolled")?;
            if !truth(plan(object([("offset", offset)]))?) {
                return Ok(fresh());
            }
            let results = array();
            let entries = path();
            for i in 0..length(entries) {
                let pair = at(entries, i);
                append(results, like(&[pair.field("path"), pair.field("value")])?)
            }
            Ok(object([("gives", results)]))
        }
        "middleTitle" => {
            if !equal(given("alwaysShowMiddle")?, boolean(false)) {
                return Ok(fresh());
            }
            let extent =
                |key: &str| measure(key, "the heights of the bar and how far it is scrolled");
            let opacity = plan(object([
                ("least", extent("least")?),
                ("most", extent("most")?),
                ("offset", extent("offset")?),
                ("early", rule.field("early")),
            ]))?;
            if null(opacity) {
                return Ok(object([("gives", array())]));
            }
            emit(&[path(), opacity, object([("on", rule.field("on"))])])
        }
        "shrinkingRow" => {
            if equal(given("bottomMode")?, text("always")) {
                return Ok(fresh());
            }
            let key = rule.field("size");
            let height = number(around(key, "the height of the row")?.field("height"), key)?;
            let offset = measure("offset", "how far the page is scrolled")?;
            emit(&[
                path(),
                plan(object([("height", height), ("offset", offset)]))?,
                dp(rule.field("on")),
            ])
        }
        "columnsByWidth" => {
            let width = measure("width", "the width of the grid")?;
            let between = near("crossAxisSpacing")?;
            let most = given("maxCrossAxisExtent")?;
            let count = plan(object([
                ("width", width),
                ("between", between),
                ("most", most),
            ]))?;
            emit(&[path(), numeric(as_number(count))])
        }
        "crossOrder" => emit(&[path(), plan(text(&string_value(given(&current())?)))?]),
        "carouselItems" => {
            let viewport = viewport()?;
            // Array.map on the host preserves holes and native TypeErrors.
            let weights = call(Js(6), &[c.field("given")])?;
            let consume = given("consumeMaxWeight")?;
            let initial = given("initialItem")?;
            let leading = given("leadingItem")?;
            let inset = given("shrinkExtent")?;
            let least = if inset == NONE || null(inset) {
                numeric(0.)
            } else {
                number(inset, text("shrinkExtent"))?
            };
            let extent = near("itemExtent")?;
            if !truth(weights) && extent == NONE {
                return Err(missing(
                    "It shrinks the items of the carousel, and the facts do not include itemExtent or flexWeights",
                ));
            }
            let most = if truth(weights) {
                NONE
            } else {
                number(extent, text("itemExtent"))?
            };
            let offset = match measure("offset", "how far the carousel is scrolled") {
                Ok(v) => v,
                Err(_) if initial != NONE || leading != NONE => NONE,
                Err(e) => return Err(e),
            };
            let page = call(
                Js(4),
                &[
                    text(name),
                    object([
                        ("viewport", viewport),
                        ("weights", weights),
                        ("consumeMaxWeight", consume),
                        ("initialItem", initial),
                        ("leadingItem", leading),
                        ("least", least),
                        ("most", most),
                        ("offset", offset),
                        ("axis", near("scrollDirection")?),
                    ]),
                ],
            )?;
            let rows = array();
            if page.yes("before") {
                append(rows, like(&[path().field("before"), page.field("before")])?)
            }
            let items = page.field("items");
            for i in 0..length(items) {
                let item = at(items, i);
                append(
                    rows,
                    like(&[
                        get(path(), page.field("dimension")),
                        numeric(as_number(item.field("value"))),
                        dp(item.field("on")),
                    ])?,
                )
            }
            Ok(object([("gives", rows)]))
        }
        "sliverStack" => {
            if integer(at(facts, 0).field("value")) {
                return Ok(object([("gives", facts)]));
            }
            let count = measure("count", "how many slivers the viewport shows")?;
            let page = call(
                Js(4),
                &[
                    text(name),
                    object([
                        ("count", count),
                        ("order", given("paintOrder")?),
                        ("each", rule.field("each")),
                    ]),
                ],
            )?;
            let items = page.field("items");
            let rows = array();
            for i in 0..length(items) {
                let item = at(items, i);
                append(
                    rows,
                    like(&[
                        path(),
                        item.field("value"),
                        object([("on", item.field("on"))]),
                    ])?,
                )
            }
            Ok(object([("gives", rows)]))
        }
        _ => Err(missing("Unknown viewport rule")),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn viewport_action() -> u32 {
    match run(&string_value(Js(1)), Js(2)) {
        Ok(value) => value.0,
        Err(error) => error.0,
    }
}

#[path = "compose_views.rs"]
mod compose_views;
#[path = "parent_views.rs"]
mod parent_views;

fn result(value: Outcome) -> u32 {
    match value {
        Ok(v) | Err(v) => v.0,
    }
}
fn or(value: Js, fallback: Js) -> Js {
    if value == NONE || null(value) {
        fallback
    } else {
        value
    }
}
fn each(list: Js) -> impl DoubleEndedIterator<Item = Js> {
    (0..length(list)).map(move |i| at(list, i))
}
fn model(property: &str, kind: &str, value: Js, unit: Js, on: Js) -> Js {
    let n = dui_native_map::foundation::number::six_decimals(as_number(value));
    let part = object([("kind", text(kind)), ("value", numeric(n))]);
    if kind == "length" {
        set(part, text("unit"), unit)
    }
    let extra = fresh();
    if truth(on) {
        set(extra, text("on"), on)
    }
    set(
        extra,
        text("model"),
        object([("property", text(property)), ("value", part)]),
    );
    extra
}

// Only the first response owns the accumulated item list. Later responses
// carry the continuation and the final dimension or leading gap.
fn pages(kind: Js, input: Js, resolve: Js) -> Outcome {
    let mut page = call(resolve, &[kind, input])?;
    if page.yes("invalidLength") {
        return Ok(page);
    }
    let items = page.field("items");
    loop {
        let start = page.field("next");
        if start == NONE {
            return Ok(spread(page, object([("items", items)])));
        }
        let continuation = object([("start", start), ("empty", page.field("empty"))]);
        page = call(resolve, &[kind, spread(input, continuation)])?;
        super::collection::extend(items, page.field("items"));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn viewport_pages() -> u32 {
    result(pages(Js(1), Js(2), Js(3)))
}

#[path = "measured.rs"]
mod measured;
