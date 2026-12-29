//! Allocate stable temporary indices for the planner so callbacks and
//! unrecognized values survive a slot merge without JSON round-tripping.
use super::*;
fn indexed(items: Js, values: Js) -> Outcome {
    mapped(values, |_, item| {
        let i = length(items);
        append(items, item);
        Ok(numeric(f64::from(i)))
    })
}
fn collect(items: Js, slots: Js) -> Outcome {
    let out = fresh();
    for key in entries(keys(slots)) {
        define(
            out,
            key,
            indexed(
                items,
                builtins::items(get(slots, key), "selectedCells is not iterable", None)?,
            )?,
        )
    }
    Ok(out)
}
pub(super) fn join(found: &[Js], defaults: Js, hidden: Js) -> Outcome {
    let items = array();
    let groups = array();
    for one in found {
        let slots = collect(items, one.field("slots"))?;
        let replaced = builtins::items(
            fallback(one.field("replaced"), array),
            "selectedCells is not iterable",
            None,
        )?;
        append(groups, object([("slots", slots), ("replaced", replaced)]))
    }
    let (first, defaults) = if truth(defaults) {
        let first = array();
        for one in &found[1..] {
            append(first, indexed(items, one.field("first"))?)
        }
        (first, collect(items, defaults)?)
    } else {
        (defaults, defaults)
    };
    let plan = plan(
        text("slots"),
        object([
            ("groups", groups),
            ("defaults", defaults),
            ("first", first),
            (
                "hidden",
                builtins::items(
                    fallback(hidden, array),
                    "selectedCells is not iterable",
                    None,
                )?,
            ),
        ]),
    )?;
    let out = fresh();
    for key in entries(keys(plan)) {
        define(out, key, mapped(get(plan, key), |_, i| Ok(get(items, i)))?)
    }
    Ok(out)
}
fn icon(v: Js) -> bool {
    v.is("kind", "element")
        && (v.yes("symbol") || entries(fallback(v.field("children"), array)).any(icon))
}
pub(super) fn icons(control: Js, children: Js) -> Js {
    let slots = fallback(control.field("slots"), fresh);
    let out = array();
    for key in entries(keys(slots)) {
        if entries(get(slots, key)).any(|id| {
            entries(children)
                .find(|child| equal(child.field("id"), id))
                .is_some_and(icon)
        }) {
            append(out, key)
        }
    }
    out
}
pub(super) fn calendar(control: Js, node: Js, filled: Js, primary: Js, rest: Js) -> Outcome {
    let given = spread(primary.field("calendar"), rest.field("calendar"));
    if length(keys(given)) == 0 {
        return Ok(control);
    }
    let platform = node.field("platform");
    let kind = node.field("type");
    let look = control.field("look");
    let k = control.field("kind");
    let usual = call("catalog.rules", &[platform, kind])?
        .field("exact")
        .field("$calendar");
    let speaker = node.field("speaker");
    let dates = copy(single(speaker.field("dates"), list(&[look, k]))?);
    let today = node.field("environment").field("today");
    if truth(today) {
        assign(dates, call("dates.calendarParts", &[text("today"), today])?)
    }
    assign(dates, usual);
    assign(dates, given);
    let shown = call(
        "dates.calendarOf",
        &[
            object([
                ("platform", platform),
                ("look", look),
                ("kind", k),
                ("variant", control.field("variant")),
            ]),
            dates,
        ],
    )?;
    if !truth(shown) {
        return Ok(NONE);
    }
    let open = shown.field("open");
    let args = fresh();
    if open.yes("length") {
        let rules = call("catalog.rules", &[platform, kind, k])?;
        let rows = spread(rules.field("any"), rules.field("exact"));
        for name in entries(keys(rows)) {
            define(args, name, get(rows, name).field("calendar"))
        }
    }
    let occupied = array();
    for key in entries(keys(filled)) {
        if get(filled, key).yes("length") {
            append(occupied, key)
        }
    }
    let slots = shown.field("slots");
    let plan = plan(
        text("calendarSlots"),
        object([
            ("open", open),
            ("arguments", args),
            ("slots", keys(slots)),
            ("selected", boolean(shown.yes("selected"))),
            ("filled", occupied),
        ]),
    )?;
    for key in ["unresolved", "uncalled"] {
        extend_array(primary.field(key), plan.field("open"))
    }
    if plan.yes("select") && absent(primary.field("selected")) {
        set(primary, text("selected"), shown.field("selected"))
    }
    for key in entries(plan.field("slots")) {
        define(filled, key, get(slots, key))
    }
    let facts = call(
        "widgets.facts",
        &[
            control,
            list(&[object([
                ("states", fallback(shown.field("states"), array)),
                ("numbers", shown.field("numbers")),
            ])]),
        ],
    )?;
    let out = write(
        facts,
        "kind",
        if shown.field("kind") == NONE {
            k
        } else {
            shown.field("kind")
        },
    );
    let variant = if shown.field("variant") == NONE {
        control.field("variant")
    } else {
        shown.field("variant")
    };
    if truth(variant) {
        set(out, text("variant"), variant)
    }
    Ok(out)
}
