//! Assemble observed window tabs, title controls, sheets and preview nodes.
use super::*;
mod moved;
mod pages;
mod pictures;
mod scroll;
mod sheets;
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn member(v: Js, k: Js) -> Js {
    if truth(v) && own(v, k) {
        get(v, k)
    } else {
        NONE
    }
}
fn node(v: Js) -> bool {
    is_object(v) && is_string(v.field("type"))
}
fn overlay(place: &str, items: Js) -> Outcome {
    operation("tree.overlay", &[text(place), items])
}
/// The declarations of a node, and more of them after those.
fn declarations(first: Js, more: Js) -> Outcome {
    let out = array();
    if !absent(first) {
        builtins::push(out, first)?;
    }
    builtins::push(out, more)?;
    Ok(out)
}
fn last(v: Js) -> Js {
    if !is_string(v) {
        return v;
    }
    text(string_value(v).rsplit('.').next().unwrap_or_default())
}
fn push(found: Js, key: Js, v: Js) {
    let slots = found.field("slots");
    let mut target = get(slots, key);
    if absent(target) {
        target = array();
        set(slots, key, target)
    }
    append(target, v)
}
fn tabs(found: Js, group: Js, rule: Js) -> Outcome {
    let args = group.field("arguments");
    let windows = args.field("windows");
    if !is_array(windows) || !entries(windows).all(node) {
        return Ok(boolean(false));
    }
    if equal(args.field("isTabBarVisible"), boolean(false)) {
        return Ok(NONE);
    }
    let content = array();
    for window in entries(windows) {
        let selected = boolean(deep_equal(window, args.field("selectedWindow")));
        let own = window.field("arguments");
        let tab = own.field("tab").field("arguments");
        let label = [
            tab.field("attributedTitle"),
            tab.field("title"),
            own.field("title"),
        ]
        .into_iter()
        .find(|&v| !absent(v))
        .unwrap_or_else(|| text(""));
        let slot = object([("label", list(&[label]))]);
        if tab.yes("accessoryView") {
            set(slot, text("accessory"), list(&[tab.field("accessoryView")]))
        }
        let control = object([("kind", text("tab-bar-item")), ("variant", text("window"))]);
        if truth(selected) {
            set(control, text("state"), list(&[text("selected")]))
        }
        append(content, object([("control", control), ("slots", slot)]))
    }
    let control = object([("kind", text("tab-bar")), ("variant", text("window"))]);
    push(
        found,
        rule.field("windowTabs"),
        object([("control", control), ("content", content)]),
    );
    Ok(NONE)
}
fn hosted(found: Js, controller: Js, rule: Js) -> Js {
    if !node(controller) {
        return boolean(false);
    }
    let args = controller.field("arguments");
    let style = last(get(args, rule.field("style")));
    let children = found.field("children");
    if !equal(controller.field("type"), rule.field("type")) || !equal(style, text("toolbar")) {
        append(children, controller);
        return NONE;
    }
    let pages = get(args, rule.field("pages"));
    if !is_array(pages) || !entries(pages).all(node) {
        return boolean(false);
    }
    let mut chosen = get(args, rule.field("selected"));
    if chosen == NONE {
        chosen = numeric(0.)
    }
    let items = array();
    for (i, page) in entries(pages).enumerate() {
        let data = fresh();
        for name in ["label", "image"] {
            let v = page.field("arguments").field(name);
            if v != NONE {
                set(data, text(name), v)
            }
        }
        set(data, text("itemIdentifier"), numeric(i as f64));
        append(
            items,
            object([("type", rule.field("entry")), ("arguments", data)]),
        )
    }
    let properties = object([("items", items), ("selectedItemIdentifier", chosen)]);
    push(
        found,
        text("toolbar"),
        object([("type", rule.field("bar")), ("arguments", properties)]),
    );
    let selected = get(pages, chosen).field("arguments");
    let mut view = member(selected, text("view"));
    if absent(view) {
        view = member(selected, text("viewController"))
    }
    if truth(view) {
        append(children, view)
    }
    NONE
}
fn controls(found: Js, layout: Js, rule: Js, given: Js) -> Js {
    let unless = rule.field("unless");
    if truth(unless) && !absent(get(given, unless)) {
        return NONE;
    }
    if !is_string(layout) {
        return boolean(false);
    }
    let names = string_value(layout);
    let mut halves = names.split(':');
    let mut side = || {
        halves
            .next()
            .unwrap_or("")
            .split(',')
            .map(|s| {
                s.trim_matches(|c: char| c == '\u{feff}' || c.is_whitespace() && c != '\u{85}')
            })
            .filter(|s| !s.is_empty() && *s != "menu")
            .collect::<Vec<_>>()
    };
    let start = side();
    let end = side();
    let options = rule.field("decorations");
    if options.yes("side") {
        let raw = get(given, options.field("side"));
        let requested = if absent(raw) {
            String::from("start")
        } else {
            string_value(js_string(raw))
                .to_lowercase()
                .replacen("gtk_pack_", "", 1)
        };
        let selected = match requested.as_str() {
            "start" => start,
            "end" => end,
            _ => return boolean(false),
        };
        let buttons = ["minimize", "maximize", "close"];
        if !buttons
            .into_iter()
            .filter(|name| selected.contains(name))
            .eq(selected.iter().copied())
        {
            return boolean(false);
        }
        for name in buttons {
            if !selected.contains(&name) {
                set(
                    found.field("numbers"),
                    text(&format!("without-{name}")),
                    numeric(1.),
                )
            }
        }
        return NONE;
    }
    if equal(get(given, options.field("hidden")), boolean(false)) {
        return NONE;
    }
    for (name, buttons) in [("start", start), ("end", end)] {
        if buttons.is_empty() {
            continue;
        }
        let key = options.field(name);
        let slots = found.field("slots");
        let old = get(slots, key);
        let args = object([("side", text(name)), ("decoration-layout", layout)]);
        let item = object([("type", text("GtkWindowControls")), ("arguments", args)]);
        let out = array();
        if name == "start" {
            append(out, item)
        }
        if !absent(old) {
            for v in entries(old) {
                append(out, v)
            }
        }
        if name == "end" {
            append(out, item)
        }
        set(slots, key, out)
    }
    NONE
}
/// Run a rule by its name. `found` collects what it makes for the control.
pub(super) fn act(op: &str, found: Js, value: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let given = context.field("given");
    Ok(match op {
        "pagedRows" => return pages::apply(found, value, rule, given, context),
        "swipedAside" => return moved::swipe(found, value, given),
        "pulled" => moved::pull(found, value, rule, given),
        "scrollers" => return scroll::scrollers(found, value, rule, given),
        "indicators" => return scroll::indicators(found, value, rule),
        "scrolled" => return scroll::scrolled(value, context),
        "windowTabs" => return tabs(found, value, rule),
        "hosted" => hosted(found, value, rule.field("hosted")),
        "decorations" => controls(found, value, rule, given),
        "sheetNumbers" => return sheets::read(value, context),
        "detents" => return sheets::apply(found, value, rule, given),
        "framed" => return pictures::frame(value, context),
        "card" => return pictures::card(found, value, rule.field("card")),
        "sharePreview" => return pictures::preview(found, value, context),
        _ => {
            let message = format!("windows.{op} is not an operation");
            return Err(builtins::failure("TypeError", &message));
        }
    })
}
