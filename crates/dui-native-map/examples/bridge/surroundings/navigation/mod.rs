//! List cells, page bars and indicators share the original objects of the application.
use super::*;
mod dots;
mod sidebar;
mod tabs;

/// Whether a rule could read its value.
type Checked = Result<bool, Js>;
/// A page control has at most this number of pages.
const MOST_PAGES: f64 = 65_536.;

/// A plan of the converter, by its name.
fn plan(kind: &str, data: Js) -> Outcome {
    operation("plans.control", &[text(kind), data])
}
/// Whether the given arguments meet the conditions of a rule.
fn meets(rule: Js, given: Js) -> Checked {
    operation("widgets.holds", &[rule, given]).map(truth)
}
fn names(v: Js, allowed: &[&str]) -> bool {
    is_object(v)
        && v.fields()
            .all(|k| allowed.iter().any(|s| equal(k, text(s))))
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
        return if v == NONE || integer(v) {
            v
        } else {
            builtins::nil()
        };
    }
    let entries = args(v);
    let label = entries.fields().next().unwrap_or(NONE);
    object([("label", label), ("other", word(get(entries, label)))])
}
fn accessories(found: Js, value: Js, rule: Js) -> Checked {
    if !is_array(value) {
        return Ok(false);
    }
    let items = array();
    let views = array();
    for i in 0..length(value) {
        let item = at(value, i);
        if !valid_node(item) {
            return Ok(false);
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
                    ("custom", or(word(placement), builtins::nil())),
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
    let result = plan(
        "accessories",
        object([
            ("sides", rule.field("accessories")),
            ("slots", if slots == NONE { fresh() } else { slots }),
            ("items", items),
        ]),
    )?;
    if !truth(result) {
        return Ok(false);
    }
    for key in result.fields() {
        let target = slot(found, key);
        let order = get(result, key);
        for i in 0..length(order) {
            append(target, get(views, at(order, i)))
        }
    }
    Ok(true)
}
fn stack(found: Js, pages: Js, rule: Js, given: Js) -> Checked {
    if !is_array(pages)
        || length(pages) == 0
        || !(0..length(pages)).all(|i| valid_node(at(pages, i)))
    {
        return Ok(false);
    }
    let last = at(pages, length(pages) - 1);
    if rule.yes("bare") && meets(object([("when", rule.field("bare"))]), given)? {
        put(found, "content", last);
        return Ok(true);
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
    let shown = given.field("navigationBar").field("arguments");
    let bar = operation("tree.top", &[entries, shown])?;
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
    Ok(true)
}
// Validate the descendants of collapsed rows as well. Explicit frames avoid a
// native stack limit and preserve the reference returned for each visible cell.
fn rows(items: Js, expanded: Js) -> Outcome {
    let valid = |entries| {
        is_array(entries)
            && (0..length(entries)).all(|i| {
                let row = at(entries, i);
                is_object(row) && row.field("cell") != NONE
            })
    };
    if !valid(items) {
        return Ok(NONE);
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
                return Ok(NONE);
            }
            stack.push((entries, i, out));
            stack.push((children, 0, array()));
            continue;
        }
        append(out, row.field("cell"));
        if !is_array(expanded) {
            let message = "the expanded items are not a list";
            return Err(builtins::failure("TypeError", message));
        }
        if includes(expanded, row.field("item")) && below != NONE {
            extend_array(out, below)
        }
        below = NONE;
        stack.push((entries, i + 1, out))
    }
    Ok(below)
}
fn outline(found: Js, value: Js, rule: Js) -> Checked {
    let sections = flat_one(list(&[value]));
    let all = array();
    for i in 0..length(sections) {
        let given = at(sections, i).field("arguments");
        let shown = rows(
            get(given, rule.field("outline")),
            or(get(given, rule.field("expanded")), array()),
        )?;
        if shown == NONE {
            return Ok(false);
        }
        append(all, shown)
    }
    extend_array(found.field("children"), flat_one(all));
    Ok(true)
}
fn pair(key: &str, value: &str) -> Js {
    list(&[text(key), text(value)])
}
/// The place of a page without a picture.
fn dot() -> Js {
    object([("control", object([("kind", text("page-dot"))]))])
}
fn in_room(usual: Js, current: Js) -> Outcome {
    let full = list(&[
        pair("width", "100%"),
        pair("height", "100%"),
        pair("replacedContentFit", "fill"),
    ]);
    let picture = spread(current, object([("declares", full)]));
    if absent(usual) {
        let slots = object([("content", list(&[picture]))]);
        return Ok(spread(dot(), object([("slots", slots)])));
    }
    let declarations = array();
    builtins::push(declarations, or(usual.field("declares"), array()))?;
    append(declarations, pair("visibility", "hidden"));
    let hidden = spread(usual, object([("declares", declarations)]));
    let overlay = operation("tree.overlay", &[text("over"), list(&[picture])])?;
    Ok(object([
        ("type", text("stack")),
        ("declares", list(&[pair("position", "relative")])),
        ("children", list(&[hidden, overlay])),
    ]))
}
fn at_page(pictures: Js, page: Js, fallback: Js) -> Outcome {
    if pictures == NONE {
        return Ok(fallback);
    }
    for i in 0..length(pictures) {
        let entry = at(pictures, i);
        if equal(builtins::required(entry, "at")?, page) {
            return Ok(or(entry.field("value"), fallback));
        }
    }
    Ok(fallback)
}
fn pictures(found: Js, rule: Js, given: Js) -> Checked {
    let keys = rule.field("pagePictures");
    let count = get(given, keys.field("count"));
    if !integer(count) {
        return Ok(false);
    }
    let shown = or(get(given, keys.field("index")), numeric(0.));
    let number = as_number(count);
    if number > MOST_PAGES {
        let message = format!("{number} pages are too many");
        return Err(builtins::failure("RangeError", &message));
    }
    let content = array();
    let dot = dot();
    let mut has_picture = false;
    for i in 0..number as u32 {
        let page = numeric(f64::from(i));
        let usual = at_page(
            given.field("indicatorImages"),
            page,
            given.field("preferredIndicatorImage"),
        )?;
        let current = if equal(page, shown) {
            at_page(
                given.field("currentPageIndicatorImages"),
                page,
                given.field("preferredCurrentPageIndicatorImage"),
            )?
        } else {
            NONE
        };
        if [usual, current]
            .iter()
            .any(|&v| !absent(v) && !valid_node(v))
        {
            return Ok(false);
        }
        has_picture |= !absent(current) || !absent(usual);
        append(
            content,
            if absent(current) {
                or(usual, dot)
            } else {
                in_room(usual, current)?
            },
        )
    }
    if has_picture {
        set(found.field("slots"), text("content"), content)
    }
    Ok(true)
}
/// Run a rule by its name. `found` collects what it makes for the control.
pub(super) fn act(op: &str, found: Js, value: Js, context: Js) -> Outcome {
    let (rule, given) = (context.field("rule"), context.field("given"));
    let valid = match op {
        "accessories" => accessories(found, value, rule)?,
        "tabs" => tabs::tabs(found, value, rule, given)?,
        "buttons" => tabs::buttons(found, value, rule, given)?,
        "stack" => stack(found, value, rule, given)?,
        "outline" => outline(found, value, rule)?,
        "pagePictures" => pictures(found, rule, given)?,
        _ => {
            let message = format!("navigation.{op} is not an operation");
            return Err(builtins::failure("TypeError", &message));
        }
    };
    Ok(if valid { NONE } else { boolean(false) })
}
/// The pages that a sidebar lists. They go through the same reader as its tabs.
pub(super) fn listed(all: Js, given: Js, rule: Js) -> Outcome {
    sidebar::listed(all, given, rule)
}
