use super::tabs::*;
use super::*;
fn visibility(customization: Js) -> Outcome {
    let settings = or(customization.field("arguments"), fresh());
    if !names(settings, &["tab", "sidebarVisibility"]) {
        return Ok(NONE);
    }
    let tab = or(settings.field("tab"), fresh());
    let result = fresh();
    for key in tab.fields() {
        let args = or(get(tab, key).field("arguments"), fresh());
        let mode = if names(args, &["sidebarVisibility"]) {
            args.field("sidebarVisibility")
        } else {
            builtins::nil()
        };
        set(
            result,
            key,
            object([("arguments", object([("sidebarVisibility", mode)]))]),
        )
    }
    plan(
        "visibility",
        object([
            ("tab", result),
            (
                "sidebarVisibility",
                default(settings.field("sidebarVisibility"), fresh()),
            ),
        ]),
    )
}
fn filter(all: Js, rule: Js, visible: Js) -> Outcome {
    let sidebar = rule.field("sidebar");
    let unlisted = sidebar.field("unlisted");
    let out = array();
    for page in items(all) {
        let args = page.field("arguments");
        let id = own_value(args, sidebar.field("customized").field("id"));
        let seen = plan(
            "listed",
            object([
                (
                    "visible",
                    if is_string(id) {
                        own_value(visible, id)
                    } else {
                        NONE
                    },
                ),
                ("value", own_value(args, unlisted.field("by"))),
                ("placed", boolean(unlisted.yes("in"))),
                ("place", own_value(args, unlisted.field("in"))),
            ]),
        )?;
        if !truth(seen) {
            continue;
        }
        let inner = get(args, rule.field("group"));
        append(
            out,
            if group(page, rule) && is_array(inner) {
                replace_group(page, rule, filter(inner, rule, visible)?)
            } else {
                page
            },
        )
    }
    Ok(out)
}
pub(super) fn listed(all: Js, given: Js, rule: Js) -> Outcome {
    let custom = own_value(given, rule.field("sidebar").field("customized").field("by"));
    let visible = if truth(custom) {
        visibility(custom)?
    } else {
        fresh()
    };
    if truth(visible) {
        filter(all, rule, visible)
    } else {
        Ok(visible)
    }
}
fn row(entry: Js, facts: Js) -> Js {
    let control = spread(object([("kind", text("tab-sidebar-item"))]), facts);
    spread(entry, object([("control", control)]))
}
fn own_row(page: Js, overrides: Js) -> Js {
    for item in items(overrides) {
        let given = item.field("arguments");
        let content = or(
            given.field("content"),
            given.field("request").field("arguments").field("content"),
        );
        if deep_equal(content, page) {
            return remove(given, &[text("request"), text("content")]);
        }
    }
    fresh()
}
fn rows(out: Js, all: Js, selected: Js, rule: Js, overrides: Js) -> Result<(), Js> {
    for page in items(all) {
        let sub = inner(page, rule);
        if group(page, rule) && truth(sub) {
            let flat = rule.field("sidebar").field("flat");
            if !(truth(flat) && holds(flat, args(page))?) {
                let values = remove(
                    page.field("arguments"),
                    &[
                        rule.field("group"),
                        text("selectedChild"),
                        text("sidebarAppearance"),
                        text("isSelected"),
                        text("image"),
                    ],
                );
                let heading = object([("type", page.field("type")), ("arguments", values)]);
                append(
                    out,
                    row(
                        heading,
                        object([
                            ("variant", text("section")),
                            ("state", list(&[text("expanded")])),
                        ]),
                    ),
                )
            }
            rows(out, sub, selected, rule, overrides)?;
            continue;
        }
        let entry = or(tab(page, rule, false), page);
        let instead = own_row(page, overrides);
        let given = args(entry);
        let kept = if instead.yes("contentConfiguration") {
            remove(given, &[text("title"), text("image"), text("subtitle")])
        } else {
            given
        };
        let named = without(entry, "arguments");
        set(named, text("arguments"), spread(kept, instead));
        let state = if equal(page, selected) {
            object([("state", list(&[text("selected")]))])
        } else {
            NONE
        };
        append(out, row(named, state))
    }
    Ok(())
}
fn around(given: Js, parts: Js) -> Js {
    let slots = fresh();
    for key in parts.fields() {
        let value = own_value(given, get(parts, key));
        if absent(value) {
            continue;
        }
        let items = if equal(key, text("bottom-bar")) {
            flat(value)
        } else {
            let header = object([("variant", text("header"))]);
            list(&[if has_suffix(value, "ContentConfiguration") {
                row(value, header)
            } else {
                row(object([("content", flat(value))]), header)
            }])
        };
        set(slots, key, items)
    }
    slots
}
pub(super) fn show(found: Js, all: Js, selected: Js, rule: Js, given: Js) -> Result<(), Js> {
    let sidebar = rule.field("sidebar");
    let visible = listed(all, given, rule)?;
    if !truth(visible) {
        append(
            found.field("unresolved"),
            sidebar.field("customized").field("by"),
        )
    }
    let control = object([("kind", text("tab-sidebar"))]);
    if sidebar.yes("variant") {
        set(control, text("variant"), sidebar.field("variant"))
    }
    let content = array();
    rows(
        content,
        or(visible, all),
        selected,
        rule,
        own_value(given, sidebar.field("items")),
    )?;
    put(
        found,
        "sidebar",
        object([
            ("control", control),
            ("content", content),
            ("slots", around(given, sidebar.field("parts"))),
        ]),
    );
    Ok(())
}
