//! Observe only declared SDK tint inputs. A widget can include a cyclic tree.
//! Preserve the ambient object on a miss and its live colors on inheritance.
use super::*;

fn items(array: Js) -> impl Iterator<Item = Js> {
    (0..length(array)).map(move |i| at(array, i))
}

#[unsafe(no_mangle)]
pub extern "C" fn tint_observations() -> u32 {
    let (rules, platform, widget) = (Js(1), Js(2), Js(3));
    if !own(rules, platform) {
        return NONE.0;
    }
    let says = get(rules, platform).field("says");
    let args = fresh();
    for by in items(says) {
        for name in items(by.field("arguments")) {
            let source = strict_get(widget, text("arguments"));
            if truth(source) && own(strict_get(widget, text("arguments")), name) {
                set(args, name, get(strict_get(widget, text("arguments")), name))
            }
        }
    }
    let paths = array();
    for by in items(says) {
        for key in items(by.field("facts")) {
            append(paths, key)
        }
    }
    object([("args", args), ("paths", paths)]).0
}

#[unsafe(no_mangle)]
pub extern "C" fn tint_result() -> u32 {
    let (change, around) = (Js(1), Js(2));
    if !truth(change) {
        return around.0;
    }
    if change.yes("reset") {
        return NONE.0;
    }
    let colors = change.field("colors");
    let ambient = around.field("colors");
    if change.yes("yields") {
        let result = copy(around);
        set(result, text("colors"), spread(colors, ambient));
        result.0
    } else {
        object([
            ("said", change.field("said")),
            ("colors", spread(ambient, colors)),
        ])
        .0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn theme_source() -> u32 {
    let (control, around) = (Js(1), Js(2));
    let beside = around.field("beside");
    if equal(beside.field("look"), control.field("look")) {
        beside.0
    } else {
        around.0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn theme_result() -> u32 {
    let (control, theme, names) = (Js(1), Js(2), Js(3));
    let mut scheme = control.field("scheme");
    if scheme == NONE || null(scheme) {
        scheme = theme.field("scheme")
    }
    let result = copy(control);
    if truth(scheme) {
        set(result, text("scheme"), scheme)
    }
    if length(names) > 0 {
        let selected = fresh();
        let colors = theme.field("colors");
        for name in items(names) {
            set(selected, name, get(colors, name))
        }
        set(result, text("colors"), selected);
    }
    result.0
}

#[unsafe(no_mangle)]
pub extern "C" fn theme_unread() -> u32 {
    let (data, read) = (Js(1), Js(2));
    let unread = array();
    for key in data.fields() {
        if !items(read).any(|used| equal(key, used)) {
            append(unread, key)
        }
    }
    unread.0
}
