//! GTK app chooser rows, selection and button states from recorded applications.
use super::*;
fn yes(value: Js) -> bool {
    equal(value, boolean(true))
}
fn row(label: Js, icon: Js, state: Js, heading: bool) -> Js {
    let control = object([("kind", text("app-row"))]);
    if heading {
        set(control, text("variant"), text("heading"))
    }
    if state != NONE {
        set(control, text("state"), state)
    }
    let slots = fresh();
    if truth(icon) {
        set(slots, text("icon"), list(&[icon]))
    }
    set(slots, text("label"), list(&[label]));
    object([("control", control), ("slots", slots), ("content", array())])
}
pub(super) fn installed(found: Js, apps: Js, rule: Js, given: Js) -> Js {
    let flat = yes(given.field("show-all"));
    if !is_array(apps)
        || length(apps) == 0
        || !entries(apps).all(|app| is_string(app.field("name")))
        || yes(given.field("show-fallback"))
        || (flat && yes(given.field("show-default")))
    {
        return boolean(false);
    }
    let mut chosen = list(&[text("selected")]);
    if rule.is("installed", "focused") {
        append(chosen, text("focused"))
    }
    let mut rows = Vec::new();
    for (key, label, filter) in [
        ("show-default", "Default App", Some("isDefault")),
        (
            "show-recommended",
            "Recommended Apps",
            Some("isRecommended"),
        ),
        ("show-other", "Other Apps", None),
    ] {
        let shown = given.field(key);
        let include = if flat {
            key != "show-default"
        } else if absent(shown) {
            key == "show-recommended"
        } else {
            truth(shown)
        };
        if !include {
            continue;
        }
        let mut heading = !flat;
        for app in entries(apps) {
            if filter.is_some_and(|name| !yes(app.field(name))) {
                continue;
            }
            if heading {
                rows.push((NONE, row(text(label), NONE, NONE, true)));
                heading = false
            }
            let name = app.field("name");
            rows.push((name, row(name, app.field("icon"), chosen, false)));
            chosen = NONE;
        }
    }
    if rows.is_empty() {
        return boolean(false);
    }
    let out = found.field("children");
    if flat {
        let seen = array();
        for &(name, _) in &rows {
            if includes(seen, name) {
                continue;
            }
            append(seen, name);
            for &(other, entry) in &rows {
                if equal(other, name) {
                    append(out, entry)
                }
            }
        }
    } else {
        for (_, entry) in rows {
            append(out, entry)
        }
    }
    NONE
}
fn button(label: &str, control: Js) -> Js {
    object([("control", control), ("content", list(&[text(label)]))])
}
pub(super) fn buttons(found: Js, rule: Js, given: Js) -> Outcome {
    let apps = get(given, rule.field("appButtons"));
    let empty = apps != NONE && equal(builtins::required(apps, "length")?, numeric(0.));
    let plain = || object([("kind", text("button"))]);
    let select = plain();
    set(select, text("variant"), text("suggested"));
    if empty {
        set(select, text("state"), list(&[text("disabled")]))
    }
    let slots = found.field("slots");
    set(
        slots,
        text("view-all"),
        list(&[button("View All Apps", plain())]),
    );
    set(
        slots,
        text("actions"),
        list(&[button("Cancel", plain()), button("Select", select)]),
    );
    Ok(NONE)
}
