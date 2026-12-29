//! List cells, page bars and indicators share the converter's original JS objects.
use super::*;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn apply_pair(callback: Js, a: Js, b: Js) -> Js;
    safe fn includes(values: Js, key: Js) -> bool;
    safe fn flat_one(v: Js) -> Js;
}
fn port(name: &str, a: Js, b: Js) -> Js {
    apply_pair(Js(5).field(name), a, b)
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn or(v: Js, fallback: Js) -> Js {
    if absent(v) { fallback } else { v }
}
fn put(found: Js, name: &str, item: Js) {
    append(slot(found, text(name)), item)
}
fn args(v: Js) -> Js {
    if valid_node(v) {
        or(v.field("arguments"), fresh())
    } else {
        fresh()
    }
}
fn without(input: Js, key: &str) -> Js {
    let out = fresh();
    for k in input.fields() {
        if !equal(k, text(key)) {
            set(out, k, get(input, k))
        }
    }
    out
}
fn word(v: Js) -> Js {
    let raw = if valid_node(v) { v.field("type") } else { v };
    if absent(raw) {
        return NONE;
    }
    let name = string_value(raw);
    let head = name.split_once('(').map_or(name.as_str(), |(s, _)| s);
    text(head.rsplit('.').next().unwrap_or_default())
}
fn position(v: Js) -> Js {
    if !valid_node(v) || !equal(word(v), text("position")) {
        return if v == NONE || integer(v) { v } else { Js(7) };
    }
    let entries = args(v);
    let label = entries.fields().next().unwrap_or(NONE);
    object([("label", label), ("other", word(get(entries, label)))])
}
fn accessories(found: Js, value: Js, rule: Js) -> bool {
    if !is_array(value) {
        return false;
    }
    let items = array();
    let views = array();
    for i in 0..length(value) {
        let item = at(value, i);
        if !valid_node(item) {
            return false;
        }
        let name = word(item);
        let given = args(item);
        if equal(name, text("customView")) {
            let config = given.field("configuration");
            let options = args(config);
            let placement = options.field("placement");
            let rest = without(options, "placement");
            let custom = without(given, "configuration");
            set(
                custom,
                text("configuration"),
                spread(config, object([("arguments", rest)])),
            );
            let place = args(placement);
            let displayed = place.field("displayed");
            if displayed != NONE {
                set(custom, text("displayed"), displayed)
            }
            append(views, spread(item, object([("arguments", custom)])));
            append(
                items,
                object([
                    ("custom", or(word(placement), Js(7))),
                    ("at", position(place.field("at"))),
                ]),
            )
        } else {
            let style = word(args(given.field("options")).field("style"));
            append(views, item);
            append(
                items,
                object([
                    ("name", name),
                    ("header", boolean(equal(style, text("header")))),
                ]),
            )
        }
    }
    let slots = rule.field("in");
    let result = port(
        "plan",
        text("accessories"),
        object([
            ("sides", rule.field("accessories")),
            ("slots", if slots == NONE { fresh() } else { slots }),
            ("items", items),
        ]),
    );
    if !truth(result) {
        return false;
    }
    for key in result.fields() {
        let target = slot(found, key);
        let order = get(result, key);
        for i in 0..length(order) {
            append(target, get(views, at(order, i)))
        }
    }
    true
}
fn stack(found: Js, pages: Js, rule: Js, given: Js) -> bool {
    if !is_array(pages)
        || length(pages) == 0
        || !(0..length(pages)).all(|i| valid_node(at(pages, i)))
    {
        return false;
    }
    let last = at(pages, length(pages) - 1);
    if rule.yes("bare") && truth(port("holds", object([("when", rule.field("bare"))]), given)) {
        put(found, "content", last);
        return true;
    }
    let entries = array();
    for i in 0..length(pages) {
        let page = args(at(pages, i));
        let entry = get(page, rule.field("stack"));
        let title = page.field("title");
        let base = if title == NONE {
            fresh()
        } else {
            object([("title", title)])
        };
        let named = spread(object([("type", rule.field("type"))]), entry);
        set(
            named,
            text("arguments"),
            spread(base, entry.field("arguments")),
        );
        append(entries, named)
    }
    let bar = port(
        "topItem",
        entries,
        given.field("navigationBar").field("arguments"),
    );
    put(found, "navigation-bar", bar);
    put(found, "content", last);
    let tools = rule.field("tools");
    if truth(tools) {
        let items = get(last.field("arguments"), tools.field("entries"));
        if equal(get(given, tools.field("hidden")), boolean(false)) && truth(items) {
            put(
                found,
                "tab-bar",
                object([
                    ("type", tools.field("type")),
                    ("arguments", object([("items", items)])),
                ]),
            )
        }
    }
    true
}
// Validate the descendants of collapsed rows as well. Explicit frames avoid a
// native stack limit and preserve the reference returned for each visible cell.
fn rows(items: Js, expanded: Js) -> Js {
    let valid = |entries| {
        is_array(entries)
            && (0..length(entries)).all(|i| {
                let row = at(entries, i);
                is_object(row) && row.field("cell") != NONE
            })
    };
    if !valid(items) {
        return NONE;
    }
    let mut stack = vec![(items, 0, array())];
    let mut below = NONE;
    while let Some((entries, i, out)) = stack.pop() {
        if i == length(entries) {
            below = out;
            continue;
        }
        let row = at(entries, i);
        let children = row.field("items");
        if below == NONE && children != NONE {
            if !valid(children)
                || equal(entries, children)
                || stack.iter().any(|&(parent, _, _)| equal(parent, children))
            {
                return NONE;
            }
            stack.push((entries, i, out));
            stack.push((children, 0, array()));
            continue;
        }
        append(out, row.field("cell"));
        if includes(expanded, row.field("item")) && below != NONE {
            collection::extend(out, below)
        }
        below = NONE;
        stack.push((entries, i + 1, out))
    }
    below
}
fn outline(found: Js, value: Js, rule: Js) -> bool {
    let sections = flat_one(list(&[value]));
    let all = array();
    for i in 0..length(sections) {
        let given = at(sections, i).field("arguments");
        let shown = rows(
            get(given, rule.field("outline")),
            or(get(given, rule.field("expanded")), array()),
        );
        if shown == NONE {
            return false;
        }
        append(all, shown)
    }
    collection::extend(found.field("children"), flat_one(all));
    true
}
fn pair(key: &str, value: &str) -> Js {
    list(&[text(key), text(value)])
}
#[unsafe(no_mangle)]
pub extern "C" fn navigation_indicators() -> u32 {
    let dot = object([("control", object([("kind", text("page-dot"))]))]);
    let full = list(&[
        pair("width", "100%"),
        pair("height", "100%"),
        pair("replacedContentFit", "fill"),
    ]);
    object([("dot", dot), ("full", full)]).0
}
fn in_room(usual: Js, current: Js) -> Js {
    let picture = spread(current, object([("declares", Js(6).field("full"))]));
    if absent(usual) {
        return object([
            ("control", copy(Js(6).field("dot").field("control"))),
            ("slots", object([("content", list(&[picture]))])),
        ]);
    }
    let declarations = array();
    collection::extend(declarations, or(usual.field("declares"), array()));
    append(declarations, pair("visibility", "hidden"));
    let hidden = spread(usual, object([("declares", declarations)]));
    let overlay = port("overlay", text("over"), list(&[picture]));
    object([
        ("type", text("stack")),
        ("declares", list(&[pair("position", "relative")])),
        ("children", list(&[hidden, overlay])),
    ])
}
fn at_page(pictures: Js, page: Js, fallback: Js) -> Js {
    if pictures == NONE {
        return fallback;
    }
    for i in 0..length(pictures) {
        let entry = at(pictures, i);
        if equal(strict_get(entry, text("at")), page) {
            return or(entry.field("value"), fallback);
        }
    }
    fallback
}
fn pictures(found: Js, rule: Js, given: Js) -> bool {
    let keys = rule.field("pagePictures");
    let count = get(given, keys.field("count"));
    if !integer(count) {
        return false;
    }
    let shown = or(get(given, keys.field("index")), numeric(0.));
    let content = array();
    let mut has_picture = false;
    for i in 0..collection::array_length(count) {
        let page = numeric(f64::from(i));
        let usual = at_page(
            given.field("indicatorImages"),
            page,
            given.field("preferredIndicatorImage"),
        );
        let current = if equal(page, shown) {
            at_page(
                given.field("currentPageIndicatorImages"),
                page,
                given.field("preferredCurrentPageIndicatorImage"),
            )
        } else {
            NONE
        };
        if [usual, current]
            .iter()
            .any(|&v| !absent(v) && !valid_node(v))
        {
            return false;
        }
        has_picture |= !absent(current) || !absent(usual);
        append(
            content,
            if absent(current) {
                or(usual, Js(6).field("dot"))
            } else {
                in_room(usual, current)
            },
        )
    }
    if has_picture {
        set(found.field("slots"), text("content"), content)
    }
    true
}
#[unsafe(no_mangle)]
pub extern "C" fn navigation() -> u32 {
    if equal(Js(1), text("listed")) {
        return tabs::listed(Js(2), Js(3), Js(4)).0;
    }
    let (found, value, ctx) = (Js(2), Js(3), Js(4));
    let (rule, given) = (ctx.field("rule"), ctx.field("given"));
    let valid = match string_value(Js(1)).as_str() {
        "accessories" => accessories(found, value, rule),
        "tabs" => tabs::tabs(found, value, rule, given),
        "buttons" => tabs::buttons(found, value, rule, given),
        "stack" => stack(found, value, rule, given),
        "outline" => outline(found, value, rule),
        "pagePictures" => pictures(found, rule, given),
        _ => false,
    };
    if valid { NONE } else { boolean(false) }.0
}

#[path = "navigation/tabs.rs"]
mod tabs;
