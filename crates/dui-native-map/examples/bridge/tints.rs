//! The colors that a control takes from the theme around it.
use super::*;

fn items(array: Js) -> impl Iterator<Item = Js> {
    (0..length(array)).map(move |i| at(array, i))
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
